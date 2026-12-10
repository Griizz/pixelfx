//! A client for `omp --mode rpc` (newline-delimited JSON over stdio, spec `omp://rpc.md`).
//!
//! Blocking std threads and channels, no async runtime. [`Client::spawn`] starts the
//! process and negotiates protocol v2; [`Event`]s stream out of the returned receiver.

mod client;
mod frame;
mod types;

pub use client::{Client, ExitInfo, RpcError, SpawnConfig};
pub use frame::{FrameDecoder, FrameError, LineReader, LineStatus, DEFAULT_MAX_REASSEMBLED, MAX_LINE};
pub use types::*;
