use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use image::RgbaImage;
use serde::{Deserialize, Serialize};

pub mod manifest;
pub mod pixel_art;
pub mod watcher;

pub use manifest::{AnimationClip, SCHEMA_VERSION, SkinManifest, ValidationError};

pub const FRAME_SIZE: u32 = 32;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SpeciesId {
    Bunny,
    Cat,
    Dog,
    RedFox,
    Frog,
    Duck,
    Custom(String),
}

impl SpeciesId {
    pub const BUILTIN: [SpeciesId; 6] = [
        SpeciesId::Bunny,
        SpeciesId::Cat,
        SpeciesId::Dog,
        SpeciesId::RedFox,
        SpeciesId::Frog,
        SpeciesId::Duck,
    ];

    pub fn display_name(&self) -> String {
        match self {
            SpeciesId::Bunny => "Bunny".to_string(),
            SpeciesId::Cat => "Cat / Kitten".to_string(),
            SpeciesId::Dog => "Dog / Puppy".to_string(),
            SpeciesId::RedFox => "Red Fox".to_string(),
            SpeciesId::Frog => "Tree Frog".to_string(),
            SpeciesId::Duck => "Duckling".to_string(),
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
            SpeciesId::Custom(_) => "yum!",
        }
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
            rel_y: 0.22,
            rel_size: 0.58,
        },
        (SpeciesId::Bunny | SpeciesId::Custom(_), AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.36,
            rel_y: 0.26,
            rel_size: 0.54,
        },
        (SpeciesId::Bunny | SpeciesId::Custom(_), AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.36,
            rel_y: 0.24,
            rel_size: 0.40,
        },
        (SpeciesId::Bunny | SpeciesId::Custom(_), AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.30,
            rel_y: 0.50,
            rel_size: 0.38,
        },
        (SpeciesId::Bunny | SpeciesId::Custom(_), AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.32,
            rel_y: 0.72,
            rel_size: 0.34,
        },
        (SpeciesId::Bunny | SpeciesId::Custom(_), AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.68,
            rel_y: 0.64,
            rel_size: 0.44,
        },
        // Cat
        (SpeciesId::Cat, AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.14,
            rel_size: 0.58,
        },
        (SpeciesId::Cat, AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.17,
            rel_size: 0.54,
        },
        (SpeciesId::Cat, AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.16,
            rel_size: 0.40,
        },
        (SpeciesId::Cat, AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.38,
            rel_y: 0.39,
            rel_size: 0.40,
        },
        (SpeciesId::Cat, AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.38,
            rel_y: 0.62,
            rel_size: 0.34,
        },
        (SpeciesId::Cat, AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.68,
            rel_y: 0.62,
            rel_size: 0.42,
        },
        // Dog
        (SpeciesId::Dog, AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.12,
            rel_size: 0.58,
        },
        (SpeciesId::Dog, AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.15,
            rel_size: 0.54,
        },
        (SpeciesId::Dog, AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.14,
            rel_size: 0.40,
        },
        (SpeciesId::Dog, AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.36,
            rel_y: 0.38,
            rel_size: 0.40,
        },
        (SpeciesId::Dog, AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.38,
            rel_y: 0.64,
            rel_size: 0.34,
        },
        (SpeciesId::Dog, AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.68,
            rel_y: 0.62,
            rel_size: 0.42,
        },
        // Red Fox
        (SpeciesId::RedFox, AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.28,
            rel_y: 0.13,
            rel_size: 0.56,
        },
        (SpeciesId::RedFox, AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.28,
            rel_y: 0.16,
            rel_size: 0.52,
        },
        (SpeciesId::RedFox, AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.28,
            rel_y: 0.14,
            rel_size: 0.38,
        },
        (SpeciesId::RedFox, AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.28,
            rel_y: 0.38,
            rel_size: 0.38,
        },
        (SpeciesId::RedFox, AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.30,
            rel_y: 0.60,
            rel_size: 0.32,
        },
        (SpeciesId::RedFox, AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.58,
            rel_y: 0.58,
            rel_size: 0.40,
        },
        // Frog
        (SpeciesId::Frog, AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.44,
            rel_y: 0.16,
            rel_size: 0.54,
        },
        (SpeciesId::Frog, AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.44,
            rel_y: 0.19,
            rel_size: 0.50,
        },
        (SpeciesId::Frog, AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.44,
            rel_y: 0.17,
            rel_size: 0.36,
        },
        (SpeciesId::Frog, AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.38,
            rel_y: 0.30,
            rel_size: 0.42,
        },
        (SpeciesId::Frog, AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.40,
            rel_y: 0.62,
            rel_size: 0.34,
        },
        (SpeciesId::Frog, AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.72,
            rel_y: 0.60,
            rel_size: 0.40,
        },
        // Duck
        (SpeciesId::Duck, AccessoryId::WizardHat) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.10,
            rel_size: 0.54,
        },
        (SpeciesId::Duck, AccessoryId::StrawHat) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.13,
            rel_size: 0.50,
        },
        (SpeciesId::Duck, AccessoryId::Crown) => AccessoryAnchor {
            rel_x: 0.42,
            rel_y: 0.11,
            rel_size: 0.36,
        },
        (SpeciesId::Duck, AccessoryId::Glasses) => AccessoryAnchor {
            rel_x: 0.36,
            rel_y: 0.28,
            rel_size: 0.36,
        },
        (SpeciesId::Duck, AccessoryId::Bowtie) => AccessoryAnchor {
            rel_x: 0.38,
            rel_y: 0.56,
            rel_size: 0.30,
        },
        (SpeciesId::Duck, AccessoryId::Backpack) => AccessoryAnchor {
            rel_x: 0.68,
            rel_y: 0.60,
            rel_size: 0.40,
        },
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
    pub sheet: RgbaImage,
    pub species: SpeciesId,
    pub is_custom: bool,
    pub is_retro: bool,
    pub procedural_anim: bool,
    pub source_dir: Option<PathBuf>,
    pub revision: u64,
}

