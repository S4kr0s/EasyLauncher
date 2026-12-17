//! Which long-running work is in flight, so a self-update never replaces or
//! closes the app while a game or pack install runs, and nothing new starts
//! while an update is being installed.
//!
//! Across launcher processes the same rule holds through an OS file lock on
//! `<data>/busy.lock`: a process with work running holds it shared, an update
//! holds it exclusive. The OS drops a lock when its process exits or crashes,
//! so a stale lock file never blocks anything.

use std::collections::HashSet;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Default)]
struct Inner {
    projects: HashSet<String>,
    updating: bool,
    /// Open while this process holds the cross-process lock (shared while projects run, exclusive while updating).
    held: Option<File>,
}

#[derive(Default)]
pub struct Busy {
    inner: Mutex<Inner>,
    lock_path: Option<PathBuf>,
}

pub const UPDATING: &str = "EasyLauncher is installing an update. Try again after it restarts.";
pub const IN_USE: &str = "Close the game and wait for installs to finish, then update.";

enum Mode {
    Shared,
    Exclusive,
}

impl Busy {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Also coordinates with other EasyLauncher processes through the lock file at `path`.
    pub fn with_lock_file(path: PathBuf) -> Self {
        Busy { inner: Mutex::default(), lock_path: Some(path) }
    }

    /// Takes the cross-process lock. Ok(None) without a lock file, or when the file cannot be opened
    /// (an unwritable data folder must not stop games); Err when another process holds it.
    fn acquire(&self, mode: Mode) -> Result<Option<File>, ()> {
        let Some(path) = &self.lock_path else { return Ok(None) };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let Ok(f) = OpenOptions::new().create(true).truncate(false).write(true).open(path) else { return Ok(None) };
        let r = match mode {
            Mode::Shared => f.try_lock_shared(),
            Mode::Exclusive => f.try_lock(),
        };
        match r {
            Ok(()) => Ok(Some(f)),
            Err(TryLockError::WouldBlock) => Err(()),
            Err(TryLockError::Error(_)) => Ok(None),
        }
    }

    /// Marks a project as busy. Fails while it already runs or an app update is in progress (in any launcher).
    pub fn start(&self, id: &str) -> Result<(), String> {
        let mut b = self.lock();
        if b.updating {
            return Err(UPDATING.into());
        }
        if b.projects.contains(id) {
            return Err("already running".into());
        }
        if b.projects.is_empty() {
            b.held = self.acquire(Mode::Shared).map_err(|()| UPDATING.to_string())?;
        }
        b.projects.insert(id.to_string());
        Ok(())
    }

    pub fn finish(&self, id: &str) {
        let mut b = self.lock();
        if b.projects.remove(id) && b.projects.is_empty() && !b.updating {
            b.held = None; // closing the file releases the shared lock
        }
    }

    pub fn contains(&self, id: &str) -> bool {
        self.lock().projects.contains(id)
    }

    pub fn running(&self) -> Vec<String> {
        self.lock().projects.iter().cloned().collect()
    }

    /// Reserves the app for installing an update: only when nothing runs here or in another launcher.
    pub fn begin_update(&self) -> Result<(), String> {
        let mut b = self.lock();
        if !b.projects.is_empty() {
            return Err(IN_USE.into());
        }
        if b.updating {
            return Err(UPDATING.into());
        }
        b.held = self.acquire(Mode::Exclusive).map_err(|()| IN_USE.to_string())?;
        b.updating = true;
        Ok(())
    }

    /// Releases the reservation after a failed or cancelled update.
    pub fn end_update(&self) {
        let mut b = self.lock();
        if b.updating {
            b.updating = false;
            b.held = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_waits_for_running_work() {
        let b = Busy::default();
        b.start("pack").unwrap();
        assert_eq!(b.begin_update(), Err(IN_USE.into()));
        b.finish("pack");
        b.begin_update().unwrap();
    }

    #[test]
    fn nothing_starts_while_updating() {
        let b = Busy::default();
        b.begin_update().unwrap();
        assert_eq!(b.start("pack"), Err(UPDATING.into()));
        assert!(b.running().is_empty());
        b.end_update();
        b.start("pack").unwrap();
        assert!(b.contains("pack"));
    }

    #[test]
    fn second_update_is_refused() {
        let b = Busy::default();
        assert_eq!(b.begin_update(), Ok(()));
        assert_eq!(b.begin_update(), Err(UPDATING.into()));
        b.end_update();
        assert_eq!(b.begin_update(), Ok(()));
    }

    #[test]
    fn same_project_twice_is_refused() {
        let b = Busy::default();
        b.start("pack").unwrap();
        assert!(b.start("pack").is_err());
        b.start("other").unwrap();
    }

    // Two Busy values on one lock file stand for two launcher processes: the OS lock
    // conflicts between separate opens of the file, in one process as across two.
    fn two_launchers() -> (tempfile_dir::Dir, Busy, Busy) {
        let d = tempfile_dir::Dir::new();
        let path = d.0.join("data ä").join("busy.lock");
        (d, Busy::with_lock_file(path.clone()), Busy::with_lock_file(path))
    }

    #[test]
    fn an_update_waits_for_a_game_in_another_launcher() {
        let (_d, a, b) = two_launchers();
        a.start("pack").unwrap();
        assert_eq!(b.begin_update(), Err(IN_USE.into()));
        a.finish("pack");
        b.begin_update().unwrap();
    }

    #[test]
    fn nothing_starts_in_another_launcher_while_one_updates() {
        let (_d, a, b) = two_launchers();
        a.begin_update().unwrap();
        assert_eq!(b.start("pack"), Err(UPDATING.into()));
        assert!(b.running().is_empty());
        a.end_update();
        b.start("pack").unwrap();
        b.start("other").unwrap();
        b.finish("pack");
        assert_eq!(a.begin_update(), Err(IN_USE.into()), "one project still runs");
    }

    #[test]
    fn a_crashed_launcher_does_not_block_updates() {
        let (_d, a, b) = two_launchers();
        a.start("pack").unwrap();
        drop(a); // the process is gone: the OS releases its lock, the file stays
        b.begin_update().unwrap();
    }

    /// A temporary folder without new dependencies.
    mod tempfile_dir {
        pub struct Dir(pub std::path::PathBuf);
        impl Dir {
            pub fn new() -> Self {
                use std::sync::atomic::{AtomicU32, Ordering};
                static N: AtomicU32 = AtomicU32::new(0);
                let p = std::env::temp_dir().join(format!("ezl-busy-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
                let _ = std::fs::remove_dir_all(&p);
                std::fs::create_dir_all(&p).unwrap();
                Dir(p)
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }

    #[test]
    fn a_poisoned_mutex_does_not_drop_the_busy_guard() {
        let busy = Busy::default();
        assert_eq!(busy.start("pack"), Ok(()));
        let _ = std::panic::catch_unwind(|| {
            let _guard = busy.lock();
            panic!("simulated task panic");
        });
        assert_eq!(busy.begin_update(), Err(IN_USE.into()));
        busy.finish("pack");
        assert_eq!(busy.begin_update(), Ok(()));
    }
}
