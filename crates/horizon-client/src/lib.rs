//! Gameplay and startup, above the reusable client library.
// No `#![recursion_limit]` or other inner attribute horizon-mixins doesn't know here: the
// launcher's horizon-mixins then rejects every native mod targeting this crate (#8169).
// `deny`, not `forbid`, so the two player-installed native-mod opening sites
// (game/prebuilt_mods.rs, game/sdk_mods.rs) can allow it locally with their
// SAFETY notes; everywhere else in this crate it stays an error.
#![cfg_attr(not(target_os = "android"), deny(unsafe_code))]
extern crate self as horizon_client;
pub use horizon_client_lib::*;
pub mod entry;
pub mod game;
pub mod mod_api;
