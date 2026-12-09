mod client;
pub mod convert;
mod endpoint;
mod error;
mod frame;
mod host;
pub mod output;
pub mod protocol;
pub mod schema;
mod security;
mod service;
mod transfer_output;

pub use client::BridgeClient;
pub use error::BridgeError;
pub use host::BridgeHost;
pub const MAX_INPUT_LINE_BYTES: usize = 24 * 1024 * 1024;
pub const MAX_PIXEL_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_BATCH_PIXEL_BYTES: usize = 16 * 1024 * 1024;
