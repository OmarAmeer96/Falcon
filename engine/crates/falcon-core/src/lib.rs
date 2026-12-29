//! Falcon's download engine. Portable Rust: only `platform` has OS-specific code.

pub mod batch;
pub mod categories;
pub mod checksum;
pub mod creds;
pub mod engine;
pub mod error;
pub mod filename;
pub mod grabber;
pub mod ftp;
pub mod import_export;
pub mod limiter;
pub mod links;
pub mod media;
pub mod net;
pub mod platform;
pub mod scan;
pub mod schedule;
pub mod source;
pub mod startup;
pub mod store;
pub mod update;
mod vault;
pub mod web;
pub mod winhttp;
pub mod zip_remote;

pub use engine::{AddRequest, Engine, EngineConfig, JobEvent, Progress, ProgressBatch};
pub use error::{Error, Result};
pub use store::{HashAlgo, QueueRecord, State};
