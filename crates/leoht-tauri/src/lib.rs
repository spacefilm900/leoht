//! Leoht's React + Tauri front end: a time-boxed proof (task LM-9, ADR-0011 **Proposed**).
//!
//! The engine is unchanged: [`bridge`] runs `leoht-backend` (the same writer, query and
//! thumbnail threads the egui app uses) and routes its news; [`view`] keeps the folder tree and
//! selection with `leoht-ui-model`'s rules; [`thumbs`] serves thumbnail files to the web view
//! over a `leoht://` protocol, as bytes. The React code in `web/` only draws what it is sent
//! and reports what the user does; it holds no engine logic.
//!
//! Everything except `app` and the command wrappers is plain Rust, tested without a window.

mod app;
pub mod bench;
pub mod bridge;
pub mod colour;
mod commands;
pub mod dto;
pub mod layout;
pub mod names;
pub mod present;
pub mod start;
pub mod thumbs;
pub mod view;

pub use app::run;
