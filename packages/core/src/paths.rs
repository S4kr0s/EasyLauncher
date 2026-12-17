//! On-disk layout of the launcher's data directory (`meta/` mimics `.minecraft`).
use anyhow::{bail, ensure, Result};
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Paths { pub root: PathBuf }

impl Paths {
    pub fn default_root() -> PathBuf {
        std::env::var_os("EASYLAUNCHER_HOME").map(PathBuf::from)
            .unwrap_or_else(|| dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("EasyLauncher"))
    }
    pub fn new(root: impl Into<PathBuf>) -> Self { Self { root: root.into() } }
    pub fn cache_objects(&self) -> PathBuf { self.root.join("cache/objects") }
    pub fn object(&self, sha1: &str) -> Result<PathBuf> {
        let low = sha1.to_ascii_lowercase();
        Ok(self.cache_objects().join(crate::hash::prefix(&low)?).join(&low))
    }
    pub fn instances(&self) -> PathBuf { self.root.join("instances") }
    pub fn instance(&self, id: &str) -> PathBuf { self.instances().join(id) }
    pub fn meta(&self) -> PathBuf { self.root.join("meta") }
    pub fn versions(&self) -> PathBuf { self.meta().join("versions") }
    pub fn libraries(&self) -> PathBuf { self.meta().join("libraries") }
    pub fn assets(&self) -> PathBuf { self.meta().join("assets") }
    pub fn runtimes(&self) -> PathBuf { self.root.join("runtimes") }
    pub fn installers(&self) -> PathBuf { self.meta().join("installers") }
    pub fn settings_file(&self) -> PathBuf { self.root.join("settings.json") }
    pub fn accounts_file(&self) -> PathBuf { self.root.join("accounts.json") }
    pub fn library_file(&self) -> PathBuf { self.root.join("library.json") }
}

pub fn safe_join(base: &Path, rel: &str) -> Result<PathBuf> {
    ensure!(!rel.is_empty() && !rel.contains("//") && !rel.contains(['\\', ':', '\0']) && !rel.split('/').any(|p| p == "." || p.ends_with([' ', '.'])),
        "invalid path {rel:?} (use forward slashes)");
    let mut out = base.to_path_buf();
    for (i, c) in Path::new(rel).components().enumerate() {
        match c {
            Component::Normal(s) => {
                ensure!(!(i == 0 && s.eq_ignore_ascii_case(".easylauncher")), "path {rel:?} targets the launcher's state folder");
                out.push(s);
            }
            _ => bail!("path {rel:?} must be relative and stay inside the instance"),
        }
    }
    Ok(out)
}

pub fn component(name: &str) -> Result<&str> {
    ensure!(!name.contains('/'), "invalid file name {name:?}");
    safe_join(Path::new(""), name)?;
    Ok(name)
}

pub fn rel_path(base: &Path, path: &Path) -> Result<String> {
    Ok(path.strip_prefix(base)?.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"))
}

pub fn reject_link(path: &Path) -> Result<()> {
    match path.symlink_metadata() {
        Ok(m) if m.is_symlink() => bail!("refusing symbolic link {}", path.display()),
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

pub fn checked_join(base: &Path, rel: &str) -> Result<PathBuf> {
    let path = safe_join(base, rel)?;
    reject_link(base)?;
    for item in path.ancestors().take_while(|p| *p != base) { reject_link(item)?; }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_escapes() {
        let b = Path::new("/x");
        assert!(safe_join(b, "../a").is_err());
        assert!(safe_join(b, "/etc/passwd").is_err());
        assert!(safe_join(b, "a/../../b").is_err());
        assert!(safe_join(b, ".easylauncher/state.json").is_err());
        assert!(safe_join(b, "a\\b").is_err());
        assert_eq!(safe_join(b, "mods/a.jar").unwrap(), Path::new("/x/mods/a.jar"));
    }
}
