use std::fs;
use std::path::Path;

use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::{ColorType, Rgba, RgbaImage};

use super::{AccessoryId, AnimationKind, FRAME_SIZE, SCHEMA_VERSION, SkinManifest, SpeciesId};

#[derive(Clone, Copy)]
struct Palette {
    outline: [u8; 4],
    body: [u8; 4],
    shade: [u8; 4],
    highlight: [u8; 4],
    belly: [u8; 4],
    inner_ear: [u8; 4],
    eye: [u8; 4],
    blush: [u8; 4],
    nose: [u8; 4],
    food_main: [u8; 4],
    food_accent: [u8; 4],
    extra: [u8; 4],
}

#[derive(Clone)]
struct SkinSpec {
    id: &'static str,
    name: &'static str,
    species: SpeciesId,
    palette: Palette,
    outfit: OutfitKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OutfitKind {
    None,
    WizardHat,
    CyberVisor,
    BowTieSmall,
    Tuxedo,
}

const fn c(r: u8, g: u8, b: u8) -> [u8; 4] {
    [r, g, b, 255]
}

const OUTLINE_DARK: [u8; 4] = c(34, 34, 48);
const BLUSH_PINK: [u8; 4] = [255, 138, 174, 210];

fn bunny_specs() -> Vec<SkinSpec> {
    vec![
        SkinSpec {
            id: "classic_white",
            name: "Classic White",
            species: SpeciesId::Bunny,
            palette: Palette {
                outline: OUTLINE_DARK,
                body: c(246, 248, 252),
                shade: c(206, 216, 232),
                highlight: c(255, 255, 255),
                belly: c(255, 255, 255),
                inner_ear: c(250, 174, 198),
                eye: c(34, 40, 56),
                blush: BLUSH_PINK,
                nose: c(242, 130, 162),
                food_main: c(248, 140, 42),
                food_accent: c(68, 178, 78),
                extra: c(240, 244, 252),
            },
            outfit: OutfitKind::None,
        },
        SkinSpec {
            id: "strawberry_pink",
            name: "Strawberry Pink",
            species: SpeciesId::Bunny,
            palette: Palette {
                outline: c(72, 34, 52),
                body: c(255, 192, 214),
                shade: c(232, 144, 178),
                highlight: c(255, 224, 236),
                belly: c(255, 238, 244),
                inner_ear: c(255, 136, 176),
                eye: c(58, 28, 44),
                blush: [255, 108, 148, 220],
                nose: c(232, 82, 128),
                food_main: c(242, 72, 92),
                food_accent: c(72, 186, 84),
                extra: c(255, 214, 228),
            },
            outfit: OutfitKind::BowTieSmall,
        },
        SkinSpec {
            id: "tuxedo_black",
            name: "Tuxedo Black",
            species: SpeciesId::Bunny,
            palette: Palette {
                outline: c(16, 18, 26),
                body: c(52, 56, 72),
                shade: c(32, 35, 48),
                highlight: c(86, 92, 114),
                belly: c(242, 244, 248),
                inner_ear: c(212, 148, 172),
                eye: c(248, 250, 255),
                blush: [255, 138, 174, 170],
                nose: c(242, 152, 180),
                food_main: c(248, 140, 42),
                food_accent: c(68, 178, 78),
                extra: c(226, 62, 82),
            },
            outfit: OutfitKind::Tuxedo,
        },
        SkinSpec {
            id: "wizard_hat",
            name: "Wizard Hat",
            species: SpeciesId::Bunny,
            palette: Palette {
                outline: c(32, 28, 52),
                body: c(238, 236, 252),
                shade: c(194, 190, 224),
                highlight: c(255, 255, 255),
                belly: c(250, 248, 255),
                inner_ear: c(232, 168, 218),
                eye: c(42, 34, 72),
                blush: BLUSH_PINK,
                nose: c(224, 134, 190),
                food_main: c(248, 140, 42),
                food_accent: c(68, 178, 78),
                extra: c(98, 76, 198),
            },
            outfit: OutfitKind::WizardHat,
        },
        SkinSpec {
            id: "cyber_bunny",
            name: "Cyber Bunny",
            species: SpeciesId::Bunny,
            palette: Palette {
                outline: c(18, 26, 40),
                body: c(68, 82, 108),
                shade: c(44, 54, 76),
                highlight: c(108, 134, 168),
                belly: c(148, 182, 212),
                inner_ear: c(56, 220, 248),
                eye: c(56, 248, 255),
                blush: [56, 220, 248, 190],
                nose: c(255, 86, 192),
                food_main: c(56, 220, 248),
                food_accent: c(255, 86, 192),
                extra: c(56, 248, 255),
            },
            outfit: OutfitKind::CyberVisor,
        },
        SkinSpec {
            id: "golden_caramel",
            name: "Golden Caramel",
            species: SpeciesId::Bunny,
            palette: Palette {
                outline: c(68, 42, 24),
                body: c(236, 182, 112),
                shade: c(204, 138, 68),
                highlight: c(252, 216, 160),
                belly: c(255, 240, 214),
                inner_ear: c(246, 162, 152),
                eye: c(52, 32, 20),
                blush: [248, 136, 118, 195],
                nose: c(198, 102, 82),
                food_main: c(248, 140, 42),
                food_accent: c(68, 178, 78),
                extra: c(255, 224, 142),
            },
            outfit: OutfitKind::None,
        },
    ]
}

fn cat_specs() -> Vec<SkinSpec> {
    vec![
        SkinSpec {
            id: "ginger_tabby",
            name: "Ginger Tabby",
            species: SpeciesId::Cat,
            palette: Palette {
                outline: c(68, 38, 22),
                body: c(244, 156, 72),
                shade: c(206, 112, 42),
                highlight: c(255, 198, 128),
                belly: c(255, 238, 212),
                inner_ear: c(248, 164, 168),
                eye: c(48, 68, 42),
                blush: BLUSH_PINK,
                nose: c(238, 122, 138),
                food_main: c(108, 186, 238),
                food_accent: c(244, 248, 255),
                extra: c(192, 92, 32),
            },
            outfit: OutfitKind::None,
        },
        SkinSpec {
            id: "calico_cream",
            name: "Cream Calico",
            species: SpeciesId::Cat,
            palette: Palette {
                outline: c(58, 42, 34),
                body: c(250, 238, 218),
                shade: c(218, 196, 168),
                highlight: c(255, 250, 240),
                belly: c(255, 252, 248),
                inner_ear: c(244, 168, 174),
                eye: c(48, 40, 36),
                blush: BLUSH_PINK,
                nose: c(234, 132, 148),
                food_main: c(108, 186, 238),
                food_accent: c(244, 248, 255),
                extra: c(226, 134, 58),
            },
            outfit: OutfitKind::None,
        },
        SkinSpec {
            id: "midnight_cat",
            name: "Midnight Black",
            species: SpeciesId::Cat,
            palette: Palette {
                outline: c(16, 16, 24),
                body: c(52, 54, 72),
                shade: c(34, 34, 48),
                highlight: c(84, 88, 112),
                belly: c(72, 76, 98),
                inner_ear: c(198, 138, 166),
                eye: c(250, 214, 78),
                blush: [255, 138, 174, 150],
                nose: c(224, 142, 168),
                food_main: c(108, 186, 238),
                food_accent: c(244, 248, 255),
                extra: c(38, 40, 56),
            },
            outfit: OutfitKind::BowTieSmall,
        },
        SkinSpec {
            id: "silver_kitty",
            name: "Silver Misty",
            species: SpeciesId::Cat,
            palette: Palette {
                outline: c(42, 48, 62),
                body: c(196, 204, 218),
                shade: c(148, 158, 178),
                highlight: c(228, 234, 244),
                belly: c(242, 246, 252),
                inner_ear: c(232, 168, 188),
                eye: c(58, 142, 212),
                blush: BLUSH_PINK,
                nose: c(228, 138, 162),
                food_main: c(108, 186, 238),
                food_accent: c(244, 248, 255),
                extra: c(118, 128, 148),
            },
            outfit: OutfitKind::None,
        },
    ]
}

fn dog_specs() -> Vec<SkinSpec> {
    vec![
        SkinSpec {
            id: "golden_shiba",
            name: "Golden Shiba",
            species: SpeciesId::Dog,
            palette: Palette {
                outline: c(68, 44, 24),
                body: c(232, 168, 86),
                shade: c(194, 128, 52),
                highlight: c(248, 206, 138),
                belly: c(252, 238, 212),
                inner_ear: c(242, 186, 162),
                eye: c(42, 28, 18),
                blush: BLUSH_PINK,
                nose: c(38, 30, 28),
                food_main: c(246, 242, 232),
                food_accent: c(212, 202, 184),
                extra: c(226, 72, 72),
            },
            outfit: OutfitKind::None,
        },
        SkinSpec {
            id: "cocoa_pup",
            name: "Cocoa Puppy",
            species: SpeciesId::Dog,
            palette: Palette {
                outline: c(42, 24, 16),
                body: c(142, 92, 62),
                shade: c(102, 62, 38),
                highlight: c(178, 124, 88),
                belly: c(224, 194, 168),
                inner_ear: c(192, 126, 118),
                eye: c(28, 18, 14),
                blush: [242, 128, 146, 170],
                nose: c(32, 22, 20),
                food_main: c(246, 242, 232),
                food_accent: c(212, 202, 184),
                extra: c(72, 172, 232),
            },
            outfit: OutfitKind::None,
        },
        SkinSpec {
            id: "snow_samoyed",
            name: "Cloud Samoyed",
            species: SpeciesId::Dog,
            palette: Palette {
                outline: c(48, 54, 72),
                body: c(248, 248, 252),
                shade: c(212, 218, 232),
                highlight: c(255, 255, 255),
                belly: c(255, 255, 255),
                inner_ear: c(248, 182, 194),
                eye: c(34, 38, 52),
                blush: BLUSH_PINK,
                nose: c(42, 42, 54),
                food_main: c(246, 242, 232),
                food_accent: c(212, 202, 184),
                extra: c(248, 108, 128),
            },
            outfit: OutfitKind::None,
        },
        SkinSpec {
            id: "corgi_tan",
            name: "Sunny Corgi",
            species: SpeciesId::Dog,
            palette: Palette {
                outline: c(68, 40, 22),
                body: c(238, 152, 68),
                shade: c(198, 112, 38),
                highlight: c(254, 196, 122),
                belly: c(255, 246, 232),
                inner_ear: c(248, 172, 162),
                eye: c(42, 28, 20),
                blush: BLUSH_PINK,
                nose: c(36, 28, 26),
                food_main: c(246, 242, 232),
                food_accent: c(212, 202, 184),
                extra: c(68, 186, 122),
            },
            outfit: OutfitKind::None,
        },
    ]
}

fn fox_specs() -> Vec<SkinSpec> {
    vec![
        SkinSpec {
            id: "autumn_fox",
            name: "Autumn Red",
            species: SpeciesId::RedFox,
            palette: Palette {
                outline: c(62, 28, 18),
                body: c(226, 98, 44),
                shade: c(178, 64, 24),
                highlight: c(248, 144, 78),
                belly: c(252, 242, 228),
                inner_ear: c(74, 42, 36),
                eye: c(38, 24, 20),
                blush: BLUSH_PINK,
                nose: c(32, 22, 22),
                food_main: c(218, 48, 92),
                food_accent: c(68, 178, 84),
                extra: c(58, 36, 30),
            },
            outfit: OutfitKind::None,
        },
        SkinSpec {
            id: "arctic_fox",
            name: "Arctic Snow",
            species: SpeciesId::RedFox,
            palette: Palette {
                outline: c(44, 54, 74),
                body: c(238, 246, 255),
                shade: c(188, 208, 232),
                highlight: c(255, 255, 255),
                belly: c(255, 255, 255),
                inner_ear: c(174, 198, 224),
                eye: c(42, 72, 118),
                blush: [248, 152, 188, 190],
                nose: c(42, 48, 64),
                food_main: c(84, 168, 242),
                food_accent: c(68, 188, 128),
                extra: c(148, 182, 218),
            },
            outfit: OutfitKind::None,
        },
        SkinSpec {
            id: "kitsune_gold",
            name: "Spirit Kitsune",
            species: SpeciesId::RedFox,
            palette: Palette {
                outline: c(58, 32, 38),
                body: c(252, 244, 232),
                shade: c(224, 202, 182),
                highlight: c(255, 255, 250),
                belly: c(255, 252, 246),
                inner_ear: c(236, 68, 78),
                eye: c(212, 48, 62),
                blush: [246, 108, 118, 200],
                nose: c(48, 28, 32),
                food_main: c(242, 82, 82),
                food_accent: c(252, 208, 68),
                extra: c(236, 68, 78),
            },
            outfit: OutfitKind::None,
        },
    ]
}

fn frog_specs() -> Vec<SkinSpec> {
    vec![
        SkinSpec {
            id: "meadow_green",
            name: "Meadow Green",
            species: SpeciesId::Frog,
            palette: Palette {
                outline: c(26, 56, 32),
                body: c(96, 198, 92),
                shade: c(58, 148, 64),
                highlight: c(154, 232, 138),
                belly: c(224, 246, 196),
                inner_ear: c(142, 224, 128),
                eye: c(28, 38, 30),
                blush: [252, 132, 152, 210],
                nose: c(48, 112, 52),
                food_main: c(68, 68, 86),
                food_accent: c(186, 224, 252),
                extra: c(68, 168, 72),
            },
            outfit: OutfitKind::None,
        },
        SkinSpec {
            id: "mint_frog",
            name: "Mint Splash",
            species: SpeciesId::Frog,
            palette: Palette {
                outline: c(22, 54, 52),
                body: c(96, 218, 196),
                shade: c(54, 168, 148),
                highlight: c(162, 246, 232),
                belly: c(228, 252, 246),
                inner_ear: c(148, 238, 222),
                eye: c(24, 42, 42),
                blush: BLUSH_PINK,
                nose: c(42, 128, 112),
                food_main: c(68, 68, 86),
                food_accent: c(186, 224, 252),
                extra: c(54, 182, 162),
            },
            outfit: OutfitKind::None,
        },
        SkinSpec {
            id: "poison_berry",
            name: "Blue Dart",
            species: SpeciesId::Frog,
            palette: Palette {
                outline: c(20, 28, 58),
                body: c(68, 152, 244),
                shade: c(38, 98, 192),
                highlight: c(128, 196, 255),
                belly: c(196, 228, 255),
                inner_ear: c(108, 182, 255),
                eye: c(24, 28, 46),
                blush: [248, 128, 212, 190],
                nose: c(32, 72, 148),
                food_main: c(248, 214, 68),
                food_accent: c(244, 248, 255),
                extra: c(28, 38, 72),
            },
            outfit: OutfitKind::None,
        },
    ]
}

fn duck_specs() -> Vec<SkinSpec> {
    vec![
        SkinSpec {
            id: "sunny_yellow",
            name: "Sunny Duckling",
            species: SpeciesId::Duck,
            palette: Palette {
                outline: c(72, 48, 18),
                body: c(252, 218, 68),
                shade: c(226, 174, 34),
                highlight: c(255, 242, 148),
                belly: c(255, 248, 196),
                inner_ear: c(246, 138, 42),
                eye: c(36, 28, 22),
                blush: [252, 132, 118, 200],
                nose: c(246, 132, 34),
                food_main: c(218, 172, 108),
                food_accent: c(246, 224, 178),
                extra: c(246, 132, 34),
            },
            outfit: OutfitKind::None,
        },
        SkinSpec {
            id: "mallard_mint",
            name: "Pond Mallard",
            species: SpeciesId::Duck,
            palette: Palette {
                outline: c(28, 42, 34),
                body: c(242, 244, 240),
                shade: c(198, 204, 194),
                highlight: c(255, 255, 252),
                belly: c(252, 252, 248),
                inner_ear: c(48, 152, 104),
                eye: c(28, 34, 30),
                blush: BLUSH_PINK,
                nose: c(242, 172, 42),
                food_main: c(218, 172, 108),
                food_accent: c(246, 224, 178),
                extra: c(48, 152, 104),
            },
            outfit: OutfitKind::None,
        },
        SkinSpec {
            id: "peach_duck",
            name: "Peach Quack",
            species: SpeciesId::Duck,
            palette: Palette {
                outline: c(68, 38, 32),
                body: c(255, 202, 172),
                shade: c(232, 158, 124),
                highlight: c(255, 232, 214),
                belly: c(255, 242, 232),
                inner_ear: c(248, 126, 78),
                eye: c(48, 28, 26),
                blush: BLUSH_PINK,
                nose: c(244, 118, 68),
                food_main: c(218, 172, 108),
                food_accent: c(246, 224, 178),
                extra: c(244, 118, 68),
            },
            outfit: OutfitKind::BowTieSmall,
        },
    ]
}

fn parrot_specs() -> Vec<SkinSpec> {
    vec![SkinSpec {
        id: "emerald_parrot",
        name: "Emerald Parrot",
        species: SpeciesId::Parrot,
        palette: Palette {
            outline: c(28, 48, 32),
            body: c(116, 202, 76),
            shade: c(74, 152, 54),
            highlight: c(168, 232, 118),
            belly: c(242, 212, 92),
            inner_ear: c(232, 76, 68),
            eye: c(26, 28, 38),
            blush: BLUSH_PINK,
            nose: c(242, 134, 62),
            food_main: c(186, 132, 76),
            food_accent: c(242, 212, 134),
            extra: c(232, 76, 68),
        },
        outfit: OutfitKind::None,
    }]
}

fn bee_specs() -> Vec<SkinSpec> {
    vec![SkinSpec {
        id: "honey_bee",
        name: "Honey Bee",
        species: SpeciesId::Bee,
        palette: Palette {
            outline: c(42, 30, 22),
            body: c(252, 204, 68),
            shade: c(218, 152, 38),
            highlight: c(255, 234, 138),
            belly: c(255, 224, 108),
            inner_ear: c(196, 232, 248),
            eye: c(26, 22, 24),
            blush: BLUSH_PINK,
            nose: c(48, 36, 28),
            food_main: c(244, 118, 158),
            food_accent: c(78, 184, 88),
            extra: c(52, 42, 38),
        },
        outfit: OutfitKind::None,
    }]
}

fn all_specs() -> Vec<SkinSpec> {
    let mut specs = Vec::new();
    specs.extend(bunny_specs());
    specs.extend(cat_specs());
    specs.extend(dog_specs());
    specs.extend(fox_specs());
    specs.extend(frog_specs());
    specs.extend(duck_specs());
    specs.extend(parrot_specs());
    specs.extend(bee_specs());
    specs
}

pub fn generate_all_builtin_skins() -> Vec<(SkinManifest, RgbaImage, SpeciesId)> {
    all_specs()
        .into_iter()
        .map(|spec| {
            let manifest = SkinManifest {
                schema_version: SCHEMA_VERSION,
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                species: spec.species.slug(),
                author: "Pawsel Built-in".to_string(),
                sprite_sheet: "sprite_sheet.png".to_string(),
                frame_width: FRAME_SIZE,
                frame_height: FRAME_SIZE,
                animations: SkinManifest::default_animations(),
            };
            let sheet = render_sprite_sheet(&spec);
            (manifest, sheet, spec.species)
        })
        .collect()
}

pub fn export_builtin_assets(base_dir: &Path) -> Result<(), String> {
    let builtin_dir = base_dir.join("builtin");
    let branding_dir = base_dir.join("branding");
    fs::create_dir_all(&builtin_dir).map_err(|e| format!("Failed to create builtin dir: {e}"))?;
    fs::create_dir_all(&branding_dir).map_err(|e| format!("Failed to create branding dir: {e}"))?;

    for (manifest, sheet, _species) in generate_all_builtin_skins() {
        let dir = builtin_dir.join(&manifest.species).join(&manifest.id);
        fs::create_dir_all(&dir).map_err(|e| format!("Failed to create skin dir: {e}"))?;
        sheet
            .save(dir.join(&manifest.sprite_sheet))
            .map_err(|e| format!("Failed to save sprite sheet: {e}"))?;
        let json = serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("Failed to serialize manifest: {e}"))?;
        fs::write(dir.join("skin.json"), json)
            .map_err(|e| format!("Failed to write manifest: {e}"))?;
    }

