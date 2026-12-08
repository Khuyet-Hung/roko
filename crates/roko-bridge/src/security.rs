use std::{io, path::Path};

pub(crate) fn reject_link(path: &Path) -> io::Result<()> {
    let metadata = path.symlink_metadata()?;
    if metadata.file_type().is_symlink() {
        return Err(denied());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return Err(denied());
        }
    }
    Ok(())
}

fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "endpoint must be private and owned by the current user",
    )
}

#[cfg(windows)]
fn context(operation: &str, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{operation}: {error}"))
}

#[cfg(windows)]
pub(crate) fn protect(path: &Path) -> io::Result<()> {
    use windows_permissions::{
        LocalBox, SecurityDescriptor,
        constants::{SeObjectType, SecurityInformation},
        utilities, wrappers,
    };
    reject_link(path)?;
    let user = utilities::current_process_sid()
        .map_err(|error| context("read process identity", error))?;
    let descriptor: LocalBox<SecurityDescriptor> =
        format!("O:{user}D:P(A;OICI;FA;;;{user})(A;OICI;FA;;;SY)").parse()?;
    wrappers::SetNamedSecurityInfo(
        path.as_os_str(),
        SeObjectType::SE_FILE_OBJECT,
        SecurityInformation::Dacl | SecurityInformation::ProtectedDacl | SecurityInformation::Owner,
        descriptor.owner(),
        None,
        descriptor.dacl(),
        None,
    )
    .map_err(|error| context("protect endpoint directory", error))?;
    verify(path)
}

#[cfg(windows)]
pub(crate) fn verify(path: &Path) -> io::Result<()> {
    use windows_permissions::{
        LocalBox, Sid,
        constants::{AceType, SeObjectType, SecurityInformation},
        utilities, wrappers,
    };
    reject_link(path)?;
    let user = utilities::current_process_sid()?;
    let system: LocalBox<Sid> = "S-1-5-18".parse()?;
    let descriptor = wrappers::GetNamedSecurityInfo(
        path.as_os_str(),
        SeObjectType::SE_FILE_OBJECT,
        SecurityInformation::Owner | SecurityInformation::Dacl,
    )
    .map_err(|error| context("verify endpoint permissions", error))?;
    if descriptor.owner() != Some(&*user) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "endpoint owner does not match current user",
        ));
    }
    let acl = descriptor.dacl().ok_or_else(denied)?;
    if acl.len() == 0 {
        return Err(denied());
    }
    for index in 0..acl.len() {
        let ace = acl.get_ace(index).ok_or_else(denied)?;
        if ace.ace_type() != AceType::ACCESS_ALLOWED_ACE_TYPE
            || (ace.sid() != Some(&*user) && ace.sid() != Some(&*system))
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "endpoint ACL rejected: type={:?}, user={}, system={}",
                    ace.ace_type(),
                    ace.sid() == Some(&*user),
                    ace.sid() == Some(&*system)
                ),
            ));
        }
    }
    Ok(())
}

#[cfg(unix)]
pub(crate) fn protect(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    reject_link(path)?;
    let mode = if path.is_dir() { 0o700 } else { 0o600 };
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    verify(path)
}

#[cfg(unix)]
pub(crate) fn verify(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    reject_link(path)?;
    let metadata = path.symlink_metadata()?;
    if metadata.uid() != rustix::process::getuid().as_raw() || metadata.mode() & 0o077 != 0 {
        return Err(denied());
    }
    Ok(())
}
