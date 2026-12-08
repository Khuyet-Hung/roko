use rmcp::{
    RoleServer, ServiceExt,
    transport::{async_rw::AsyncRwTransport, io::stdio_pipes},
};
use roko_mcp::{HeadlessServer, MAX_INPUT_LINE_BYTES};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--root")) {
        return Err("usage: roko-mcp-server --root <existing-directory>".into());
    }
    let root = args.next().ok_or("--root requires a directory")?;
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let server = HeadlessServer::new(std::path::PathBuf::from(root))?;
    let (reader, writer) = stdio_pipes();
    let transport = AsyncRwTransport::<RoleServer, _, _>::new(reader, writer)
        .with_max_line_length(MAX_INPUT_LINE_BYTES);
    server.serve(transport).await?.waiting().await?;
    Ok(())
}