    let icon_256 = generate_app_icon(256);
    icon_256
        .save(branding_dir.join("pawsel.png"))
        .map_err(|e| format!("Failed to save pawsel.png: {e}"))?;

    let ico_path = branding_dir.join("pawsel.ico");
    let ico_file =
        fs::File::create(&ico_path).map_err(|e| format!("Failed to create pawsel.ico: {e}"))?;
    let encoder = IcoEncoder::new(ico_file);
    let mut frames = Vec::new();
    for size in [16u32, 32, 48, 256] {
        let img = generate_app_icon(size);
        let frame = IcoFrame::as_png(img.as_raw(), size, size, ColorType::Rgba8.into())
            .map_err(|e| format!("Failed to encode ICO frame {size}: {e}"))?;
        frames.push(frame);
    }
    encoder
        .encode_images(&frames)
        .map_err(|e| format!("Failed to write pawsel.ico: {e}"))?;

    Ok(())
}

pub fn generate_app_icon(size: u32) -> RgbaImage {
    let mut canvas = RgbaImage::new(64, 64);

    // Cute rounded badge background
    for y in 0..64u32 {
        for x in 0..64u32 {
            let dx = (x as f32 - 31.5).abs();
            let dy = (y as f32 - 31.5).abs();
            let corner = (dx - 21.0).max(0.0).powi(2) + (dy - 21.0).max(0.0).powi(2);
            if dx <= 29.0 && dy <= 29.0 && corner <= 64.0 {
                let bg = if y < 32 {
                    Rgba([34, 48, 72, 255])
                } else {
                    Rgba([24, 34, 52, 255])
                };
                canvas.put_pixel(x, y, bg);
                if dx >= 27.0 || dy >= 27.0 || corner >= 42.0 {
                    canvas.put_pixel(x, y, Rgba([56, 189, 248, 255]));
                }
            }
        }
    }

    // Center the new Classic Pixel bunny inside the badge
    if let Ok(dyn_img) = image::load_from_memory(include_bytes!("../../assets/sprites/bunny.png")) {
        let bunny = image::imageops::resize(
            &dyn_img.to_rgba8(),
            50,
            50,
            image::imageops::FilterType::Nearest,
        );
        for y in 0..50u32 {
            for x in 0..50u32 {
                let p = *bunny.get_pixel(x, y);
                if p[3] > 0 {
                    canvas.put_pixel(x + 7, y + 6, p);
                }
            }
        }
    }

    image::imageops::resize(&canvas, size, size, image::imageops::FilterType::Nearest)
}

