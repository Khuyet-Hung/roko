use rmcp::{
    RoleServer, ServiceExt,
    transport::{async_rw::AsyncRwTransport, io::stdio_pipes},
};
use roko_mcp::{HeadlessServer, MAX_INPUT_LINE_BYTES};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let mode = args
        .next()
        .ok_or("usage: roko-mcp-server --root <directory> | --connect <descriptor>")?;
    let path = std::path::PathBuf::from(args.next().ok_or("mode requires a path")?);
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let server = if mode == "--root" {
        HeadlessServer::new(path)?
    } else if mode == "--connect" {
        HeadlessServer::connect(path)?
    } else {
        return Err("usage: roko-mcp-server --root <directory> | --connect <descriptor>".into());
    };
    let (reader, writer) = stdio_pipes();
    let transport = AsyncRwTransport::<RoleServer, _, _>::new(reader, writer)
        .with_max_line_length(MAX_INPUT_LINE_BYTES);
    server.serve(transport).await?.waiting().await?;
    Ok(())
}
