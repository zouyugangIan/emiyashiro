//! Save payload compression, checksums, and atomic writes.

use atomicwrites::{AtomicFile, OverwriteBehavior};
use std::fs;
use std::io::{self, Cursor, Write};
use std::path::Path;

const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

/// Compresses data using Zstd.
///
/// # Arguments
/// * `data` - The raw byte slice to compress.
/// * `level` - The compression level (0-19).
pub fn compress_data(data: &[u8], level: u32) -> Result<Vec<u8>, std::io::Error> {
    let zstd_level = level.min(19) as i32;
    zstd::stream::encode_all(Cursor::new(data), zstd_level)
}

/// Decompresses data using supported compression formats.
///
/// # Arguments
/// * `data` - The compressed byte slice.
pub fn decompress_data(data: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    if data.starts_with(&ZSTD_MAGIC) {
        return zstd::stream::decode_all(Cursor::new(data));
    }

    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "Unsupported compressed format",
    ))
}

/// Decodes a file payload into UTF-8 JSON string.
/// Supports plain JSON and Zstd payloads.
pub fn decode_file_payload(file_data: &[u8]) -> Result<String, std::io::Error> {
    let decoded = if is_compressed(file_data) {
        decompress_data(file_data)?
    } else {
        file_data.to_vec()
    };

    String::from_utf8(decoded)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
}

/// Checks if data is compressed by looking for known magic numbers.
pub fn is_compressed(data: &[u8]) -> bool {
    data.starts_with(&ZSTD_MAGIC)
}

/// Calculates a checksum for a slice of bytes using BLAKE3.
///
/// # Arguments
/// * `data` - The byte slice to hash.
pub fn calculate_checksum(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
}

/// Atomically writes file bytes to target path.
pub fn atomic_write_file(path: &Path, data: &[u8]) -> Result<(), std::io::Error> {
    atomic_write(path, data, OverwriteBehavior::AllowOverwrite)
}

pub(super) fn atomic_create_file(path: &Path, data: &[u8]) -> io::Result<()> {
    atomic_write(path, data, OverwriteBehavior::DisallowOverwrite)
}

fn atomic_write(path: &Path, data: &[u8], mode: OverwriteBehavior) -> io::Result<()> {
    let target = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|_| path.to_path_buf())
        .unwrap_or(std::env::current_dir()?.join(path));

    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }

    AtomicFile::new(&target, mode)
        .write(|file| file.write_all(data))
        .map_err(|error| io::Error::other(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_file_supports_relative_path_without_parent() {
        let relative = std::path::PathBuf::from(format!(
            "emiyashiro-relative-write-{}.json",
            uuid::Uuid::new_v4()
        ));

        atomic_write_file(&relative, br#"{"ok":true}"#).expect("write should succeed");
        let saved = fs::read(&relative).expect("saved file should be readable");
        assert_eq!(saved, br#"{"ok":true}"#);

        let _ = fs::remove_file(relative);
    }
}