pub fn generate_accessory_overlay(acc: AccessoryId) -> RgbaImage {
    let mut img = RgbaImage::new(FRAME_SIZE, FRAME_SIZE);
    let dark = [32, 28, 38, 255];
    match acc {
        AccessoryId::None | AccessoryId::WizardHat => {}
        AccessoryId::Bowtie => {
            let red = [232, 62, 92, 255];
            let hi = [255, 118, 138, 255];
            fill_rect(&mut img, 12, 20, 3, 3, red);
            fill_rect(&mut img, 17, 20, 3, 3, red);
            fill_rect(&mut img, 15, 20, 2, 2, hi);
            outline_pixels(&mut img, dark);
        }
        AccessoryId::Glasses => {
            let glass = [122, 212, 252, 165];
            fill_rect(&mut img, 10, 14, 4, 3, glass);
            fill_rect(&mut img, 16, 14, 4, 3, glass);
            for x in 9..=20 {
                set_px(&mut img, x, 13, dark);
                set_px(&mut img, x, 17, dark);
            }
            for y in 13..=17 {
                set_px(&mut img, 9, y, dark);
                set_px(&mut img, 14, y, dark);
                set_px(&mut img, 15, y, dark);
                set_px(&mut img, 20, y, dark);
            }
        }
        AccessoryId::StrawHat => {
            let straw = [242, 204, 96, 255];
            let shade = [208, 162, 58, 255];
            let band = [226, 68, 72, 255];
            fill_rect(&mut img, 7, 10, 18, 2, straw);
            fill_rect(&mut img, 8, 11, 16, 1, shade);
            fill_rect(&mut img, 11, 7, 10, 3, straw);
            fill_rect(&mut img, 11, 9, 10, 1, band);
            outline_pixels(&mut img, dark);
        }
        AccessoryId::Crown => {
            let gold = [252, 208, 56, 255];
            let gem = [238, 62, 98, 255];
            let cyan = [56, 214, 248, 255];
            fill_rect(&mut img, 11, 7, 10, 3, gold);
            set_px(&mut img, 11, 5, gold);
            set_px(&mut img, 11, 6, gold);
            set_px(&mut img, 15, 4, gold);
            set_px(&mut img, 16, 4, gold);
            set_px(&mut img, 15, 5, gold);
            set_px(&mut img, 16, 5, gold);
            set_px(&mut img, 15, 6, gold);
            set_px(&mut img, 16, 6, gold);
            set_px(&mut img, 20, 5, gold);
            set_px(&mut img, 20, 6, gold);
            set_px(&mut img, 15, 8, gem);
            set_px(&mut img, 16, 8, cyan);
            outline_pixels(&mut img, dark);
        }
        AccessoryId::Backpack => {
            let bag = [196, 128, 62, 255];
            let flap = [158, 96, 42, 255];
            let strap = [242, 198, 86, 255];
            fill_rect(&mut img, 21, 19, 6, 7, bag);
            fill_rect(&mut img, 21, 19, 6, 3, flap);
            set_px(&mut img, 23, 21, strap);
            set_px(&mut img, 24, 21, strap);
            outline_pixels(&mut img, dark);
        }
    }
    img
}

