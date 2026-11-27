//! Endstone: a framework for building custom Minecraft: Java Edition servers, built on sandstone.
//!
//! The core does very little by default: it has no worlds and no vanilla mechanics. Add a plugin
//! that makes instances and selects the instance of each new player (see the `two_instances`
//! example). The optional `endstone-vanilla` crate has the vanilla folder layout and player data.

pub mod attachment;
pub mod config;
pub mod game;
pub mod instance;
pub mod network;
pub mod player;
pub mod plugin;
pub mod server;

pub use attachment::Attachments;
pub use config::ServerConfig;
pub use game::GameContext;
pub use instance::{Instance, InstanceId, Instances};
pub use player::{Player, PlayerId, PlayerPreJoin, Players, Vec3};
pub use plugin::{EventResult, Plugin};
pub use server::{Server, ServerBuilder};

/// The sandstone version that this Endstone uses, so plugins can use the same packet types.
pub use sandstone;
