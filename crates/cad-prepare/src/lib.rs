//! Print planning, with optional manufacturing tessellation and plate export.
#[cfg(feature = "kernel")]
pub mod kernel;
mod packing;
mod prepare;
pub use prepare::*;