fn render_sprite_sheet(spec: &SkinSpec) -> RgbaImage {
    let cols = 4u32;
    let rows = AnimationKind::ALL.len() as u32;
    let mut sheet = RgbaImage::new(cols * FRAME_SIZE, rows * FRAME_SIZE);

    for kind in AnimationKind::ALL {
        let frames = kind.default_frame_count();
        let row = kind.row_index();
        for f in 0..frames {
            let tile = render_frame(spec, kind, f);
            let ox = f * FRAME_SIZE;
            let oy = row * FRAME_SIZE;
            for y in 0..FRAME_SIZE {
                for x in 0..FRAME_SIZE {
                    sheet.put_pixel(ox + x, oy + y, *tile.get_pixel(x, y));
                }
            }
        }
    }

    sheet
}

fn render_frame(spec: &SkinSpec, kind: AnimationKind, frame: u32) -> RgbaImage {
    let mut img = RgbaImage::new(FRAME_SIZE, FRAME_SIZE);
    let p = spec.palette;

    let bob: i32 = match kind {
        AnimationKind::Idle => {
            if frame % 2 == 1 {
                1
            } else {
                0
            }
        }
        AnimationKind::Walk => match frame % 4 {
            1 | 3 => -1,
            _ => 0,
        },
        AnimationKind::Eat => {
            if frame % 2 == 1 {
                1
            } else {
                0
            }
        }
        AnimationKind::Sleep => 4,
        AnimationKind::Pet => {
            if frame % 2 == 1 {
                -1
            } else {
                0
            }
        }
        AnimationKind::Play => {
            if frame % 2 == 1 {
                -3
            } else {
                0
            }
        }
        AnimationKind::Drag => {
            if frame % 2 == 1 {
                1
            } else {
                0
            }
        }
        AnimationKind::Jump => {
            if frame % 2 == 1 {
                -4
            } else {
                -1
            }
        }
    };

    let stride: i32 = match kind {
        AnimationKind::Walk => match frame % 4 {
            0 => -1,
            1 => 0,
            2 => 1,
            _ => 0,
        },
        AnimationKind::Play => {
            if frame % 2 == 1 {
                2
            } else {
                -1
            }
        }
        _ => 0,
    };

    if kind == AnimationKind::Sleep {
        draw_sleeping(&mut img, spec, frame, bob);
        outline_pixels(&mut img, p.outline);
        return img;
    }

    // Soft tail behind body
    draw_tail(&mut img, spec, bob, stride);

    // Legs / feet
    let feet_y = if kind == AnimationKind::Drag {
        26 + (frame as i32 % 2)
    } else {
        26 + bob.min(1)
    };
    let foot_color = if spec.species == SpeciesId::Duck {
        p.nose
    } else if spec.species == SpeciesId::RedFox {
        p.extra
    } else {
        p.shade
    };
    fill_ellipse(&mut img, 12 + stride, feet_y, 2, 1, foot_color);
    fill_ellipse(&mut img, 19 - stride, feet_y, 2, 1, foot_color);

    // Torso
    let body_y = 22 + bob;
    fill_ellipse(&mut img, 16, body_y, 6, 4, p.body);
    fill_ellipse(&mut img, 16, body_y + 2, 5, 2, p.shade);
    fill_ellipse(&mut img, 15, body_y + 1, 4, 2, p.belly);
    if spec.outfit == OutfitKind::Tuxedo {
        fill_rect(&mut img, 13, body_y - 1, 5, 4, p.belly);
        set_px(&mut img, 15, body_y - 1, p.extra);
        set_px(&mut img, 14, body_y - 1, p.extra);
        set_px(&mut img, 16, body_y - 1, p.extra);
    }

    // Front paw / wing
    let paw_x = match spec.species {
        SpeciesId::Duck => 18,
        _ => 12 - stride.min(0),
    };
    if spec.species == SpeciesId::Duck {
        fill_ellipse(&mut img, paw_x, body_y, 3, 2, p.shade);
    } else {
        fill_ellipse(&mut img, paw_x, body_y + 1, 2, 1, p.highlight);
    }

    // Ears (species-specific)
    draw_ears(&mut img, spec, bob, frame);

    // Head
    let head_y = 14 + bob;
    let head_rx = if spec.species == SpeciesId::Frog {
        7
    } else {
        6
    };
    let head_ry = 5;
    fill_ellipse(&mut img, 15, head_y, head_rx, head_ry, p.body);
    fill_ellipse(&mut img, 14, head_y - 2, 4, 2, p.highlight);
    fill_ellipse(&mut img, 15, head_y + 3, 4, 1, p.shade);

    // Cheek markings for fox / shiba / frog
    if matches!(spec.species, SpeciesId::RedFox | SpeciesId::Dog) {
        fill_ellipse(&mut img, 11, head_y + 2, 2, 1, p.belly);
        fill_ellipse(&mut img, 19, head_y + 2, 2, 1, p.belly);
    } else if spec.species == SpeciesId::Frog {
        fill_ellipse(&mut img, 15, head_y + 2, 4, 2, p.belly);
    }

    // Cat tabby stripes
    if spec.species == SpeciesId::Cat {
        set_px(&mut img, 14, head_y - 4, p.extra);
        set_px(&mut img, 16, head_y - 4, p.extra);
        set_px(&mut img, 15, head_y - 3, p.extra);
        set_px(&mut img, 20, body_y - 1, p.extra);
        set_px(&mut img, 21, body_y, p.extra);
    }

    // Eyes & expression
    let eye_y = if spec.species == SpeciesId::Frog {
        head_y - 4
    } else {
        head_y
    };
    if kind == AnimationKind::Pet {
        // Happy ^ ^ eyes
        set_px(&mut img, 11, eye_y, p.eye);
        set_px(&mut img, 12, eye_y - 1, p.eye);
        set_px(&mut img, 13, eye_y, p.eye);

        set_px(&mut img, 17, eye_y, p.eye);
        set_px(&mut img, 18, eye_y - 1, p.eye);
        set_px(&mut img, 19, eye_y, p.eye);
    } else {
        // Cute big pixel eyes with sparkle
        fill_rect(&mut img, 11, eye_y, 2, 2, p.eye);
        fill_rect(&mut img, 17, eye_y, 2, 2, p.eye);
        set_px(&mut img, 11, eye_y, [255, 255, 255, 255]);
        set_px(&mut img, 17, eye_y, [255, 255, 255, 255]);
    }

    // Blush
    let blush_alpha = if kind == AnimationKind::Pet {
        [p.blush[0], p.blush[1], p.blush[2], 255]
    } else {
        p.blush
    };
    set_px_blend(&mut img, 10, eye_y + 2, blush_alpha);
    set_px_blend(&mut img, 11, eye_y + 2, blush_alpha);
    set_px_blend(&mut img, 18, eye_y + 2, blush_alpha);
    set_px_blend(&mut img, 19, eye_y + 2, blush_alpha);

    // Nose / beak
    if spec.species == SpeciesId::Duck {
        fill_rect(&mut img, 12, head_y + 1, 5, 2, p.nose);
    } else {
        set_px(&mut img, 14, head_y + 2, p.nose);
        set_px(&mut img, 15, head_y + 2, p.nose);
    }

    // Small smile when happy or eating
    if kind == AnimationKind::Pet || (kind == AnimationKind::Eat && frame % 2 == 1) {
        set_px(&mut img, 14, head_y + 3, p.outline);
        set_px(&mut img, 15, head_y + 3, p.outline);
    }

    // Built-in skin outfit
    match spec.outfit {
        OutfitKind::None | OutfitKind::Tuxedo => {}
        OutfitKind::BowTieSmall => {
            fill_rect(&mut img, 13, body_y - 3, 2, 2, p.extra);
            fill_rect(&mut img, 16, body_y - 3, 2, 2, p.extra);
            set_px(&mut img, 15, body_y - 2, p.highlight);
        }
        OutfitKind::CyberVisor => {
            fill_rect(&mut img, 10, head_y - 1, 10, 2, p.extra);
            set_px(&mut img, 12, head_y - 1, [255, 255, 255, 255]);
            set_px(&mut img, 17, head_y - 1, [255, 255, 255, 255]);
        }
        OutfitKind::WizardHat => {
            let hat = p.extra;
            let star = [252, 218, 72, 255];
            fill_rect(&mut img, 8, head_y - 5, 14, 2, hat);
            fill_rect(&mut img, 11, head_y - 8, 8, 3, hat);
            fill_rect(&mut img, 13, head_y - 11, 4, 3, hat);
            set_px(&mut img, 15, head_y - 12, hat);
            set_px(&mut img, 14, head_y - 7, star);
            set_px(&mut img, 15, head_y - 6, star);
        }
    }

    // Food item in Eat animation
    if kind == AnimationKind::Eat {
        draw_food(&mut img, spec, frame, body_y);
    }

    outline_pixels(&mut img, p.outline);
    img
}

