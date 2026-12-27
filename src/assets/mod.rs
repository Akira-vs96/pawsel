use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use image::RgbaImage;
use serde::{Deserialize, Serialize};

pub mod manifest;
pub mod palette;
pub mod pixel_art;
pub mod watcher;

pub use manifest::{AnimationClip, SCHEMA_VERSION, SkinManifest, ValidationError};
pub use palette::PaletteSkin;

pub const FRAME_SIZE: u32 = 32;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SpeciesId {
    Bunny,
    Cat,
    Dog,
    RedFox,
    Frog,
    Duck,
    Parrot,
    Bee,
    Custom(String),
}

impl SpeciesId {
    pub const BUILTIN: [SpeciesId; 8] = [
        SpeciesId::Bunny,
        SpeciesId::Cat,
        SpeciesId::Dog,
        SpeciesId::RedFox,
        SpeciesId::Frog,
        SpeciesId::Duck,
        SpeciesId::Parrot,
        SpeciesId::Bee,
    ];

    pub fn display_name(&self) -> String {
        match self {
            SpeciesId::Bunny => "Bunny".to_string(),
            SpeciesId::Cat => "Cat / Kitten".to_string(),
            SpeciesId::Dog => "Dog / Puppy".to_string(),
            SpeciesId::RedFox => "Red Fox".to_string(),
            SpeciesId::Frog => "Tree Frog".to_string(),
            SpeciesId::Duck => "Duckling".to_string(),
            SpeciesId::Parrot => "Parrot".to_string(),
            SpeciesId::Bee => "Bee".to_string(),
            SpeciesId::Custom(name) => name.clone(),
        }
    }

    pub fn slug(&self) -> String {
        match self {
            SpeciesId::Bunny => "bunny".to_string(),
            SpeciesId::Cat => "cat".to_string(),
            SpeciesId::Dog => "dog".to_string(),
            SpeciesId::RedFox => "red_fox".to_string(),
            SpeciesId::Frog => "frog".to_string(),
            SpeciesId::Duck => "duck".to_string(),
            SpeciesId::Parrot => "parrot".to_string(),
            SpeciesId::Bee => "bee".to_string(),
            SpeciesId::Custom(name) => sanitize_id(name),
        }
    }

    pub fn from_slug(slug: &str) -> Self {
        match slug.trim().to_ascii_lowercase().as_str() {
            "bunny" | "rabbit" => SpeciesId::Bunny,
            "cat" | "kitten" => SpeciesId::Cat,
            "dog" | "puppy" => SpeciesId::Dog,
            "red_fox" | "redfox" | "fox" => SpeciesId::RedFox,
            "frog" | "tree_frog" => SpeciesId::Frog,
            "duck" | "duckling" => SpeciesId::Duck,
            "parrot" | "macaw" | "bird" => SpeciesId::Parrot,
            "bee" | "bumblebee" => SpeciesId::Bee,
            other => SpeciesId::Custom(other.to_string()),
        }
    }

    pub fn default_skin_id(&self) -> &'static str {
        match self {
            SpeciesId::Bunny => "classic_white",
            SpeciesId::Cat => "ginger_tabby",
            SpeciesId::Dog => "golden_shiba",
            SpeciesId::RedFox => "autumn_fox",
            SpeciesId::Frog => "meadow_green",
            SpeciesId::Duck => "sunny_yellow",
            SpeciesId::Parrot => "emerald_parrot",
            SpeciesId::Bee => "honey_bee",
            SpeciesId::Custom(_) => "classic_white",
        }
    }

    pub fn food_label(&self) -> &'static str {
        match self {
            SpeciesId::Bunny => "Carrot",
            SpeciesId::Cat => "Fish",
            SpeciesId::Dog => "Bone",
            SpeciesId::RedFox => "Berry",
            SpeciesId::Frog => "Bug",
            SpeciesId::Duck => "Bread",
            SpeciesId::Parrot => "Seeds",
            SpeciesId::Bee => "Nectar",
            SpeciesId::Custom(_) => "Treat",
        }
    }

    pub fn eat_text(&self) -> &'static str {
        match self {
            SpeciesId::Bunny => "crunch!",
            SpeciesId::Cat => "nom nom!",
            SpeciesId::Dog => "chomp!",
            SpeciesId::RedFox => "munch!",
            SpeciesId::Frog => "slurp!",
            SpeciesId::Duck => "quack!",
            SpeciesId::Parrot => "squawk!",
            SpeciesId::Bee => "bzz yum!",
            SpeciesId::Custom(_) => "yum!",
        }
    }

    pub fn is_flying_only(&self) -> bool {
        matches!(self, SpeciesId::Bee)
    }

    pub fn can_fly(&self) -> bool {
        matches!(self, SpeciesId::Parrot | SpeciesId::Bee)
    }

    pub fn can_climb_walls(&self) -> bool {
        matches!(self, SpeciesId::Cat | SpeciesId::Frog)
    }

    pub fn can_flap_to_cursor(&self) -> bool {
        matches!(self, SpeciesId::Duck | SpeciesId::Parrot | SpeciesId::Bee)
    }
}

impl fmt::Display for SpeciesId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_name())
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
pub enum AccessoryId {
    #[default]
    None,
    WizardHat,
    StrawHat,
    Bowtie,
    Glasses,
    Crown,
    Backpack,
}

impl AccessoryId {
    pub const ALL: [AccessoryId; 7] = [
        AccessoryId::None,
        AccessoryId::WizardHat,
        AccessoryId::StrawHat,
        AccessoryId::Bowtie,
        AccessoryId::Glasses,
        AccessoryId::Crown,
        AccessoryId::Backpack,
    ];

