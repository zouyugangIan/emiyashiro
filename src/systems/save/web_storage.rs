//! Browser saves use the same uncompressed JSON and checksums as desktop.
//! The browser owns persistence and quotas. Never enumerate other applications' data.
use std::io::{self, Error, ErrorKind};
use std::path::{Path, PathBuf};
use web_sys::Storage;

const PREFIX: &str = "emiyashiro:local:";

fn storage() -> io::Result<Storage> {
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .ok_or_else(|| Error::new(ErrorKind::PermissionDenied, "Browser storage unavailable"))
}

fn key(path: &Path) -> String {
    format!("{PREFIX}{}", path.display())
}

pub(crate) fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    storage()?
        .get_item(&key(path.as_ref()))
        .map_err(|_| Error::other("Cannot read browser storage"))?
        .ok_or_else(|| Error::from(ErrorKind::NotFound))
}

pub(super) fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    read_to_string(path).map(String::into_bytes)
}

pub(super) fn exists(path: impl AsRef<Path>) -> io::Result<bool> {
    storage()?
        .get_item(&key(path.as_ref()))
        .map(|value| value.is_some())
        .map_err(|_| Error::other("Cannot check browser storage"))
}

pub(super) fn list(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let db = storage()?;
    let failure = |_| Error::other("Cannot list browser saves");
    let mut paths = Vec::new();
    for i in 0..db.length().map_err(failure)? {
        if let Some(name) = db.key(i).map_err(failure)?
            && let Some(path) = name.strip_prefix(PREFIX)
            && Path::new(path).parent() == Some(dir)
        {
            paths.push(PathBuf::from(path));
        }
    }
    Ok(paths)
}

pub(super) fn decode_file_payload(data: &[u8]) -> io::Result<String> {
    String::from_utf8(data.to_vec()).map_err(|e| Error::new(ErrorKind::InvalidData, e))
}

pub(crate) fn calculate_checksum(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
}

pub(crate) fn atomic_write_file(path: &Path, data: &[u8]) -> io::Result<()> {
    let value = std::str::from_utf8(data).map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
    storage()?
        .set_item(&key(path), value)
        .map_err(|_| Error::other("Cannot save. Check your browser storage quota."))
}

pub(super) fn atomic_create_file(path: &Path, data: &[u8]) -> io::Result<()> {
    if exists(path)? {
        return Err(ErrorKind::AlreadyExists.into());
    }
    atomic_write_file(path, data)
}

pub(super) fn remove_file(path: &Path) -> io::Result<()> {
    storage()?
        .remove_item(&key(path))
        .map_err(|_| Error::other("Cannot remove browser save"))
}

// localStorage only guarantees atomicity per key. Copy first to avoid data loss.
pub(super) fn move_atomic(from: &Path, to: &Path) -> io::Result<()> {
    atomic_create_file(to, &read(from)?)?;
    if let Err(error) = remove_file(from) {
        let _ = remove_file(to);
        return Err(error);
    }
    Ok(())
}