fn draw_ears(img: &mut RgbaImage, spec: &SkinSpec, bob: i32, frame: u32) {
    let p = spec.palette;
    let wiggle = if frame % 2 == 1 { 1 } else { 0 };
    match spec.species {
        SpeciesId::Bunny | SpeciesId::Custom(_) => {
            // Tall bunny ears
            fill_ellipse(img, 12, 6 + bob, 2, 4, p.body);
            fill_ellipse(img, 18, 6 + bob + wiggle, 2, 4, p.body);
            fill_ellipse(img, 12, 7 + bob, 1, 3, p.inner_ear);
            fill_ellipse(img, 18, 7 + bob + wiggle, 1, 3, p.inner_ear);
        }
        SpeciesId::Cat => {
            // Pointy triangle ears
            for i in 0..4 {
                fill_rect(img, 10, 10 + bob - i, (4 - i).max(1), 1, p.body);
                fill_rect(img, 17 + i, 10 + bob - i, (4 - i).max(1), 1, p.body);
            }
            set_px(img, 11, 9 + bob, p.inner_ear);
            set_px(img, 18, 9 + bob, p.inner_ear);
        }
        SpeciesId::Dog => {
            // Cute floppy ears
            fill_ellipse(img, 9, 13 + bob + wiggle, 2, 3, p.shade);
            fill_ellipse(img, 21, 13 + bob, 2, 3, p.shade);
        }
        SpeciesId::RedFox => {
            // Large pointed fox ears
            for i in 0..5 {
                fill_rect(img, 9, 10 + bob - i, (5 - i).max(1), 1, p.body);
                fill_rect(img, 17 + i, 10 + bob - i, (5 - i).max(1), 1, p.body);
            }
            set_px(img, 10, 9 + bob, p.inner_ear);
            set_px(img, 19, 9 + bob, p.inner_ear);
        }
        SpeciesId::Frog => {
            // Frog eye bumps
            fill_ellipse(img, 12, 9 + bob, 2, 2, p.body);
            fill_ellipse(img, 18, 9 + bob, 2, 2, p.body);
        }
        SpeciesId::Duck => {
            // Little head tuft
            set_px(img, 14, 8 + bob, p.highlight);
            set_px(img, 15, 7 + bob, p.highlight);
            set_px(img, 16, 8 + bob, p.highlight);
        }
        SpeciesId::Parrot => {
            // Colorful crest feathers + folded wing accent
            set_px(img, 14, 8 + bob, p.highlight);
            set_px(img, 15, 7 + bob, p.inner_ear);
            set_px(img, 16, 8 + bob, p.highlight);
            fill_ellipse(img, 20, 19 + bob, 3, 2, p.extra);
        }
        SpeciesId::Bee => {
            // Cute antennae + translucent wings
            set_px(img, 12, 8 + bob, p.outline);
            set_px(img, 11, 7 + bob, p.outline);
            set_px(img, 18, 8 + bob, p.outline);
            set_px(img, 19, 7 + bob, p.outline);
            fill_ellipse(img, 11, 16 + bob - wiggle, 3, 2, p.inner_ear);
            fill_ellipse(img, 21, 16 + bob + wiggle, 3, 2, p.inner_ear);
        }
    }
}

