//! Endstone: a Minecraft: Java Edition server framework built on sandstone.
//!
//! The core is a library, so plugin crates and other binaries can use it. `main.rs` is the
//! default server binary.

pub mod config;
pub mod game;
pub mod network;
pub mod plugin;
pub mod server;
pub mod storage;
pub mod world;

pub use config::ServerConfig;
pub use server::{Server, ServerBuilder};