    pub fn display_name(&self) -> &'static str {
        match self {
            AccessoryId::None => "None",
            AccessoryId::WizardHat => "Wizard Hat",
            AccessoryId::StrawHat => "Straw Hat",
            AccessoryId::Bowtie => "Bowtie",
            AccessoryId::Glasses => "Sunglasses",
            AccessoryId::Crown => "Crown",
            AccessoryId::Backpack => "Backpack",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AccessoryAnchor {
    /// Horizontal center offset relative to sprite rect width [0..1] when facing LEFT.
    pub rel_x: f32,
    /// Vertical center offset relative to sprite rect height [0..1].
    pub rel_y: f32,
    /// Accessory square size relative to sprite size.
    pub rel_size: f32,
}

pub fn accessory_anchor(species: &SpeciesId, accessory: AccessoryId) -> AccessoryAnchor {
    match (species, accessory) {
        (_, AccessoryId::None) => AccessoryAnchor {
            rel_x: 0.5,
            rel_y: 0.5,
            rel_size: 0.0,
        },
        // Bunny (tall ears, head on left, body on right when facing left)
        (SpeciesId::Bunny | SpeciesId::Custom(_), AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.36,
            rel_y: 0.28,
            rel_size: 0.40,
        },
        (SpeciesId::Bunny | SpeciesId::Custom(_), AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.36,
            rel_y: 0.31,
            rel_size: 0.39,
        },
        (SpeciesId::Bunny | SpeciesId::Custom(_), AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.36,
            rel_y: 0.29,
            rel_size: 0.28,
        },
        (SpeciesId::Bunny | SpeciesId::Custom(_), AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.30,
            rel_y: 0.52,
            rel_size: 0.29,
        },
        (SpeciesId::Bunny | SpeciesId::Custom(_), AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.32,
            rel_y: 0.72,
            rel_size: 0.20,
        },
        (SpeciesId::Bunny | SpeciesId::Custom(_), AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.62,
            rel_y: 0.64,
            rel_size: 0.28,
        },
        // Cat
        (SpeciesId::Cat, AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.22,
            rel_size: 0.40,
        },
        (SpeciesId::Cat, AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.25,
            rel_size: 0.39,
        },
        (SpeciesId::Cat, AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.24,
            rel_size: 0.28,
        },
        (SpeciesId::Cat, AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.38,
            rel_y: 0.41,
            rel_size: 0.29,
        },
        (SpeciesId::Cat, AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.38,
            rel_y: 0.63,
            rel_size: 0.20,
        },
        (SpeciesId::Cat, AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.62,
            rel_y: 0.62,
            rel_size: 0.28,
        },
        // Dog
        (SpeciesId::Dog, AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.20,
            rel_size: 0.40,
        },
        (SpeciesId::Dog, AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.23,
            rel_size: 0.39,
        },
        (SpeciesId::Dog, AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.22,
            rel_size: 0.28,
        },
        (SpeciesId::Dog, AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.36,
            rel_y: 0.40,
            rel_size: 0.29,
        },
        (SpeciesId::Dog, AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.38,
            rel_y: 0.64,
            rel_size: 0.20,
        },
        (SpeciesId::Dog, AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.62,
            rel_y: 0.62,
            rel_size: 0.28,
        },
        // Red Fox
        (SpeciesId::RedFox, AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.28,
            rel_y: 0.21,
            rel_size: 0.39,
        },
        (SpeciesId::RedFox, AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.28,
            rel_y: 0.24,
            rel_size: 0.38,
        },
        (SpeciesId::RedFox, AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.28,
            rel_y: 0.22,
            rel_size: 0.27,
        },
        (SpeciesId::RedFox, AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.28,
            rel_y: 0.40,
            rel_size: 0.28,
        },
        (SpeciesId::RedFox, AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.30,
            rel_y: 0.60,
            rel_size: 0.19,
        },
        (SpeciesId::RedFox, AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.54,
            rel_y: 0.59,
            rel_size: 0.27,
        },
        // Frog
        (SpeciesId::Frog, AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.44,
            rel_y: 0.23,
            rel_size: 0.38,
        },
        (SpeciesId::Frog, AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.44,
            rel_y: 0.26,
            rel_size: 0.37,
        },
        (SpeciesId::Frog, AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.44,
            rel_y: 0.24,
            rel_size: 0.26,
        },
        (SpeciesId::Frog, AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.38,
            rel_y: 0.32,
            rel_size: 0.29,
        },
        (SpeciesId::Frog, AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.40,
            rel_y: 0.62,
            rel_size: 0.20,
        },
        (SpeciesId::Frog, AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.64,
            rel_y: 0.60,
            rel_size: 0.27,
        },
        // Duck
        (SpeciesId::Duck, AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.17,
            rel_size: 0.38,
        },
        (SpeciesId::Duck, AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.20,
            rel_size: 0.37,
        },
        (SpeciesId::Duck, AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.18,
            rel_size: 0.26,
        },
        (SpeciesId::Duck, AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.36,
            rel_y: 0.30,
            rel_size: 0.26,
        },
        (SpeciesId::Duck, AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.38,
            rel_y: 0.56,
            rel_size: 0.19,
        },
        (SpeciesId::Duck, AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.62,
            rel_y: 0.60,
            rel_size: 0.27,
        },
        // Parrot
        (SpeciesId::Parrot, AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.35,
            rel_y: 0.25,
            rel_size: 0.36,
        },
        (SpeciesId::Parrot, AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.35,
            rel_y: 0.28,
            rel_size: 0.36,
        },
        (SpeciesId::Parrot, AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.35,
            rel_y: 0.27,
            rel_size: 0.25,
        },
        (SpeciesId::Parrot, AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.31,
            rel_y: 0.43,
            rel_size: 0.25,
        },
        (SpeciesId::Parrot, AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.34,
            rel_y: 0.64,
            rel_size: 0.18,
        },
        (SpeciesId::Parrot, AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.58,
            rel_y: 0.62,
            rel_size: 0.25,
        },
        // Bee
        (SpeciesId::Bee, AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.34,
            rel_y: 0.20,
            rel_size: 0.35,
        },
        (SpeciesId::Bee, AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.34,
            rel_y: 0.23,
            rel_size: 0.35,
        },
        (SpeciesId::Bee, AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.34,
            rel_y: 0.22,
            rel_size: 0.25,
        },
        (SpeciesId::Bee, AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.28,
            rel_y: 0.44,
            rel_size: 0.26,
        },
        (SpeciesId::Bee, AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.34,
            rel_y: 0.64,
            rel_size: 0.17,
        },
        (SpeciesId::Bee, AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.60,
            rel_y: 0.52,
            rel_size: 0.24,
        },
    }
}

fn multiframe_animations(walk_fps: f32) -> BTreeMap<String, AnimationClip> {
    let mut animations = BTreeMap::new();
    animations.insert(
        "idle".to_string(),
        AnimationClip {
            row: 0,
            frames: 4,
            fps: 4.0,
        },
    );
    animations.insert(
        "walk".to_string(),
        AnimationClip {
            row: 1,
            frames: 4,
            fps: walk_fps,
        },
    );
    animations.insert(
        "jump".to_string(),
        AnimationClip {
            row: 2,
            frames: 4,
            fps: 6.0,
        },
    );
    animations.insert(
        "eat".to_string(),
        AnimationClip {
            row: 3,
            frames: 4,
            fps: 6.0,
        },
    );
    animations.insert(
        "sleep".to_string(),
        AnimationClip {
            row: 4,
            frames: 4,
            fps: 3.0,
        },
    );
    animations.insert(
        "pet".to_string(),
        AnimationClip {
            row: 5,
            frames: 4,
            fps: 6.0,
        },
    );
    animations.insert(
        "play".to_string(),
        AnimationClip {
            row: 1,
            frames: 4,
            fps: walk_fps + 1.5,
        },
    );
    animations.insert(
        "drag".to_string(),
        AnimationClip {
            row: 2,
            frames: 2,
            fps: 5.0,
        },
    );
    animations
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchorPoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeciesAnchors {
    pub head: AnchorPoint,
    pub eyes: AnchorPoint,
    pub neck: AnchorPoint,
    pub back: AnchorPoint,
    pub scale: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnimAnchorDelta {
    pub dx: f32,
    pub dy: f32,
    pub back_dx: f32,
    pub back_dy: f32,
}

/// Mirror a 64x64 horizontal coordinate around sprite center (`64.0 - x`).
pub fn mirror_anchor_x_64(x: f32, facing_right: bool) -> f32 {
    if facing_right { 64.0 - x } else { x }
}

/// Hide accessories that would float or clip during Sleep (or retro Sleep).
pub fn should_hide_accessory(accessory: AccessoryId, anim: AnimationKind, is_retro: bool) -> bool {
    if accessory == AccessoryId::None {
        return true;
    }
    if is_retro && anim == AnimationKind::Sleep {
        return true;
    }
    anim == AnimationKind::Sleep
        && matches!(
            accessory,
            AccessoryId::Glasses | AccessoryId::Backpack | AccessoryId::Bowtie
        )
}

/// Base 64x64 pixel landmark anchors (Idle pose, pet facing LEFT).
pub fn species_base_anchors(species: &SpeciesId) -> SpeciesAnchors {
    let pt = |x: f32, y: f32| AnchorPoint { x, y };
    match species {
        SpeciesId::Bunny | SpeciesId::Custom(_) => SpeciesAnchors {
            head: pt(24.0, 29.0),
            eyes: pt(21.0, 37.5),
            neck: pt(22.0, 50.0),
            back: pt(39.5, 46.0),
            scale: 0.94,
        },
        SpeciesId::Cat => SpeciesAnchors {
            head: pt(26.0, 26.0),
            eyes: pt(25.5, 37.5),
            neck: pt(26.0, 47.0),
            back: pt(38.5, 46.5),
            scale: 0.94,
        },
        SpeciesId::Dog => SpeciesAnchors {
            head: pt(25.0, 20.5),
            eyes: pt(23.0, 31.0),
            neck: pt(25.0, 45.0),
            back: pt(38.5, 46.5),
            scale: 0.98,
        },
        SpeciesId::RedFox => SpeciesAnchors {
            head: pt(17.5, 29.0),
            eyes: pt(16.5, 39.5),
            neck: pt(19.0, 48.0),
            back: pt(32.5, 46.5),
            scale: 0.84,
        },
        SpeciesId::Frog => SpeciesAnchors {
            head: pt(26.0, 24.5),
            eyes: pt(25.5, 30.0),
            neck: pt(25.0, 44.5),
            back: pt(40.5, 42.0),
            scale: 0.94,
        },
        SpeciesId::Duck => SpeciesAnchors {
            head: pt(23.5, 11.5),
            eyes: pt(21.5, 18.5),
            neck: pt(24.5, 35.5),
            back: pt(37.5, 42.5),
            scale: 0.86,
        },
        SpeciesId::Parrot => SpeciesAnchors {
            head: pt(23.0, 21.5),
            eyes: pt(22.0, 28.0),
            neck: pt(22.5, 42.5),
            back: pt(36.0, 42.5),
            scale: 0.84,
        },
        SpeciesId::Bee => SpeciesAnchors {
            head: pt(21.0, 20.5),
            eyes: pt(17.0, 31.5),
            neck: pt(19.0, 43.0),
            back: pt(36.5, 34.0),
            scale: 0.86,
        },
    }
}

/// Per-animation landmark deltas in 64x64 pixel space (facing LEFT).
pub fn animation_anchor_delta(species: &SpeciesId, anim: AnimationKind) -> AnimAnchorDelta {
    let d = |dx: f32, dy: f32, back_dx: f32, back_dy: f32| AnimAnchorDelta {
        dx,
        dy,
        back_dx,
        back_dy,
    };
    let a = match anim {
        AnimationKind::Play => AnimationKind::Walk,
        AnimationKind::Drag => AnimationKind::Jump,
        other => other,
    };
    match (species, a) {
        (_, AnimationKind::Idle) => d(0.0, 0.0, 0.0, 0.0),

        // Bunny
        (SpeciesId::Bunny | SpeciesId::Custom(_), AnimationKind::Walk) => d(-4.0, 1.5, -2.0, -3.0),
        (SpeciesId::Bunny | SpeciesId::Custom(_), AnimationKind::Jump) => d(-4.5, 4.0, -2.0, -1.0),
        (SpeciesId::Bunny | SpeciesId::Custom(_), AnimationKind::Eat) => d(2.5, -4.5, 2.0, -1.0),
        (SpeciesId::Bunny | SpeciesId::Custom(_), AnimationKind::Pet) => d(-1.0, -1.5, -1.0, 0.0),
        (SpeciesId::Bunny | SpeciesId::Custom(_), AnimationKind::Sleep) => d(-3.0, 15.0, 0.0, 2.0),

        // Cat
        (SpeciesId::Cat, AnimationKind::Walk) => d(-5.0, 0.5, -2.5, -2.5),
        (SpeciesId::Cat, AnimationKind::Jump) => d(-8.0, 6.5, -2.0, -1.0),
        (SpeciesId::Cat, AnimationKind::Eat) => d(0.5, -0.5, 1.0, 0.5),
        (SpeciesId::Cat, AnimationKind::Pet) => d(-4.5, 5.5, -1.5, 1.5),
        (SpeciesId::Cat, AnimationKind::Sleep) => d(-5.0, 14.0, 0.0, 3.0),

        // Dog
        (SpeciesId::Dog, AnimationKind::Walk) => d(-4.5, 2.0, -2.5, -4.5),
        (SpeciesId::Dog, AnimationKind::Jump) => d(-5.5, 6.0, -1.5, -3.5),
        (SpeciesId::Dog, AnimationKind::Eat) => d(3.0, -0.5, 1.5, 0.5),
        (SpeciesId::Dog, AnimationKind::Pet) => d(-2.0, 0.0, -1.5, 0.5),
        (SpeciesId::Dog, AnimationKind::Sleep) => d(-4.0, 19.0, 0.0, 3.0),

        // RedFox
        (SpeciesId::RedFox, AnimationKind::Walk) => d(-2.5, 0.5, -1.5, -1.5),
        (SpeciesId::RedFox, AnimationKind::Jump) => d(-2.0, 7.5, -0.5, 1.5),
        (SpeciesId::RedFox, AnimationKind::Eat) => d(5.5, 0.5, 2.5, 1.5),
        (SpeciesId::RedFox, AnimationKind::Pet) => d(1.0, -1.0, 0.5, 0.0),
        (SpeciesId::RedFox, AnimationKind::Sleep) => d(2.0, 15.0, 2.0, 3.0),

        // Frog
        (SpeciesId::Frog, AnimationKind::Walk) => d(-2.5, 4.0, -1.0, 1.0),
        (SpeciesId::Frog, AnimationKind::Jump) => d(-2.5, 7.0, -1.0, 2.0),
        (SpeciesId::Frog, AnimationKind::Eat) => d(3.5, 0.0, 2.5, 0.0),
        (SpeciesId::Frog, AnimationKind::Pet) => d(-2.5, 5.0, -1.0, 1.0),
        (SpeciesId::Frog, AnimationKind::Sleep) => d(-3.0, 14.0, 0.0, 3.0),

        // Duck
        (SpeciesId::Duck, AnimationKind::Walk) => d(0.5, 1.0, 1.0, 0.0),
        (SpeciesId::Duck, AnimationKind::Jump) => d(-4.5, 9.0, -1.0, 1.0),
        (SpeciesId::Duck, AnimationKind::Eat) => d(-3.5, 16.5, 2.0, -3.5),
        (SpeciesId::Duck, AnimationKind::Pet) => d(0.0, 0.0, 0.0, 0.0),
        (SpeciesId::Duck, AnimationKind::Sleep) => d(-2.5, 18.0, 1.0, 2.0),

        // Parrot
        (SpeciesId::Parrot, AnimationKind::Walk) => d(-2.5, 0.0, -2.0, 0.0),
        (SpeciesId::Parrot, AnimationKind::Jump) => d(-3.5, 1.5, -1.5, -2.5),
        (SpeciesId::Parrot, AnimationKind::Eat) => d(1.5, 2.0, 2.0, 1.0),
        (SpeciesId::Parrot, AnimationKind::Pet) => d(-0.5, -0.5, 0.0, 0.0),
        (SpeciesId::Parrot, AnimationKind::Sleep) => d(-2.0, 12.0, 0.5, 3.0),

        // Bee
        (SpeciesId::Bee, AnimationKind::Walk) => d(0.0, 0.0, 0.0, 0.0),
        (SpeciesId::Bee, AnimationKind::Jump) => d(-2.5, 3.0, -1.5, 1.5),
        (SpeciesId::Bee, AnimationKind::Eat) => d(7.5, -1.5, 7.0, -1.5),
        (SpeciesId::Bee, AnimationKind::Pet) => d(1.0, 0.5, 0.5, 0.5),
        (SpeciesId::Bee, AnimationKind::Sleep) => d(1.0, 17.0, 0.0, 12.0),

        _ => d(0.0, 0.0, 0.0, 0.0),
    }
}

pub fn accessory_anchor_for_skin_id(
    species: &SpeciesId,
    skin_id: &str,
    accessory: AccessoryId,
    anim: AnimationKind,
    is_multiframe: bool,
) -> AccessoryAnchor {
    let mut base = accessory_anchor_for_skin(species, accessory, anim, is_multiframe);
    if is_multiframe && skin_id == "cat_tortoiseshell" {
        // Tortoiseshell Cat sheet is scaled slightly differently than Ginger Cat inside 64x64
        let (dx_px, dy_px) = match anim {
            AnimationKind::Idle => (-2.5, -2.5),
            AnimationKind::Walk | AnimationKind::Play => (1.0, 1.0),
            AnimationKind::Eat => (-1.0, -3.0),
            AnimationKind::Pet => (1.5, -3.5),
            _ => (0.0, 0.0),
        };
        base.rel_x = (base.rel_x + dx_px / 64.0).clamp(0.08, 0.92);
        base.rel_y = (base.rel_y + dy_px / 64.0).clamp(0.05, 0.95);
    }
    base
}

pub fn accessory_anchor_for_skin(
    species: &SpeciesId,
    accessory: AccessoryId,
    anim: AnimationKind,
    is_multiframe: bool,
) -> AccessoryAnchor {
    if !is_multiframe || accessory == AccessoryId::None {
        return accessory_anchor(species, accessory);
    }
    let b = species_base_anchors(species);
    let d = animation_anchor_delta(species, anim);

    let (px_x, px_y, size_px) = match accessory {
        AccessoryId::None => return accessory_anchor(species, accessory),
        AccessoryId::WizardHat => {
            let s = 24.0 * b.scale;
            (b.head.x + d.dx, b.head.y + d.dy - s * 0.16, s)
        }
        AccessoryId::StrawHat => {
            let s = 24.0 * b.scale;
            (b.head.x + d.dx, b.head.y + d.dy - s * 0.06, s)
        }
        AccessoryId::Crown => {
            let s = 17.5 * b.scale;
            (b.head.x + d.dx, b.head.y + d.dy - s * 0.16, s)
        }
        AccessoryId::Glasses => {
            let base_w = if matches!(species, SpeciesId::Duck | SpeciesId::Parrot) {
                16.5
            } else {
                19.5
            };
            let s = base_w * b.scale;
            // Shift slightly right so the lens pair (centered at ~18.5/48 in sunglasses.png)
            // aligns dead-on the eyes while the temple arm extends back toward the ear.
            (b.eyes.x + d.dx + s * 0.115, b.eyes.y + d.dy, s)
        }
        AccessoryId::Bowtie => {
            let s = 12.0 * b.scale;
            (b.neck.x + d.dx, b.neck.y + d.dy, s)
        }
        AccessoryId::Backpack => {
            let s = 16.0 * b.scale;
            (b.back.x + d.back_dx, b.back.y + d.back_dy, s)
        }
    };

    AccessoryAnchor {
        rel_x: (px_x / 64.0).clamp(0.08, 0.92),
        rel_y: (px_y / 64.0).clamp(0.05, 0.95),
        rel_size: (size_px / 64.0).clamp(0.15, 0.80),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimationKind {
    Idle,
    Walk,
    Eat,
    Sleep,
    Pet,
    Play,
    Drag,
    Jump,
}

impl AnimationKind {
    pub const ALL: [AnimationKind; 7] = [
        AnimationKind::Idle,
        AnimationKind::Walk,
        AnimationKind::Eat,
        AnimationKind::Sleep,
        AnimationKind::Pet,
        AnimationKind::Play,
        AnimationKind::Drag,
    ];

    pub fn display_name(&self) -> &'static str {
        match self {
            AnimationKind::Idle => "Idle",
            AnimationKind::Walk => "Walk",
            AnimationKind::Eat => "Eat",
            AnimationKind::Sleep => "Sleep",
            AnimationKind::Pet => "Pet",
            AnimationKind::Play => "Play",
            AnimationKind::Drag => "Drag",
            AnimationKind::Jump => "Jump",
        }
    }

    pub fn key(&self) -> &'static str {
        match self {
            AnimationKind::Idle => "idle",
            AnimationKind::Walk => "walk",
            AnimationKind::Eat => "eat",
            AnimationKind::Sleep => "sleep",
            AnimationKind::Pet => "pet",
            AnimationKind::Play => "play",
            AnimationKind::Drag => "drag",
            AnimationKind::Jump => "jump",
        }
    }

    pub fn row_index(&self) -> u32 {
        match self {
            AnimationKind::Idle => 0,
            AnimationKind::Walk => 1,
            AnimationKind::Eat => 2,
            AnimationKind::Sleep => 3,
            AnimationKind::Pet => 4,
            AnimationKind::Play => 5,
            AnimationKind::Drag => 6,
            AnimationKind::Jump => 7,
        }
    }

    pub fn default_frame_count(&self) -> u32 {
        match self {
            AnimationKind::Idle => 2,
            AnimationKind::Walk => 4,
            AnimationKind::Eat => 3,
            AnimationKind::Sleep => 2,
            AnimationKind::Pet => 3,
            AnimationKind::Play => 2,
            AnimationKind::Drag => 2,
            AnimationKind::Jump => 2,
        }
    }

    pub fn default_fps(&self) -> f32 {
        match self {
            AnimationKind::Idle => 2.5,
            AnimationKind::Walk => 7.0,
            AnimationKind::Eat => 5.5,
            AnimationKind::Sleep => 1.5,
            AnimationKind::Pet => 5.0,
            AnimationKind::Play => 6.0,
            AnimationKind::Drag => 5.0,
            AnimationKind::Jump => 6.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LoadedSkin {
    pub manifest: SkinManifest,
    sheet_w: u32,
    sheet_h: u32,
    sheet_cell: OnceLock<RgbaImage>,
    lazy_source: Option<(Arc<RgbaImage>, PaletteSkin)>,
    pub species: SpeciesId,
    pub is_custom: bool,
    pub is_retro: bool,
    pub procedural_anim: bool,
    pub has_baked_fx: bool,
    pub source_dir: Option<PathBuf>,
    pub revision: u64,
}

impl LoadedSkin {
    #[allow(clippy::too_many_arguments)]
    pub fn from_eager(
        manifest: SkinManifest,
        sheet: RgbaImage,
        species: SpeciesId,
        is_custom: bool,
        is_retro: bool,
        procedural_anim: bool,
        has_baked_fx: bool,
        source_dir: Option<PathBuf>,
        revision: u64,
    ) -> Self {
        let sheet_w = sheet.width();
        let sheet_h = sheet.height();
        let cell = OnceLock::new();
        let _ = cell.set(sheet);
        Self {
            manifest,
            sheet_w,
            sheet_h,
            sheet_cell: cell,
            lazy_source: None,
            species,
            is_custom,
            is_retro,
            procedural_anim,
            has_baked_fx,
            source_dir,
            revision,
        }
    }

    pub fn from_lazy_palette(
        manifest: SkinManifest,
        base_sheet: Arc<RgbaImage>,
        recipe: PaletteSkin,
        species: SpeciesId,
        revision: u64,
    ) -> Self {
        Self {
            manifest,
            sheet_w: base_sheet.width(),
            sheet_h: base_sheet.height(),
            sheet_cell: OnceLock::new(),
            lazy_source: Some((base_sheet, recipe)),
            species,
            is_custom: false,
            is_retro: false,
            procedural_anim: false,
            has_baked_fx: true,
            source_dir: None,
            revision,
        }
    }

    pub fn sheet(&self) -> &RgbaImage {
        self.sheet_cell.get_or_init(|| {
            if let Some((base, recipe)) = &self.lazy_source {
                palette::apply_palette_skin(base, *recipe)
            } else {
                RgbaImage::new(self.sheet_w.max(1), self.sheet_h.max(1))
            }
        })
    }

    pub fn sheet_width(&self) -> u32 {
        self.sheet_w
    }

    pub fn sheet_height(&self) -> u32 {
        self.sheet_h
    }

    pub fn is_materialized(&self) -> bool {
        self.sheet_cell.get().is_some()
    }

    pub fn clip(&self, kind: AnimationKind) -> AnimationClip {
        if let Some(clip) = self.manifest.animations.get(kind.key()) {
            return clip.clone();
        }
        // Fallback for Jump -> Play -> Idle so existing 7-row sheets work seamlessly
        if kind == AnimationKind::Jump
            && let Some(clip) = self.manifest.animations.get("play")
        {
            return clip.clone();
        }
        // Fallback for optional play/drag/jump animations
        if let Some(clip) = self.manifest.animations.get("idle") {
            return clip.clone();
        }
        AnimationClip {
            row: 0,
            frames: 1,
            fps: 2.0,
        }
    }

    /// Returns true when the skin should use enhanced procedural animation
    /// (either marked procedural or the requested animation clip has only 1 frame).
    pub fn uses_procedural_anim(&self, kind: AnimationKind) -> bool {
        self.procedural_anim || self.clip(kind).frames <= 1
    }

    pub fn frame_uv(&self, kind: AnimationKind, time_secs: f32) -> ([f32; 2], [f32; 2], u32) {
        let clip = self.clip(kind);
        let frames = clip.frames.max(1);
        let fps = clip.fps.max(0.1);
        let idx = ((time_secs * fps).floor() as u32) % frames;
        self.frame_uv_at(kind, idx)
    }

    pub fn frame_uv_at(&self, kind: AnimationKind, frame_idx: u32) -> ([f32; 2], [f32; 2], u32) {
        let clip = self.clip(kind);
        let frames = clip.frames.max(1);
        let idx = frame_idx % frames;
        let sw = self.sheet_w.max(1) as f32;
        let sh = self.sheet_h.max(1) as f32;
        let fw = self.manifest.frame_width as f32;
        let fh = self.manifest.frame_height as f32;
        let u0 = (idx as f32 * fw) / sw;
        let u1 = ((idx + 1) as f32 * fw) / sw;
        let v0 = (clip.row as f32 * fh) / sh;
        let v1 = ((clip.row + 1) as f32 * fh) / sh;
        ([u0, v0], [u1, v1], idx)
    }

    pub fn extract_frame(&self, kind: AnimationKind, frame_idx: u32) -> RgbaImage {
        let sheet = self.sheet();
        let clip = self.clip(kind);
        let idx = frame_idx % clip.frames.max(1);
        let fw = self.manifest.frame_width;
        let fh = self.manifest.frame_height;
        let mut out = RgbaImage::new(fw, fh);
        let ox = idx * fw;
        let oy = clip.row * fh;
        for y in 0..fh {
            for x in 0..fw {
                if ox + x < sheet.width() && oy + y < sheet.height() {
                    out.put_pixel(x, y, *sheet.get_pixel(ox + x, oy + y));
                }
            }
        }
        out
    }
}

#[derive(Debug, Clone)]
pub struct AssetError {
    pub path: PathBuf,
    pub message: String,
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.message)
    }
}

pub fn sanitize_id(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_underscore = false;
    for ch in input.trim().chars() {
        let c = ch.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() {
            out.push(c);
            prev_underscore = false;
        } else if (c == '_' || c == '-' || c == ' ') && !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "custom_skin".to_string()
    } else {
        out
    }
}

pub struct AssetManager {
    pub custom_dir: PathBuf,
    skins: BTreeMap<String, LoadedSkin>,
    accessories: BTreeMap<AccessoryId, RgbaImage>,
    litter_props: BTreeMap<SpeciesId, RgbaImage>,
    cursor_grab_sprites: BTreeMap<SpeciesId, RgbaImage>,
    cursor_chase_sprites: BTreeMap<SpeciesId, RgbaImage>,
    litter_use_sprites: BTreeMap<SpeciesId, RgbaImage>,
    pub errors: Vec<AssetError>,
    next_revision: u64,
}

impl AssetManager {
    pub fn new(custom_dir: PathBuf) -> Self {
        let mut mgr = Self {
            custom_dir,
            skins: BTreeMap::new(),
            accessories: BTreeMap::new(),
            litter_props: BTreeMap::new(),
            cursor_grab_sprites: BTreeMap::new(),
            cursor_chase_sprites: BTreeMap::new(),
            litter_use_sprites: BTreeMap::new(),
            errors: Vec::new(),
            next_revision: 1,
        };
        mgr.load_builtins();
        mgr.load_accessories();
        mgr.load_props_and_interactions();
        let _ = mgr.reload_custom_skins();
        mgr
    }

    fn load_builtins(&mut self) {
        // 0. Base 6x4 (24 frames, 256x384) multi-frame sprite sheets for all 6 default species
        //    plus Tortoiseshell Cat. All 35 additional palette-swapped skins are registered lazily.
        let base_multiframe_skins: &[(&str, &str, SpeciesId, f32, &[u8])] = &[
            (
                "classic_white",
                "Default / Classic Pixel",
                SpeciesId::Bunny,
                9.0,
                include_bytes!("../../assets/sprites/bunny_sheet.png"),
            ),
            (
                "ginger_tabby",
                "Default / Classic Pixel",
                SpeciesId::Cat,
                9.0,
                include_bytes!("../../assets/sprites/cat_sheet.png"),
            ),
            (
                "cat_tortoiseshell",
                "Tortoiseshell",
                SpeciesId::Cat,
                9.0,
                include_bytes!("../../assets/sprites/cat_tortoiseshell_sheet.png"),
            ),
            (
                "golden_shiba",
                "Default / Classic Pixel",
                SpeciesId::Dog,
                9.0,
                include_bytes!("../../assets/sprites/dog_sheet.png"),
            ),
            (
                "autumn_fox",
                "Default / Classic Pixel",
                SpeciesId::RedFox,
                9.0,
                include_bytes!("../../assets/sprites/fox_sheet.png"),
            ),
            (
                "meadow_green",
                "Default / Classic Pixel",
                SpeciesId::Frog,
                8.0,
                include_bytes!("../../assets/sprites/frog_sheet.png"),
            ),
            (
                "sunny_yellow",
                "Default / Classic Pixel",
                SpeciesId::Duck,
                9.0,
                include_bytes!("../../assets/sprites/duck_sheet.png"),
            ),
            (
                "emerald_parrot",
                "Default / Classic Pixel",
                SpeciesId::Parrot,
                9.0,
                include_bytes!("../../assets/sprites/parrot_sheet.png"),
            ),
            (
                "honey_bee",
                "Default / Classic Pixel",
                SpeciesId::Bee,
                10.0,
                include_bytes!("../../assets/sprites/bee_sheet.png"),
            ),
        ];

        let mut base_by_species: BTreeMap<SpeciesId, Arc<RgbaImage>> = BTreeMap::new();
        for (id, name, species, walk_fps, bytes) in base_multiframe_skins {
            if let Ok(dyn_img) = image::load_from_memory(bytes) {
                let sheet = dyn_img.to_rgba8();
                if *id == species.default_skin_id() {
                    base_by_species.insert(species.clone(), Arc::new(sheet.clone()));
                }
                let manifest = SkinManifest {
                    schema_version: SCHEMA_VERSION,
                    id: (*id).to_string(),
                    name: (*name).to_string(),
                    species: species.slug(),
                    author: "Pawsel Classic Pixel".to_string(),
                    sprite_sheet: format!("{id}_sheet.png"),
                    frame_width: 64,
                    frame_height: 64,
                    animations: multiframe_animations(*walk_fps),
                };
                let rev = self.next_revision;
                self.next_revision += 1;
                self.skins.insert(
                    (*id).to_string(),
                    LoadedSkin::from_eager(
                        manifest,
                        sheet,
                        species.clone(),
                        false,
                        false,
                        false,
                        true,
                        None,
                        rev,
                    ),
                );
            } else {
                log::error!("Failed to decode embedded multi-frame sprite '{id}'");
            }
        }

        // 1. Register 35 lazy programmatic palette-swapped multi-frame skins (zero upfront RAM)
        for spec in palette::all_palette_skins() {
            if let Some(base_arc) = base_by_species.get(&spec.species) {
                let manifest = SkinManifest {
                    schema_version: SCHEMA_VERSION,
                    id: spec.id.to_string(),
                    name: spec.name.to_string(),
                    species: spec.species.slug(),
                    author: "Pawsel Palette Swapper".to_string(),
                    sprite_sheet: format!("{}_sheet.png", spec.id),
                    frame_width: 64,
                    frame_height: 64,
                    animations: multiframe_animations(spec.walk_fps),
                };
                let rev = self.next_revision;
                self.next_revision += 1;
                self.skins.insert(
                    spec.id.to_string(),
                    LoadedSkin::from_lazy_palette(
                        manifest,
                        Arc::clone(base_arc),
                        spec.recipe,
                        spec.species,
                        rev,
                    ),
                );
            }
        }

        // 2. Preserve all original procedural 32x32 sprite sheets as switchable Retro / Minimal (V1) skins
        for (mut manifest, sheet, species) in pixel_art::generate_all_builtin_skins() {
            let orig_id = manifest.id.clone();
            let is_primary_retro = orig_id == species.default_skin_id();
            manifest.id = format!("retro_v1_{orig_id}");
            manifest.name = if is_primary_retro {
                "Retro / Minimal (V1)".to_string()
            } else {
                format!("Retro V1 — {}", manifest.name)
            };
            let key = manifest.id.clone();
            let rev = self.next_revision;
            self.next_revision += 1;
            self.skins.insert(
                key,
                LoadedSkin::from_eager(
                    manifest, sheet, species, false, true, false, false, None, rev,
                ),
            );
        }
    }

    fn load_accessories(&mut self) {
        let embedded_accessories: &[(AccessoryId, &[u8])] = &[
            (
                AccessoryId::WizardHat,
                include_bytes!("../../assets/accessories/wizard_hat.png"),
            ),
            (
                AccessoryId::StrawHat,
                include_bytes!("../../assets/accessories/straw_hat.png"),
            ),
            (
                AccessoryId::Bowtie,
                include_bytes!("../../assets/accessories/bowtie.png"),
            ),
            (
                AccessoryId::Glasses,
                include_bytes!("../../assets/accessories/sunglasses.png"),
            ),
            (
                AccessoryId::Crown,
                include_bytes!("../../assets/accessories/crown.png"),
            ),
            (
                AccessoryId::Backpack,
                include_bytes!("../../assets/accessories/backpack.png"),
            ),
        ];

        for (acc, bytes) in embedded_accessories {
            if let Ok(dyn_img) = image::load_from_memory(bytes) {
                self.accessories.insert(*acc, dyn_img.to_rgba8());
            } else {
                self.accessories
                    .insert(*acc, pixel_art::generate_accessory_overlay(*acc));
            }
        }
    }

    pub fn accessory_image(&self, acc: AccessoryId) -> Option<&RgbaImage> {
        self.accessories.get(&acc)
    }

    fn load_props_and_interactions(&mut self) {
        let litter_entries: &[(SpeciesId, &[u8])] = &[
            (
                SpeciesId::Bunny,
                include_bytes!("../../assets/sprites/props/litter_bunny.png"),
            ),
            (
                SpeciesId::Cat,
                include_bytes!("../../assets/sprites/props/litter_cat.png"),
            ),
            (
                SpeciesId::Dog,
                include_bytes!("../../assets/sprites/props/litter_dog.png"),
            ),
            (
                SpeciesId::RedFox,
                include_bytes!("../../assets/sprites/props/litter_red_fox.png"),
            ),
            (
                SpeciesId::Frog,
                include_bytes!("../../assets/sprites/props/litter_frog.png"),
            ),
            (
                SpeciesId::Duck,
                include_bytes!("../../assets/sprites/props/litter_duck.png"),
            ),
            (
                SpeciesId::Parrot,
                include_bytes!("../../assets/sprites/props/litter_parrot.png"),
            ),
            (
                SpeciesId::Bee,
                include_bytes!("../../assets/sprites/props/litter_bee.png"),
            ),
        ];
        for (sp, bytes) in litter_entries {
            if let Ok(img) = image::load_from_memory(bytes) {
                self.litter_props.insert(sp.clone(), img.to_rgba8());
            }
        }

        let grab_entries: &[(SpeciesId, &[u8])] = &[
            (
                SpeciesId::Bunny,
                include_bytes!("../../assets/sprites/interactions/grab_bunny.png"),
            ),
            (
                SpeciesId::Cat,
                include_bytes!("../../assets/sprites/interactions/grab_cat.png"),
            ),
            (
                SpeciesId::Dog,
                include_bytes!("../../assets/sprites/interactions/grab_dog.png"),
            ),
            (
                SpeciesId::RedFox,
                include_bytes!("../../assets/sprites/interactions/grab_red_fox.png"),
            ),
            (
                SpeciesId::Frog,
                include_bytes!("../../assets/sprites/interactions/grab_frog.png"),
            ),
            (
                SpeciesId::Duck,
                include_bytes!("../../assets/sprites/interactions/grab_duck.png"),
            ),
            (
                SpeciesId::Parrot,
                include_bytes!("../../assets/sprites/interactions/grab_parrot.png"),
            ),
            (
                SpeciesId::Bee,
                include_bytes!("../../assets/sprites/interactions/grab_bee.png"),
            ),
        ];
        for (sp, bytes) in grab_entries {
            if let Ok(img) = image::load_from_memory(bytes) {
                self.cursor_grab_sprites.insert(sp.clone(), img.to_rgba8());
            }
        }

        let chase_entries: &[(SpeciesId, &[u8])] = &[
            (
                SpeciesId::Bunny,
                include_bytes!("../../assets/sprites/interactions/chase_bunny.png"),
            ),
            (
                SpeciesId::Cat,
                include_bytes!("../../assets/sprites/interactions/chase_cat.png"),
            ),
            (
                SpeciesId::Dog,
                include_bytes!("../../assets/sprites/interactions/chase_dog.png"),
            ),
            (
                SpeciesId::RedFox,
                include_bytes!("../../assets/sprites/interactions/chase_red_fox.png"),
            ),
            (
                SpeciesId::Frog,
                include_bytes!("../../assets/sprites/interactions/chase_frog.png"),
            ),
            (
                SpeciesId::Duck,
                include_bytes!("../../assets/sprites/interactions/chase_duck.png"),
            ),
            (
                SpeciesId::Parrot,
                include_bytes!("../../assets/sprites/interactions/chase_parrot.png"),
            ),
            (
                SpeciesId::Bee,
                include_bytes!("../../assets/sprites/interactions/chase_bee.png"),
            ),
        ];
        for (sp, bytes) in chase_entries {
            if let Ok(img) = image::load_from_memory(bytes) {
                self.cursor_chase_sprites.insert(sp.clone(), img.to_rgba8());
            }
        }

        let use_entries: &[(SpeciesId, &[u8])] = &[
            (
                SpeciesId::Bunny,
                include_bytes!("../../assets/sprites/interactions/litter_use_bunny.png"),
            ),
            (
                SpeciesId::Cat,
                include_bytes!("../../assets/sprites/interactions/litter_use_cat.png"),
            ),
            (
                SpeciesId::Dog,
                include_bytes!("../../assets/sprites/interactions/litter_use_dog.png"),
            ),
            (
                SpeciesId::RedFox,
                include_bytes!("../../assets/sprites/interactions/litter_use_red_fox.png"),
            ),
            (
                SpeciesId::Frog,
                include_bytes!("../../assets/sprites/interactions/litter_use_frog.png"),
            ),
            (
                SpeciesId::Duck,
                include_bytes!("../../assets/sprites/interactions/litter_use_duck.png"),
            ),
            (
                SpeciesId::Parrot,
                include_bytes!("../../assets/sprites/interactions/litter_use_parrot.png"),
            ),
            (
                SpeciesId::Bee,
                include_bytes!("../../assets/sprites/interactions/litter_use_bee.png"),
            ),
        ];
        for (sp, bytes) in use_entries {
            if let Ok(img) = image::load_from_memory(bytes) {
                self.litter_use_sprites.insert(sp.clone(), img.to_rgba8());
            }
        }
    }

    pub fn litter_prop_image(&self, sp: &SpeciesId) -> Option<&RgbaImage> {
        self.litter_props
            .get(sp)
            .or_else(|| self.litter_props.get(&SpeciesId::Bunny))
    }

    pub fn cursor_grab_image(&self, sp: &SpeciesId) -> Option<&RgbaImage> {
        self.cursor_grab_sprites
            .get(sp)
            .or_else(|| self.cursor_grab_sprites.get(&SpeciesId::Bunny))
    }

    pub fn cursor_chase_image(&self, sp: &SpeciesId) -> Option<&RgbaImage> {
        self.cursor_chase_sprites
            .get(sp)
            .or_else(|| self.cursor_chase_sprites.get(&SpeciesId::Bunny))
    }

    pub fn litter_use_image(&self, sp: &SpeciesId) -> Option<&RgbaImage> {
        self.litter_use_sprites
            .get(sp)
            .or_else(|| self.litter_use_sprites.get(&SpeciesId::Bunny))
    }

    pub fn default_skin(&self) -> &LoadedSkin {
        self.skins
            .get("classic_white")
            .or_else(|| self.skins.values().next())
            .expect("Built-in skins are always present")
    }

    pub fn revision(&self) -> u64 {
        self.next_revision
    }

    pub fn get_skin(&self, skin_id: &str) -> &LoadedSkin {
        self.skins
            .get(skin_id)
            .unwrap_or_else(|| self.default_skin())
    }

    pub fn get_skin_exact(&self, skin_id: &str) -> Option<&LoadedSkin> {
        self.skins.get(skin_id)
    }

    pub fn all_skins(&self) -> impl Iterator<Item = &LoadedSkin> {
        self.skins.values()
    }

    pub fn skins_for_species(&self, species: &SpeciesId) -> Vec<&LoadedSkin> {
        let mut list: Vec<&LoadedSkin> = self
            .skins
            .values()
            .filter(|s| &s.species == species)
            .collect();
        list.sort_by_key(|s| {
            let is_default = s.manifest.id == species.default_skin_id();
            let rank = if is_default {
                0
            } else if s.manifest.id == "cat_tortoiseshell" {
                1
            } else if !s.is_custom && !s.is_retro {
                2
            } else if s.is_custom {
                3
            } else if s.manifest.id == format!("retro_v1_{}", species.default_skin_id()) {
                4
            } else {
                5
            };
            (rank, s.manifest.name.clone())
        });
        list
    }

    pub fn custom_skins(&self) -> Vec<&LoadedSkin> {
        self.skins.values().filter(|s| s.is_custom).collect()
    }

    pub fn ensure_custom_dir(&self) -> Result<(), String> {
        fs::create_dir_all(&self.custom_dir)
            .map_err(|e| format!("Failed to create {}: {e}", self.custom_dir.display()))
    }

    pub fn reload_custom_skins(&mut self) -> Vec<String> {
        let mut reloaded_ids = Vec::new();
        self.errors.clear();
        self.skins.retain(|_, s| !s.is_custom);
        self.next_revision += 1;

        if !self.custom_dir.exists() {
            return reloaded_ids;
        }

        let entries = match fs::read_dir(&self.custom_dir) {
            Ok(e) => e,
            Err(err) => {
                self.errors.push(AssetError {
                    path: self.custom_dir.clone(),
                    message: format!("Cannot read custom skins directory: {err}"),
                });
                return reloaded_ids;
            }
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let manifest_path = path.join("skin.json");
                if manifest_path.exists() {
                    match self.load_custom_from_manifest(&manifest_path) {
                        Ok(skin) => {
                            let id = skin.manifest.id.clone();
                            self.skins.insert(id.clone(), skin);
                            reloaded_ids.push(id);
                        }
                        Err(err) => self.errors.push(err),
                    }
                }
            } else if path.extension().and_then(|s| s.to_str()) == Some("json") {
                match self.load_custom_from_manifest(&path) {
                    Ok(skin) => {
                        let id = skin.manifest.id.clone();
                        self.skins.insert(id.clone(), skin);
                        reloaded_ids.push(id);
                    }
                    Err(err) => self.errors.push(err),
                }
            }
        }

        reloaded_ids
    }

    fn load_custom_from_manifest(
        &mut self,
        manifest_path: &Path,
    ) -> Result<LoadedSkin, AssetError> {
        let raw = fs::read_to_string(manifest_path).map_err(|e| AssetError {
            path: manifest_path.to_path_buf(),
            message: format!("Failed to read manifest: {e}"),
        })?;
        let manifest = manifest::parse_manifest(&raw).map_err(|e| AssetError {
            path: manifest_path.to_path_buf(),
            message: e.to_string(),
        })?;
        let parent = manifest_path.parent().unwrap_or_else(|| Path::new("."));
        let sheet_path = parent.join(&manifest.sprite_sheet);
        let dyn_img = image::open(&sheet_path).map_err(|e| AssetError {
            path: sheet_path.clone(),
            message: format!("Failed to decode PNG sprite sheet: {e}"),
        })?;
        if dyn_img.width() > 4096 || dyn_img.height() > 4096 {
            return Err(AssetError {
                path: sheet_path.clone(),
                message: format!(
                    "Sprite sheet dimensions {}x{} exceed 4096x4096 limit",
                    dyn_img.width(),
                    dyn_img.height()
                ),
            });
        }
        let sheet = dyn_img.to_rgba8();
        manifest::validate_manifest_against_sheet(&manifest, sheet.width(), sheet.height())
            .map_err(|e| AssetError {
                path: sheet_path.clone(),
                message: e.to_string(),
            })?;

        let species = SpeciesId::from_slug(&manifest.species);
        let rev = self.next_revision;
        self.next_revision += 1;
        Ok(LoadedSkin::from_eager(
            manifest,
            sheet,
            species,
            true,
            false,
            false,
            false,
            Some(parent.to_path_buf()),
            rev,
        ))
    }

    pub fn save_custom_skin(
        &mut self,
        manifest: &SkinManifest,
        sheet: &RgbaImage,
    ) -> Result<PathBuf, String> {
        manifest::validate_manifest_against_sheet(manifest, sheet.width(), sheet.height())
            .map_err(|e| e.to_string())?;
        self.ensure_custom_dir()?;
        let dir = self.custom_dir.join(sanitize_id(&manifest.id));
        fs::create_dir_all(&dir).map_err(|e| format!("Failed to create skin folder: {e}"))?;

        let sheet_path = dir.join(&manifest.sprite_sheet);
        sheet
            .save(&sheet_path)
            .map_err(|e| format!("Failed to save sprite sheet PNG: {e}"))?;

        let manifest_path = dir.join("skin.json");
        let json = serde_json::to_string_pretty(manifest)
            .map_err(|e| format!("Failed to serialize skin manifest: {e}"))?;
        fs::write(&manifest_path, json).map_err(|e| format!("Failed to write skin.json: {e}"))?;

        let _ = self.reload_custom_skins();
        Ok(dir)
    }

    pub fn import_sprite_file(&mut self, file_path: &Path) -> Result<String, String> {
        let ext = file_path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        if ext == "json" {
            let skin = self
                .load_custom_from_manifest(file_path)
                .map_err(|e| e.to_string())?;
            let id = skin.manifest.id.clone();
            self.save_custom_skin(&skin.manifest, skin.sheet())?;
            Ok(id)
        } else if ext == "png" {
            let img = image::open(file_path)
                .map_err(|e| format!("Invalid PNG image: {e}"))?
                .to_rgba8();
            if img.width() > 4096 || img.height() > 4096 {
                return Err(format!(
                    "PNG is too large ({}x{}). Maximum supported size is 4096x4096 px.",
                    img.width(),
                    img.height()
                ));
            }
            if img.width() < 8 || img.height() < 8 {
                return Err(format!(
                    "PNG is too small ({}x{}). Minimum is 8x8 px.",
                    img.width(),
                    img.height()
                ));
            }
            let stem = file_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("imported_pet");
            let id = sanitize_id(stem);
            let is_single_frame = img.width() == img.height() && img.width() <= 256;
            let (fw, fh, animations) = if is_single_frame {
                let mut map = BTreeMap::new();
                for kind in AnimationKind::ALL {
                    map.insert(
                        kind.key().to_string(),
                        AnimationClip {
                            row: 0,
                            frames: 1,
                            fps: kind.default_fps(),
                        },
                    );
                }
                (img.width(), img.height(), map)
            } else {
                let cols = (img.width() / FRAME_SIZE).max(1);
                let rows = (img.height() / FRAME_SIZE).max(1);
                let mut map = BTreeMap::new();
                for kind in AnimationKind::ALL {
                    let row = kind.row_index();
                    if row < rows {
                        map.insert(
                            kind.key().to_string(),
                            AnimationClip {
                                row,
                                frames: cols.min(kind.default_frame_count()).max(1),
                                fps: kind.default_fps(),
                            },
                        );
                    }
                }
                map.entry("idle".to_string()).or_insert(AnimationClip {
                    row: 0,
                    frames: 1,
                    fps: 2.0,
                });
                (FRAME_SIZE, FRAME_SIZE, map)
            };
            let manifest = SkinManifest {
                schema_version: SCHEMA_VERSION,
                id: id.clone(),
                name: stem.to_string(),
                species: "bunny".to_string(),
                author: "Imported".to_string(),
                sprite_sheet: "sprite_sheet.png".to_string(),
                frame_width: fw,
                frame_height: fh,
                animations,
            };
            self.save_custom_skin(&manifest, &img)?;
            Ok(id)
        } else {
            Err(
                "Unsupported file format. Please select a .png sprite sheet or .json manifest."
                    .to_string(),
            )
        }
    }
}
