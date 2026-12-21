//! Community pack loading and validation.
//!
//! Packs are data only (AGENTS.md hard rule 8): a TOML manifest plus a PNG
//! atlas. No scripting, strict size/dimension/sprite limits and unknown keys
//! are rejected. The renderer keeps its procedural atlas as the fallback when
//! a pack is missing or invalid.

#![forbid(unsafe_code)]

mod loader;
mod manifest;

pub use loader::{
    load_pack, AtlasPixels, Pack, PackError, MAX_ATLAS_BYTES, MAX_ATLAS_DIMENSION,
    MAX_MANIFEST_BYTES, MAX_SPRITES,
};
pub use manifest::{Manifest, PackMeta, SpriteDef};
