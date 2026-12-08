use crate::{Error, Result};
use std::{fs::File, io::Write, path::Path};

pub(crate) fn atomic_write(path: &Path, write: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    write(temporary.as_file_mut())?;
    temporary.as_file_mut().flush()?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(path)
        .map_err(|error| Error::Io(error.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_write_preserves_original_and_removes_temporary_file() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("existing.roko");
        std::fs::write(&destination, b"previous project").unwrap();
        let result = atomic_write(&destination, |file| {
            file.write_all(b"partial replacement")?;
            Err(Error::Io(std::io::Error::other("injected write failure")))
        });
        assert!(result.is_err());
        assert_eq!(std::fs::read(destination).unwrap(), b"previous project");
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}
