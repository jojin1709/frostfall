//! Pack loading with hard limits.

use std::collections::HashSet;
use std::path::Path;

use crate::manifest::Manifest;

/// Manifest file size limit.
pub const MAX_MANIFEST_BYTES: u64 = 256 * 1024;
/// Atlas file size limit.
pub const MAX_ATLAS_BYTES: u64 = 8 * 1024 * 1024;
/// Atlas width/height limit.
pub const MAX_ATLAS_DIMENSION: u32 = 4096;
/// Sprite count limit per pack.
pub const MAX_SPRITES: usize = 256;

pub const MANIFEST_FILE: &str = "pack.toml";
pub const ATLAS_FILE: &str = "atlas.png";

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("manifest is invalid: {0}")]
    Manifest(#[from] toml::de::Error),
    #[error("atlas is not a valid PNG: {0}")]
    Png(#[from] png::DecodingError),
    #[error("pack is invalid: {0}")]
    Invalid(String),
}

/// Decoded atlas pixels (RGBA8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtlasPixels {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// A fully validated pack.
#[derive(Clone, Debug)]
pub struct Pack {
    pub manifest: Manifest,
    pub atlas: AtlasPixels,
}

/// Load and validate a pack directory (`pack.toml` + `atlas.png`).
pub fn load_pack(dir: &Path) -> Result<Pack, PackError> {
    let manifest_path = dir.join(MANIFEST_FILE);
    let manifest_size = std::fs::metadata(&manifest_path)?.len();
    if manifest_size > MAX_MANIFEST_BYTES {
        return Err(PackError::Invalid(format!(
            "manifest is {manifest_size} bytes, limit is {MAX_MANIFEST_BYTES}"
        )));
    }
    let text = std::fs::read_to_string(&manifest_path)?;
    let manifest: Manifest = toml::from_str(&text)?;
    validate_manifest(&manifest)?;

    let atlas_path = dir.join(ATLAS_FILE);
    let atlas_size = std::fs::metadata(&atlas_path)?.len();
    if atlas_size > MAX_ATLAS_BYTES {
        return Err(PackError::Invalid(format!(
            "atlas is {atlas_size} bytes, limit is {MAX_ATLAS_BYTES}"
        )));
    }
    let mut reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&atlas_path)?))
        .read_info()?;
    let info = reader.info().clone();
    if info.width > MAX_ATLAS_DIMENSION || info.height > MAX_ATLAS_DIMENSION {
        return Err(PackError::Invalid(format!(
            "atlas is {}x{}, limit is {MAX_ATLAS_DIMENSION}x{MAX_ATLAS_DIMENSION}",
            info.width, info.height
        )));
    }
    let buffer_size = reader
        .output_buffer_size()
        .ok_or_else(|| PackError::Invalid("atlas is too large to decode".to_string()))?;
    let mut rgba = vec![0u8; buffer_size];
    let frame = reader.next_frame(&mut rgba)?;
    rgba.truncate(frame.buffer_size());

    for sprite in &manifest.sprites {
        let right = sprite.x.saturating_add(sprite.width);
        let bottom = sprite.y.saturating_add(sprite.height);
        if right > info.width || bottom > info.height {
            return Err(PackError::Invalid(format!(
                "sprite '{}' ({},{},{},{}) exceeds the {}x{} atlas",
                sprite.name,
                sprite.x,
                sprite.y,
                sprite.width,
                sprite.height,
                info.width,
                info.height
            )));
        }
    }

    Ok(Pack {
        manifest,
        atlas: AtlasPixels {
            rgba,
            width: info.width,
            height: info.height,
        },
    })
}