fn draw_tail(img: &mut RgbaImage, spec: &SkinSpec, bob: i32, stride: i32) {
    let p = spec.palette;
    match spec.species {
        SpeciesId::Bunny | SpeciesId::Custom(_) => {
            fill_ellipse(img, 23, 22 + bob, 2, 2, p.highlight);
        }
        SpeciesId::Cat => {
            fill_rect(img, 22, 18 + bob, 2, 5, p.body);
            fill_rect(img, 23, 15 + bob + stride, 2, 3, p.highlight);
        }
        SpeciesId::Dog => {
            fill_rect(img, 22, 19 + bob, 3, 2, p.body);
            set_px(img, 24, 17 + bob + stride, p.belly);
        }
        SpeciesId::RedFox => {
            fill_ellipse(img, 24, 21 + bob, 4, 3, p.body);
            fill_ellipse(img, 26, 20 + bob, 2, 2, p.belly);
        }
        SpeciesId::Parrot => {
            fill_rect(img, 22, 20 + bob, 4, 2, p.shade);
            set_px(img, 25, 21 + bob, p.inner_ear);
        }
        SpeciesId::Bee => {
            fill_rect(img, 14, 19 + bob, 8, 2, p.extra);
            fill_rect(img, 15, 22 + bob, 7, 1, p.extra);
            set_px(img, 24, 20 + bob, p.outline);
        }
        SpeciesId::Frog | SpeciesId::Duck => {}
    }
}

