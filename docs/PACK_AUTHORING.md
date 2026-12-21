# Pack Authoring Guide

Frostfall community packs are **data-only**: a folder containing `pack.toml`
and `atlas.png`. No scripting or executable code is allowed.

## Limits (Enforced by `crates/assets`)
- `pack.toml`: max **256 KB**
- `atlas.png`: max **8 MB**, max **4096 × 4096** px
- Max **256** sprites per pack
- Unknown TOML keys are **rejected** (`deny_unknown_fields`)
- All sprite rectangles must lie strictly inside `atlas.png`
- Duplicate sprite names, zero-sized sprites, and empty metadata are rejected

## Sample `pack.toml`
```toml
[pack]
name = "Cozy Winter"
author = "Your Name"
version = "1.0.0"

[[sprite]]
name = "snowflake_1"
x = 0
y = 0
width = 64
height = 64

[[sprite]]
name = "snowflake_2"
x = 64
y = 0
width = 64
height = 64
```

## Using a Pack
Set `pack_dir = "/path/to/your-pack"` in `settings.toml` (located in
`%APPDATA%\Frostfall\` on Windows or `~/Library/Application Support/Frostfall/`
on macOS). Frostfall validates the pack at startup and falls back to its
built-in procedural atlas if anything is missing or invalid.
