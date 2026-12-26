use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::AnimationKind;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimationClip {
    pub row: u32,
    pub frames: u32,
    pub fps: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinManifest {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub species: String,
    #[serde(default = "default_author")]
    pub author: String,
    pub sprite_sheet: String,
    pub frame_width: u32,
    pub frame_height: u32,
    pub animations: BTreeMap<String, AnimationClip>,
}

fn default_author() -> String {
    "Community".to_string()
}

impl SkinManifest {
    pub fn default_animations() -> BTreeMap<String, AnimationClip> {
        let mut map = BTreeMap::new();
        for kind in AnimationKind::ALL {
            map.insert(
                kind.key().to_string(),
                AnimationClip {
                    row: kind.row_index(),
                    frames: kind.default_frame_count(),
                    fps: kind.default_fps(),
                },
            );
        }
        map
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    InvalidJson(String),
    UnsupportedSchemaVersion(u32),
    EmptyField(&'static str),
    InvalidFrameSize {
        width: u32,
        height: u32,
    },
    InvalidSpritePath(String),
    MissingRequiredAnimation(&'static str),
    InvalidAnimationClip {
        name: String,
        reason: String,
    },
    SheetTooSmall {
        required_w: u32,
        required_h: u32,
        actual_w: u32,
        actual_h: u32,
    },
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValidationError::InvalidJson(msg) => write!(f, "Invalid JSON manifest: {msg}"),
            ValidationError::UnsupportedSchemaVersion(v) => {
                write!(
                    f,
                    "Unsupported schema_version {v} (expected {SCHEMA_VERSION})"
                )
            }
            ValidationError::EmptyField(field) => {
                write!(f, "Manifest field '{field}' cannot be empty")
            }
            ValidationError::InvalidFrameSize { width, height } => {
                write!(f, "Invalid frame size {width}x{height} (must be 8..=256)")
            }
            ValidationError::InvalidSpritePath(path) => {
                write!(f, "Unsafe or empty sprite_sheet path '{path}'")
            }
            ValidationError::MissingRequiredAnimation(name) => {
                write!(f, "Missing required animation '{name}'")
            }
            ValidationError::InvalidAnimationClip { name, reason } => {
                write!(f, "Invalid animation '{name}': {reason}")
            }
            ValidationError::SheetTooSmall {
                required_w,
                required_h,
                actual_w,
                actual_h,
            } => write!(
                f,
                "Sprite sheet ({actual_w}x{actual_h}) is smaller than required ({required_w}x{required_h})"
            ),
        }
    }
}

pub fn parse_manifest(raw: &str) -> Result<SkinManifest, ValidationError> {
    let manifest: SkinManifest =
        serde_json::from_str(raw).map_err(|e| ValidationError::InvalidJson(e.to_string()))?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

pub fn validate_manifest(m: &SkinManifest) -> Result<(), ValidationError> {
    if m.schema_version != SCHEMA_VERSION {
        return Err(ValidationError::UnsupportedSchemaVersion(m.schema_version));
    }
    if m.id.trim().is_empty() {
        return Err(ValidationError::EmptyField("id"));
    }
    if m.name.trim().is_empty() {
        return Err(ValidationError::EmptyField("name"));
    }
    if m.species.trim().is_empty() {
        return Err(ValidationError::EmptyField("species"));
    }
    if !(8..=256).contains(&m.frame_width) || !(8..=256).contains(&m.frame_height) {
        return Err(ValidationError::InvalidFrameSize {
            width: m.frame_width,
            height: m.frame_height,
        });
    }
    if m.sprite_sheet.trim().is_empty()
        || m.sprite_sheet.contains("..")
        || m.sprite_sheet.starts_with('/')
        || m.sprite_sheet.starts_with('\\')
    {
        return Err(ValidationError::InvalidSpritePath(m.sprite_sheet.clone()));
    }
    if !m.animations.contains_key("idle") {
        return Err(ValidationError::MissingRequiredAnimation("idle"));
    }
    for (name, clip) in &m.animations {
        if clip.frames == 0 || clip.frames > 64 {
            return Err(ValidationError::InvalidAnimationClip {
                name: name.clone(),
                reason: format!("frames must be 1..=64 (got {})", clip.frames),
            });
        }
        if !clip.fps.is_finite() || clip.fps <= 0.0 || clip.fps > 60.0 {
            return Err(ValidationError::InvalidAnimationClip {
                name: name.clone(),
                reason: format!("fps must be in (0, 60] (got {})", clip.fps),
            });
        }
        if clip.row > 64 {
            return Err(ValidationError::InvalidAnimationClip {
                name: name.clone(),
                reason: format!("row index {} exceeds limit 64", clip.row),
            });
        }
    }
    Ok(())
}

pub fn validate_manifest_against_sheet(
    m: &SkinManifest,
    sheet_w: u32,
    sheet_h: u32,
) -> Result<(), ValidationError> {
    validate_manifest(m)?;
    for clip in m.animations.values() {
        let required_w = clip.frames.saturating_mul(m.frame_width);
        let required_h = clip.row.saturating_add(1).saturating_mul(m.frame_height);
        if sheet_w < required_w || sheet_h < required_h {
            return Err(ValidationError::SheetTooSmall {
                required_w,
                required_h,
                actual_w: sheet_w,
                actual_h: sheet_h,
            });
        }
    }
    Ok(())
}
