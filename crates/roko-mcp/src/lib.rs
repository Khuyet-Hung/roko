pub const MAX_INPUT_LINE_BYTES: usize = 24 * 1024 * 1024;
pub const MAX_PIXEL_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_BATCH_PIXEL_BYTES: usize = 16 * 1024 * 1024;
mod backend;
mod convert;
mod fault;
mod output;
mod owner;
mod paths;
mod resources;
mod schema;
mod server;

pub use server::HeadlessServer;
