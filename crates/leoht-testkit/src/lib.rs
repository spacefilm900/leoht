//! Test support: deterministic synthetic photo libraries and fixture builders.
//!
//! Given the same [`LibrarySpec`] it always writes byte-identical files, so
//! volume tests and benchmarks are reproducible across machines and CI runs.
//! No real photographs are used, so there is nothing to license or leak.
//!
//! Besides the volume library there are small fixture corpora: [`corpus`] (metadata and damage),
//! [`gaps`] (what the real sample photos lack: mirrored orientations, PNG, RAW previews, odd paths).
//!
//! Used by `cargo xtask gen-library`, the criterion benches, the volume tests and
//! the integration tests ([`corpus`] and [`fixtures`]).

pub mod corpus;
pub mod fixtures;
pub mod gaps;
mod generate;
mod rng;
mod synth;
pub mod trial;

pub use generate::{GeneratedLibrary, LibrarySpec, TestkitError, generate_library};
