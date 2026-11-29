//! Which long-running work is in flight, so a self-update never replaces or
//! closes the app while a game or pack install runs, and nothing new starts
//! while an update is being installed.

use std::collections::HashSet;
use std::sync::Mutex;

#[derive(Default)]
struct Inner {
    projects: HashSet<String>,
    updating: bool,
}

#[derive(Default)]
pub struct Busy(Mutex<Inner>);

pub const UPDATING: &str = "EasyLauncher is installing an update. Try again after it restarts.";
pub const IN_USE: &str = "Close the game and wait for installs to finish, then update.";

impl Busy {
    /// Marks a project as busy. Fails while it already runs or an app update is in progress.
    pub fn start(&self, id: &str) -> Result<(), String> {
        let mut b = self.0.lock().unwrap();
        if b.updating {
            return Err(UPDATING.into());
        }
        if !b.projects.insert(id.to_string()) {
            return Err("already running".into());
        }
        Ok(())
    }

    pub fn finish(&self, id: &str) {
        self.0.lock().unwrap().projects.remove(id);
    }

    pub fn contains(&self, id: &str) -> bool {
        self.0.lock().unwrap().projects.contains(id)
    }

    pub fn running(&self) -> Vec<String> {
        self.0.lock().unwrap().projects.iter().cloned().collect()
    }

    /// Reserves the app for installing an update: only when nothing runs.
    pub fn begin_update(&self) -> Result<(), String> {
        let mut b = self.0.lock().unwrap();
        if !b.projects.is_empty() {
            return Err(IN_USE.into());
        }
        if b.updating {
            return Err(UPDATING.into());
        }
        b.updating = true;
        Ok(())
    }

    /// Releases the reservation after a failed or cancelled update.
    pub fn end_update(&self) {
        self.0.lock().unwrap().updating = false;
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
}