fn draw_sleeping(img: &mut RgbaImage, spec: &SkinSpec, frame: u32, bob: i32) {
    let p = spec.palette;
    let breath = if frame % 2 == 1 { 1 } else { 0 };
    // Curled loaf body
    fill_ellipse(img, 16, 20 + bob - breath, 8, 5, p.body);
    fill_ellipse(img, 16, 22 + bob, 7, 3, p.shade);
    fill_ellipse(img, 14, 18 + bob - breath, 4, 2, p.highlight);
    // Tucked head
    fill_ellipse(img, 12, 19 + bob - breath, 5, 4, p.body);
    // Closed eyes (- -)
    set_px(img, 10, 19 + bob - breath, p.eye);
    set_px(img, 11, 19 + bob - breath, p.eye);
    set_px(img, 14, 19 + bob - breath, p.eye);
    set_px(img, 15, 19 + bob - breath, p.eye);
    // Cute ears folded
    if matches!(
        spec.species,
        SpeciesId::Bunny | SpeciesId::Cat | SpeciesId::RedFox | SpeciesId::Custom(_)
    ) {
        fill_ellipse(img, 11, 14 + bob - breath, 2, 2, p.body);
        fill_ellipse(img, 16, 15 + bob - breath, 2, 1, p.inner_ear);
    }
}

