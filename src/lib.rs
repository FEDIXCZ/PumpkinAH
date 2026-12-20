//! PumpkinAH: an auction house for the Pumpkin Minecraft server.
//!
//! The money, config, gui_config, lang, nbt, store, browse, ids, update and upgrade modules are pure and build on
//! every target, so `cargo test` runs on the host. Everything that talks to the server only
//! exists in the wasm component build.

pub mod browse;
pub mod config;
pub mod gui_config;
pub mod ids;
pub mod jsonc;
pub mod lang;
pub mod money;
pub mod nbt;
pub mod store;
pub mod update;
pub mod upgrade;

#[cfg(target_family = "wasm")]
mod actions;
#[cfg(target_family = "wasm")]
mod commands;
#[cfg(target_family = "wasm")]
mod economy;
#[cfg(target_family = "wasm")]
mod events;
#[cfg(target_family = "wasm")]
mod gui;
#[cfg(target_family = "wasm")]
mod http;
#[cfg(target_family = "wasm")]
mod items;
#[cfg(target_family = "wasm")]
mod plugin;
#[cfg(target_family = "wasm")]
mod state;
#[cfg(target_family = "wasm")]
mod updater;

/// A player's id as the store keeps it.
#[cfg(target_family = "wasm")]
pub(crate) fn player_id(player: &pumpkin_plugin_api::Player) -> String {
    let id = player.get_id();
    ids::uuid_string(id.high, id.low)
}

/// The online player with this id, if any.
#[cfg(target_family = "wasm")]
pub(crate) fn player_by_id(
    server: &pumpkin_plugin_api::Server,
    id: &str,
) -> Option<pumpkin_plugin_api::Player> {
    let (high, low) = ids::parse_uuid(id)?;
    server.get_player_by_uuid(pumpkin_plugin_api::uuid::Uuid { high, low })
}
