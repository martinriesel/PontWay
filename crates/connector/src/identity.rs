//! The connector's own key, kept across restarts.

use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    path::Path,
};

use anyhow::Context;
use iroh::SecretKey;

const KEY_FILE: &str = "connector.key";
const TEMPORARY_FILE: &str = "connector.key.new";

/// Reads the key from `dir`, creating it on first start.
///
/// A damaged file is an error: replacing it silently would break every existing link.
pub fn load_or_create(dir: &Path) -> anyhow::Result<SecretKey> {
    let path = dir.join(KEY_FILE);
    match fs::read(&path) {
        Ok(bytes) => SecretKey::try_from(bytes.as_slice())
            .ok()
            .with_context(|| format!("{} is damaged", path.display())),
        Err(error) if error.kind() == ErrorKind::NotFound => create(dir, &path),
        Err(error) => Err(error).with_context(|| format!("could not read {}", path.display())),
    }
}

/// Writes a temporary file and renames it, so an interrupted start never leaves half a key.
fn create(dir: &Path, path: &Path) -> anyhow::Result<SecretKey> {
    let temporary = dir.join(TEMPORARY_FILE);
    let key = SecretKey::generate();
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(&temporary)
        .and_then(|mut file| {
            file.write_all(&key.to_bytes())?;
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, path))
        .with_context(|| format!("could not write {}", path.display()))?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_key_is_used_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();

        let first = load_or_create(dir.path()).unwrap();
        let second = load_or_create(dir.path()).unwrap();

        assert_eq!(first.public(), second.public());
    }

    #[test]
    fn an_interrupted_first_start_is_recovered() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(TEMPORARY_FILE), b"half").unwrap();

        let first = load_or_create(dir.path()).unwrap();

        assert_eq!(first.public(), load_or_create(dir.path()).unwrap().public());
    }

    #[test]
    fn a_damaged_key_is_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(KEY_FILE), b"short").unwrap();

        assert!(load_or_create(dir.path()).is_err());
        assert_eq!(fs::read(dir.path().join(KEY_FILE)).unwrap(), b"short");
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_read_the_key() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();

        load_or_create(dir.path()).unwrap();

        let mode = fs::metadata(dir.path().join(KEY_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
