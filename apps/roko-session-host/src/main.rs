fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--root")) {
        return Err("usage: roko-session-host --root <existing-directory>".into());
    }
    let root = args.next().ok_or("--root requires a directory")?;
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let root = std::path::PathBuf::from(root);
    let owner = roko_session::GatewayHost::start(&root)?;
    let bridge = roko_bridge::BridgeHost::start(owner.handle(), &root)?;
    println!("{}", bridge.descriptor_path().display());
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    drop(bridge);
    drop(owner);
    Ok(())
}
