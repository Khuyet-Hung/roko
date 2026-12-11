use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const MAX_RECOVERY_FILES: usize = 128;
pub const MAX_RECOVERY_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct RecoveryEntry {
    pub path: PathBuf,
    pub bytes: u64,
    pub modified: SystemTime,
}

pub(crate) fn checked_directory(path: &Path) -> Result<(), String> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() || reparse(&metadata) {
        return Err(format!(
            "Recovery directory must be a real directory: {}",
            path.display()
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn reparse(metadata: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
fn reparse(_: &std::fs::Metadata) -> bool {
    false
}

pub(crate) fn scan(root: &Path) -> Result<Vec<RecoveryEntry>, String> {
    checked_directory(root)?;
    let mut entries = Vec::new();
    let mut visited = 0;
    let mut bytes = 0_u64;
    for directory in std::fs::read_dir(root).map_err(|error| error.to_string())? {
        visited += 1;
        if visited > 1024 {
            return Err("Recovery directory entry limit exceeded".into());
        }
        let directory = directory.map_err(|error| error.to_string())?;
        let path = directory.path();
        if directory
            .file_name()
            .to_string_lossy()
            .parse::<crate::SessionId>()
            .is_err()
        {
            return Err(format!(
                "Unrecognized recovery directory: {}",
                path.display()
            ));
        }
        checked_directory(&path)?;
        for file in std::fs::read_dir(&path).map_err(|error| error.to_string())? {
            visited += 1;
            if visited > 1024 {
                return Err("Recovery directory entry limit exceeded".into());
            }
            let file = file.map_err(|error| error.to_string())?;
            let path = file.path();
            let metadata = std::fs::symlink_metadata(&path).map_err(|error| error.to_string())?;
            if metadata.file_type().is_symlink() || reparse(&metadata) || !metadata.is_file() {
                return Err(format!("Unsafe recovery entry: {}", path.display()));
            }
            let generation = path
                .file_stem()
                .and_then(|name| name.to_str())
                .and_then(|name| name.parse::<u64>().ok());
            if path.extension().and_then(|extension| extension.to_str()) == Some("roko")
                && generation.is_none_or(|generation| generation == 0)
            {
                return Err("Invalid recovery generation".into());
            }
            bytes = bytes
                .checked_add(metadata.len())
                .ok_or("Recovery size overflow")?;
            if entries.len() >= MAX_RECOVERY_FILES || bytes > MAX_RECOVERY_BYTES {
                return Err("Recovery storage quota exceeded; preserve needed snapshots and clean the recovery directory".into());
            }
            entries.push(RecoveryEntry {
                path,
                bytes: metadata.len(),
                modified: metadata.modified().map_err(|error| error.to_string())?,
            });
        }
    }
    entries.sort_by(|left, right| {
        right
            .modified
            .cmp(&left.modified)
            .then_with(|| left.path.cmp(&right.path))
    });
    Ok(entries)
}

pub(crate) fn admit(
    entries: &[RecoveryEntry],
    path: &Path,
    info: &crate::DocumentInfo,
) -> Result<(), String> {
    let existing = entries.iter().find(|entry| entry.path == path);
    let bytes: u64 = entries.iter().map(|entry| entry.bytes).sum();
    let raster = u64::from(info.width)
        * u64::from(info.height)
        * 4
        * info.layers.len() as u64
        * info.frames.len() as u64;
    let projected = bytes - existing.map_or(0, |entry| entry.bytes) + raster + 65552;
    if (existing.is_none() && entries.len() >= MAX_RECOVERY_FILES) || projected > MAX_RECOVERY_BYTES
    {
        return Err("Recovery storage quota exceeded; previous snapshots were preserved".into());
    }
    Ok(())
}
