//! Falcon's download engine. Portable Rust: only `platform` has OS-specific code.

pub mod checksum;
pub mod engine;
pub mod error;
pub mod filename;
pub mod ftp;
pub mod limiter;
pub mod platform;
pub mod source;
pub mod store;

pub use engine::{AddRequest, Engine, EngineConfig, Progress, ProgressBatch};
pub use error::{Error, Result};
pub use store::{HashAlgo, State};