fn validate_manifest(manifest: &Manifest) -> Result<(), PackError> {
    if manifest.pack.name.trim().is_empty() {
        return Err(PackError::Invalid("pack name is empty".to_string()));
    }
    if manifest.pack.author.trim().is_empty() {
        return Err(PackError::Invalid("pack author is empty".to_string()));
    }
    if manifest.sprites.len() > MAX_SPRITES {
        return Err(PackError::Invalid(format!(
            "{} sprites, limit is {MAX_SPRITES}",
            manifest.sprites.len()
        )));
    }
    let mut names = HashSet::new();
    for sprite in &manifest.sprites {
        if sprite.width == 0 || sprite.height == 0 {
            return Err(PackError::Invalid(format!(
                "sprite '{}' has zero size",
                sprite.name
            )));
        }
        if !names.insert(sprite.name.as_str()) {
            return Err(PackError::Invalid(format!(
                "duplicate sprite name '{}'",
                sprite.name
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn packs_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packs")
    }

    fn temp_pack(name: &str, manifest: &str, atlas: Option<&std::path::Path>) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "frostfall-assets-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MANIFEST_FILE), manifest).unwrap();
        if let Some(atlas) = atlas {
            std::fs::copy(atlas, dir.join(ATLAS_FILE)).unwrap();
        }
        dir
    }

    fn example_atlas() -> PathBuf {
        packs_dir().join("good").join(ATLAS_FILE)
    }

    #[test]
    fn good_pack_loads() {
        let pack = load_pack(&packs_dir().join("good")).expect("example pack should load");
        assert_eq!(pack.manifest.pack.name, "Example Pack");
        assert_eq!(pack.manifest.sprites.len(), 2);
        assert_eq!(pack.atlas.width, 16);
        assert_eq!(pack.atlas.height, 16);
        assert_eq!(pack.atlas.rgba.len(), 16 * 16 * 4);
    }

    #[test]
    fn unknown_key_is_rejected() {
        let err = load_pack(&packs_dir().join("unknown-key")).unwrap_err();
        assert!(matches!(err, PackError::Manifest(_)), "got {err:?}");
        assert!(err.to_string().contains("unknown field"));
    }

    #[test]
    fn sprite_outside_atlas_is_rejected() {
        let err = load_pack(&packs_dir().join("bad-sprite")).unwrap_err();
        assert!(matches!(err, PackError::Invalid(_)), "got {err:?}");
        assert!(err.to_string().contains("exceeds"));
    }

    #[test]
    fn oversized_manifest_is_rejected() {
        let dir = temp_pack(
            "big-manifest",
            &"# padding\n".repeat((MAX_MANIFEST_BYTES as usize / 9) + 10),
            None,
        );
        let err = load_pack(&dir).unwrap_err();
        assert!(err.to_string().contains("limit"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_sprite_names_are_rejected() {
        let manifest = r#"
[pack]
name = "Dup"
author = "nobody"
[[sprite]]
name = "a"
x = 0
y = 0
width = 1
height = 1
[[sprite]]
name = "a"
x = 0
y = 0
width = 1
height = 1
"#;
        let dir = temp_pack("dup", manifest, Some(&example_atlas()));
        let err = load_pack(&dir).unwrap_err();
        assert!(err.to_string().contains("duplicate"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zero_sized_sprite_is_rejected() {
        let manifest = r#"
[pack]
name = "Zero"
author = "nobody"
[[sprite]]
name = "a"
x = 0
y = 0
width = 0
height = 1
"#;
        let dir = temp_pack("zero", manifest, Some(&example_atlas()));
        let err = load_pack(&dir).unwrap_err();
        assert!(err.to_string().contains("zero size"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_pack_fields_are_rejected() {
        let manifest = r#"
[pack]
name = " "
author = "nobody"
"#;
        let dir = temp_pack("empty-name", manifest, Some(&example_atlas()));
        let err = load_pack(&dir).unwrap_err();
        assert!(err.to_string().contains("name is empty"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_atlas_is_an_io_error() {
        let manifest = r#"
[pack]
name = "NoAtlas"
author = "nobody"
"#;
        let dir = temp_pack("no-atlas", manifest, None);
        let err = load_pack(&dir).unwrap_err();
        assert!(matches!(err, PackError::Io(_)), "got {err:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