fn draw_food(img: &mut RgbaImage, spec: &SkinSpec, frame: u32, body_y: i32) {
    let p = spec.palette;
    let nib = if frame % 2 == 1 { 1 } else { 0 };
    match spec.species {
        SpeciesId::Bunny | SpeciesId::Custom(_) => {
            // Carrot
            fill_rect(img, 5, body_y - 1 + nib, 5, 2, p.food_main);
            set_px(img, 4, body_y + nib, p.food_main);
            set_px(img, 10, body_y - 2 + nib, p.food_accent);
            set_px(img, 10, body_y - 1 + nib, p.food_accent);
        }
        SpeciesId::Cat => {
            // Fish
            fill_ellipse(img, 7, body_y + nib, 3, 2, p.food_main);
            set_px(img, 4, body_y - 1 + nib, p.food_main);
            set_px(img, 4, body_y + 1 + nib, p.food_main);
            set_px(img, 9, body_y - 1 + nib, p.outline);
        }
        SpeciesId::Dog => {
            // Bone
            fill_rect(img, 5, body_y + nib, 5, 2, p.food_main);
            set_px(img, 4, body_y - 1 + nib, p.food_main);
            set_px(img, 4, body_y + 2 + nib, p.food_main);
            set_px(img, 10, body_y - 1 + nib, p.food_main);
            set_px(img, 10, body_y + 2 + nib, p.food_main);
        }
        SpeciesId::RedFox => {
            // Berry
            fill_ellipse(img, 7, body_y + nib, 2, 2, p.food_main);
            set_px(img, 7, body_y - 2 + nib, p.food_accent);
        }
        SpeciesId::Frog => {
            // Bug
            fill_ellipse(img, 6, body_y - 1 + nib, 1, 1, p.food_main);
            set_px(img, 5, body_y - 2 + nib, p.food_accent);
            set_px(img, 7, body_y - 2 + nib, p.food_accent);
        }
        SpeciesId::Duck => {
            // Bread crumb
            fill_rect(img, 5, body_y + nib, 4, 3, p.food_main);
            fill_rect(img, 6, body_y + 1 + nib, 2, 1, p.food_accent);
        }
        SpeciesId::Parrot => {
            // Seed / nut
            fill_ellipse(img, 6, body_y + nib, 2, 2, p.food_main);
            set_px(img, 6, body_y + nib, p.food_accent);
        }
        SpeciesId::Bee => {
            // Pink flower
            fill_ellipse(img, 6, body_y - 1 + nib, 2, 2, p.food_main);
            set_px(img, 6, body_y + 1 + nib, p.food_accent);
            set_px(img, 6, body_y + 2 + nib, p.food_accent);
        }
    }
}

fn set_px(img: &mut RgbaImage, x: i32, y: i32, col: [u8; 4]) {
    if x >= 0 && y >= 0 && x < img.width() as i32 && y < img.height() as i32 {
        img.put_pixel(x as u32, y as u32, Rgba(col));
    }
}

fn set_px_blend(img: &mut RgbaImage, x: i32, y: i32, col: [u8; 4]) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let dst = *img.get_pixel(x as u32, y as u32);
    let sa = col[3] as f32 / 255.0;
    let out = [
        (col[0] as f32 * sa + dst[0] as f32 * (1.0 - sa)) as u8,
        (col[1] as f32 * sa + dst[1] as f32 * (1.0 - sa)) as u8,
        (col[2] as f32 * sa + dst[2] as f32 * (1.0 - sa)) as u8,
        255,
    ];
    img.put_pixel(x as u32, y as u32, Rgba(out));
}

fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, col: [u8; 4]) {
    for dy in 0..h {
        for dx in 0..w {
            set_px(img, x + dx, y + dy, col);
        }
    }
}

fn fill_ellipse(img: &mut RgbaImage, cx: i32, cy: i32, rx: i32, ry: i32, col: [u8; 4]) {
    let rx_f = rx.max(1) as f32;
    let ry_f = ry.max(1) as f32;
    for y in (cy - ry)..=(cy + ry) {
        for x in (cx - rx)..=(cx + rx) {
            let nx = (x - cx) as f32 / rx_f;
            let ny = (y - cy) as f32 / ry_f;
            if nx * nx + ny * ny <= 1.05 {
                set_px(img, x, y, col);
            }
        }
    }
}

fn outline_pixels(img: &mut RgbaImage, outline: [u8; 4]) {
    let w = img.width() as i32;
    let h = img.height() as i32;
    let snapshot = img.clone();
    for y in 0..h {
        for x in 0..w {
            if snapshot.get_pixel(x as u32, y as u32)[3] > 0 {
                continue;
            }
            let touches =
                [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                    .iter()
                    .any(|&(nx, ny)| {
                        nx >= 0
                            && ny >= 0
                            && nx < w
                            && ny < h
                            && snapshot.get_pixel(nx as u32, ny as u32)[3] > 200
                    });
            if touches {
                img.put_pixel(x as u32, y as u32, Rgba(outline));
            }
        }
    }
}