impl LoadedSkin {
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
        let sw = self.sheet.width().max(1) as f32;
        let sh = self.sheet.height().max(1) as f32;
        let fw = self.manifest.frame_width as f32;
        let fh = self.manifest.frame_height as f32;
        let u0 = (idx as f32 * fw) / sw;
        let u1 = ((idx + 1) as f32 * fw) / sw;
        let v0 = (clip.row as f32 * fh) / sh;
        let v1 = ((clip.row + 1) as f32 * fh) / sh;
        ([u0, v0], [u1, v1], idx)
    }

    pub fn extract_frame(&self, kind: AnimationKind, frame_idx: u32) -> RgbaImage {
        let clip = self.clip(kind);
        let idx = frame_idx % clip.frames.max(1);
        let fw = self.manifest.frame_width;
        let fh = self.manifest.frame_height;
        let mut out = RgbaImage::new(fw, fh);
        let ox = idx * fw;
        let oy = clip.row * fh;
        for y in 0..fh {
            for x in 0..fw {
                if ox + x < self.sheet.width() && oy + y < self.sheet.height() {
                    out.put_pixel(x, y, *self.sheet.get_pixel(ox + x, oy + y));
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
    pub errors: Vec<AssetError>,
    next_revision: u64,
}

impl AssetManager {
    pub fn new(custom_dir: PathBuf) -> Self {
        let mut mgr = Self {
            custom_dir,
            skins: BTreeMap::new(),
            accessories: BTreeMap::new(),
            errors: Vec::new(),
            next_revision: 1,
        };
        mgr.load_builtins();
        mgr.load_accessories();
        let _ = mgr.reload_custom_skins();
        mgr
    }

    fn load_builtins(&mut self) {
        // 1. New Default / Classic Pixel 64x64 sprites from assets/sprites/
        let embedded_skins: &[(&str, &str, SpeciesId, &[u8])] = &[
            (
                "classic_white",
                "Default / Classic Pixel",
                SpeciesId::Bunny,
                include_bytes!("../../assets/sprites/bunny.png"),
            ),
            (
                "strawberry_pink",
                "Strawberry Pink",
                SpeciesId::Bunny,
                include_bytes!("../../assets/sprites/bunny_strawberry_pink.png"),
            ),
            (
                "tuxedo_black",
                "Tuxedo Black",
                SpeciesId::Bunny,
                include_bytes!("../../assets/sprites/bunny_tuxedo_black.png"),
            ),
            (
                "cyber_bunny",
                "Cyber Bunny",
                SpeciesId::Bunny,
                include_bytes!("../../assets/sprites/bunny_cyber_bunny.png"),
            ),
            (
                "golden_caramel",
                "Golden Caramel",
                SpeciesId::Bunny,
                include_bytes!("../../assets/sprites/bunny_golden_caramel.png"),
            ),
            (
                "ginger_tabby",
                "Default / Classic Pixel",
                SpeciesId::Cat,
                include_bytes!("../../assets/sprites/cat.png"),
            ),
            (
                "golden_shiba",
                "Default / Classic Pixel",
                SpeciesId::Dog,
                include_bytes!("../../assets/sprites/dog.png"),
            ),
            (
                "autumn_fox",
                "Default / Classic Pixel",
                SpeciesId::RedFox,
                include_bytes!("../../assets/sprites/red_fox.png"),
            ),
            (
                "meadow_green",
                "Default / Classic Pixel",
                SpeciesId::Frog,
                include_bytes!("../../assets/sprites/frog.png"),
            ),
            (
                "sunny_yellow",
                "Default / Classic Pixel",
                SpeciesId::Duck,
                include_bytes!("../../assets/sprites/duck.png"),
            ),
        ];

        for (id, name, species, bytes) in embedded_skins {
            if let Ok(dyn_img) = image::load_from_memory(bytes) {
                let sheet = dyn_img.to_rgba8();
                let mut animations = BTreeMap::new();
                for kind in AnimationKind::ALL {
                    animations.insert(
                        kind.key().to_string(),
                        AnimationClip {
                            row: 0,
                            frames: 1,
                            fps: kind.default_fps(),
                        },
                    );
                }
                let manifest = SkinManifest {
                    schema_version: SCHEMA_VERSION,
                    id: (*id).to_string(),
                    name: (*name).to_string(),
                    species: species.slug(),
                    author: "Pawsel Classic Pixel".to_string(),
                    sprite_sheet: "sprite_sheet.png".to_string(),
                    frame_width: sheet.width(),
                    frame_height: sheet.height(),
                    animations,
                };
                let rev = self.next_revision;
                self.next_revision += 1;
                self.skins.insert(
                    (*id).to_string(),
                    LoadedSkin {
                        manifest,
                        sheet,
                        species: species.clone(),
                        is_custom: false,
                        is_retro: false,
                        procedural_anim: true,
                        source_dir: None,
                        revision: rev,
                    },
                );
            } else {
                log::error!("Failed to decode embedded sprite '{id}'");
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
                LoadedSkin {
                    manifest,
                    sheet,
                    species,
                    is_custom: false,
                    is_retro: true,
                    procedural_anim: false,
                    source_dir: None,
                    revision: rev,
                },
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
            } else if !s.is_custom && !s.is_retro {
                1
            } else if s.is_custom {
                2
            } else if s.manifest.id == format!("retro_v1_{}", species.default_skin_id()) {
                3
            } else {
                4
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
        Ok(LoadedSkin {
            manifest,
            sheet,
            species,
            is_custom: true,
            is_retro: false,
            procedural_anim: false,
            source_dir: Some(parent.to_path_buf()),
            revision: rev,
        })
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
            self.save_custom_skin(&skin.manifest, &skin.sheet)?;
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
