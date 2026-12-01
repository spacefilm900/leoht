//! Thumbnails on demand: the service a grid asks for the pictures it is about to draw.
//!
//! `Library::make_thumbnails` makes every thumbnail in one run, which is right for the command
//! line. A window needs the opposite: the few pictures on screen now, first, and nothing for
//! rows the user has already scrolled past. [`ThumbService`] is a small pool of worker threads
//! behind a priority queue ([`queue`]) that
//!
//! * serves photos on screen before the prefetch margin, and the newest request first;
//! * merges repeated requests for the same photo and size, in the queue and in flight;
//! * cancels the work of an older view in one call;
//! * keeps the line bounded, and keeps memory bounded: every decode goes through the shared
//!   [`MemoryBudget`](leoht_thumb::MemoryBudget), however many requests arrive;
//! * answers through a channel with plain data, and calls a wake-up function so a UI knows to
//!   look. It holds no UI type.
//!
//! The service never writes the catalog. A worker that had to read a file to learn its hash, or
//! found it damaged, reports the updated photo row in the result and the owner of the catalog
//! (the backend's writer) saves it.

pub mod queue;
mod service;
mod types;
mod work;

pub use queue::{Job, Key, Priority};
pub use service::ThumbService;
pub use types::{ServiceOptions, Stats, ThumbOutcome, ThumbResult, default_workers};

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
