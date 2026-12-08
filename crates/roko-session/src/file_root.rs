use crate::GatewayError;
use std::path::{Component, Path, PathBuf};

pub struct FileRoot(PathBuf);

impl FileRoot {
    pub fn new(path: &Path) -> std::io::Result<Self> {
        let path = path.canonicalize()?;
        if !path.is_dir() {
            return Err(std::io::Error::other("root must be an existing directory"));
        }
        Ok(Self(path))
    }

    pub fn candidate(&self, input: &str, extension: &str) -> Result<PathBuf, GatewayError> {
        let denied = || {
            GatewayError::new(
                "PATH_DENIED",
                "use a portable relative file path inside the configured root",
            )
        };
        if input.is_empty()
            || input.len() > 4096
            || input.contains(['\\', ':'])
            || input.chars().any(char::is_control)
        {
            return Err(denied());
        }
        let path = Path::new(input);
        for component in path.components() {
            let Component::Normal(name) = component else {
                return Err(denied());
            };
            let name = name.to_str().ok_or_else(denied)?;
            let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
            let reserved = [
                "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
                "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8",
                "LPT9",
            ];
            if name.ends_with([' ', '.']) || reserved.contains(&stem.as_str()) {
                return Err(denied());
            }
        }
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
        {
            return Err(GatewayError::new(
                "INVALID_EXTENSION",
                format!("expected .{extension}"),
            ));
        }
        Ok(self.0.join(path))
    }

    pub fn authorize(&self, destination: &Path, read: bool) -> Result<(), GatewayError> {
        let denied = || {
            GatewayError::new(
                "PATH_DENIED",
                "file target must stay inside the configured root",
            )
        };
        if read || destination.symlink_metadata().is_ok() {
            let existing = destination
                .canonicalize()
                .map_err(|error| GatewayError::new("IO_ERROR", error.to_string()))?;
            if !existing.starts_with(&self.0) {
                return Err(denied());
            }
            if read {
                return Ok(());
            }
        }
        let parent = destination
            .parent()
            .ok_or_else(denied)?
            .canonicalize()
            .map_err(|error| GatewayError::new("IO_ERROR", error.to_string()))?;
        if !parent.starts_with(&self.0) {
            return Err(denied());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_requires_an_existing_directory_and_write_parent() {
        let root = tempfile::tempdir().unwrap();
        let scope = FileRoot::new(root.path()).unwrap();
        let candidate = scope.candidate("nested/image.png", "png").unwrap();
        assert!(scope.authorize(&candidate, false).is_err());
        assert!(FileRoot::new(&root.path().join("missing")).is_err());
        std::fs::write(root.path().join("file"), b"x").unwrap();
        assert!(FileRoot::new(&root.path().join("file")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn canonical_checks_reject_symlinked_files_and_parents_outside_root() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("source.roko"), b"x").unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("escape")).unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("source.roko"),
            root.path().join("source.roko"),
        )
        .unwrap();
        let scope = FileRoot::new(root.path()).unwrap();
        for (path, extension, read) in [
            ("escape/out.png", "png", false),
            ("source.roko", "roko", true),
        ] {
            let candidate = scope.candidate(path, extension).unwrap();
            assert_eq!(
                scope.authorize(&candidate, read).unwrap_err().code,
                "PATH_DENIED"
            );
        }
    }
}
