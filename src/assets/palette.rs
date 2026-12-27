//! Pixel-art-aware programmatic palette swapper for Pawsel's 6x4 (256x384) multi-frame sheets.
//!
//! For each 64x64 frame independently, we run an 8-connected BFS to identify the largest
//! opaque component (the pet body). Floating FX pixels outside that component (Zzz bubbles,
//! hearts, Frog's fly, Duck's bread crumbs, motion lines) are NEVER modified. Held food props
//! and facial blush/tongue pixels inside the body component are also protected.

use std::collections::VecDeque;

use image::{Rgba, RgbaImage};

use super::SpeciesId;

const TILE: u32 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteSkin {
    // Bunny (6)
    BunnyStrawberryPink,
    BunnyTuxedoBlack,
    BunnyCyber,
    BunnyGoldenCaramel,
    BunnyMintPistachio,
    BunnyGalaxyCosmos,

    // Cat (5 palette + 1 raw cat_tortoiseshell = 6)
    CatSiamese,
    CatCalico,
    CatBlackPanther,
    CatBritishBlue,
    CatGingerTiger,

    // Dog (6)
    DogDalmatian,
    DogShibaInu,
    DogSiberianHusky,
    DogBlackAndTan,
    DogChocolateLab,
    DogFawnPug,

    // RedFox (6)
    FoxArctic,
    FoxSilver,
    FoxFennec,
    FoxCross,
    FoxShadow,
    FoxAutumnGold,

    // Frog (6)
    FrogPoisonDart,
    FrogGoldenPoison,
    FrogAlbinoStrawberry,
    FrogToad,
    FrogCyber,
    FrogBullfrog,

    // Duck (6)
    DuckMallard,
    DuckRubberDucky,
    DuckMandarin,
    DuckCayugaBlack,
    DuckChocolate,
    DuckSwanCygnet,

    // Parrot (6)
    ParrotScarletMacaw,
    ParrotBlueGoldMacaw,
    ParrotCockatiel,
    ParrotWhiteCockatoo,
    ParrotAfricanGrey,
    ParrotCyber,

    // Bee (6)
    BeeBumblebee,
    BeeSakura,
    BeeMint,
    BeeRoyalQueen,
    BeeShadowWasp,
    BeeCyber,
}

pub struct PaletteSkinSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub species: SpeciesId,
    pub walk_fps: f32,
    pub recipe: PaletteSkin,
}

pub fn all_palette_skins() -> Vec<PaletteSkinSpec> {
    vec![
        // Bunny (6)
        PaletteSkinSpec {
            id: "strawberry_pink",
            name: "Strawberry Pink",
            species: SpeciesId::Bunny,
            walk_fps: 9.0,
            recipe: PaletteSkin::BunnyStrawberryPink,
        },
        PaletteSkinSpec {
            id: "tuxedo_black",
            name: "Tuxedo Black",
            species: SpeciesId::Bunny,
            walk_fps: 9.0,
            recipe: PaletteSkin::BunnyTuxedoBlack,
        },
        PaletteSkinSpec {
            id: "cyber_bunny",
            name: "Cyber Bunny",
            species: SpeciesId::Bunny,
            walk_fps: 9.0,
            recipe: PaletteSkin::BunnyCyber,
        },
        PaletteSkinSpec {
            id: "golden_caramel",
            name: "Golden Caramel",
            species: SpeciesId::Bunny,
            walk_fps: 9.0,
            recipe: PaletteSkin::BunnyGoldenCaramel,
        },
        PaletteSkinSpec {
            id: "mint_pistachio",
            name: "Mint Pistachio",
            species: SpeciesId::Bunny,
            walk_fps: 9.0,
            recipe: PaletteSkin::BunnyMintPistachio,
        },
        PaletteSkinSpec {
            id: "galaxy_cosmos",
            name: "Galaxy / Cosmos",
            species: SpeciesId::Bunny,
            walk_fps: 9.0,
            recipe: PaletteSkin::BunnyGalaxyCosmos,
        },
        // Cat (5 palette; 6th is cat_tortoiseshell from raw sheet)
        PaletteSkinSpec {
            id: "cat_siamese",
            name: "Siamese",
            species: SpeciesId::Cat,
            walk_fps: 9.0,
            recipe: PaletteSkin::CatSiamese,
        },
        PaletteSkinSpec {
            id: "cat_calico",
            name: "Calico",
            species: SpeciesId::Cat,
            walk_fps: 9.0,
            recipe: PaletteSkin::CatCalico,
        },
        PaletteSkinSpec {
            id: "cat_black_panther",
            name: "Black Panther",
            species: SpeciesId::Cat,
            walk_fps: 9.0,
            recipe: PaletteSkin::CatBlackPanther,
        },
        PaletteSkinSpec {
            id: "cat_british_blue",
            name: "British Blue",
            species: SpeciesId::Cat,
            walk_fps: 9.0,
            recipe: PaletteSkin::CatBritishBlue,
        },
        PaletteSkinSpec {
            id: "cat_ginger_tiger",
            name: "Ginger Tiger",
            species: SpeciesId::Cat,
            walk_fps: 9.0,
            recipe: PaletteSkin::CatGingerTiger,
        },
        // Dog (6)
        PaletteSkinSpec {
            id: "dog_dalmatian",
            name: "Dalmatian",
            species: SpeciesId::Dog,
            walk_fps: 9.0,
            recipe: PaletteSkin::DogDalmatian,
        },
        PaletteSkinSpec {
            id: "dog_shiba_inu",
            name: "Shiba Inu",
            species: SpeciesId::Dog,
            walk_fps: 9.0,
            recipe: PaletteSkin::DogShibaInu,
        },
        PaletteSkinSpec {
            id: "dog_siberian_husky",
            name: "Siberian Husky",
            species: SpeciesId::Dog,
            walk_fps: 9.0,
            recipe: PaletteSkin::DogSiberianHusky,
        },
        PaletteSkinSpec {
            id: "dog_black_and_tan",
            name: "Black & Tan",
            species: SpeciesId::Dog,
            walk_fps: 9.0,
            recipe: PaletteSkin::DogBlackAndTan,
        },
        PaletteSkinSpec {
            id: "dog_chocolate_lab",
            name: "Chocolate Lab",
            species: SpeciesId::Dog,
            walk_fps: 9.0,
            recipe: PaletteSkin::DogChocolateLab,
        },
        PaletteSkinSpec {
            id: "dog_fawn_pug",
            name: "Fawn / Pug",
            species: SpeciesId::Dog,
            walk_fps: 9.0,
            recipe: PaletteSkin::DogFawnPug,
        },
        // RedFox (6)
        PaletteSkinSpec {
            id: "fox_arctic",
            name: "Arctic Fox",
            species: SpeciesId::RedFox,
            walk_fps: 9.0,
            recipe: PaletteSkin::FoxArctic,
        },
        PaletteSkinSpec {
            id: "fox_silver",
            name: "Silver Fox",
            species: SpeciesId::RedFox,
            walk_fps: 9.0,
            recipe: PaletteSkin::FoxSilver,
        },
        PaletteSkinSpec {
            id: "fox_fennec",
            name: "Fennec Fox",
            species: SpeciesId::RedFox,
            walk_fps: 9.0,
            recipe: PaletteSkin::FoxFennec,
        },
        PaletteSkinSpec {
            id: "fox_cross",
            name: "Cross Fox",
            species: SpeciesId::RedFox,
            walk_fps: 9.0,
            recipe: PaletteSkin::FoxCross,
        },
        PaletteSkinSpec {
            id: "fox_shadow",
            name: "Shadow Fox",
            species: SpeciesId::RedFox,
            walk_fps: 9.0,
            recipe: PaletteSkin::FoxShadow,
        },
        PaletteSkinSpec {
            id: "fox_autumn_gold",
            name: "Autumn Fox",
            species: SpeciesId::RedFox,
            walk_fps: 9.0,
            recipe: PaletteSkin::FoxAutumnGold,
        },
        // Frog (6)
        PaletteSkinSpec {
            id: "frog_poison_dart",
            name: "Poison Dart",
            species: SpeciesId::Frog,
            walk_fps: 8.0,
            recipe: PaletteSkin::FrogPoisonDart,
        },
        PaletteSkinSpec {
            id: "frog_golden_poison",
            name: "Golden Poison",
            species: SpeciesId::Frog,
            walk_fps: 8.0,
            recipe: PaletteSkin::FrogGoldenPoison,
        },
        PaletteSkinSpec {
            id: "frog_albino_strawberry",
            name: "Albino / Strawberry",
            species: SpeciesId::Frog,
            walk_fps: 8.0,
            recipe: PaletteSkin::FrogAlbinoStrawberry,
        },
        PaletteSkinSpec {
            id: "frog_toad",
            name: "Toad",
            species: SpeciesId::Frog,
            walk_fps: 8.0,
            recipe: PaletteSkin::FrogToad,
        },
        PaletteSkinSpec {
            id: "frog_cyber",
            name: "Cyber Frog",
            species: SpeciesId::Frog,
            walk_fps: 8.0,
            recipe: PaletteSkin::FrogCyber,
        },
        PaletteSkinSpec {
            id: "frog_bullfrog",
            name: "Bullfrog",
            species: SpeciesId::Frog,
            walk_fps: 8.0,
            recipe: PaletteSkin::FrogBullfrog,
        },
        // Duck (6)
        PaletteSkinSpec {
            id: "duck_mallard",
            name: "Mallard",
            species: SpeciesId::Duck,
            walk_fps: 9.0,
            recipe: PaletteSkin::DuckMallard,
        },
        PaletteSkinSpec {
            id: "duck_rubber_ducky",
            name: "Rubber Ducky",
            species: SpeciesId::Duck,
            walk_fps: 9.0,
            recipe: PaletteSkin::DuckRubberDucky,
        },
        PaletteSkinSpec {
            id: "duck_mandarin",
            name: "Mandarin Duck",
            species: SpeciesId::Duck,
            walk_fps: 9.0,
            recipe: PaletteSkin::DuckMandarin,
        },
        PaletteSkinSpec {
            id: "duck_cayuga_black",
            name: "Cayuga / Black Duck",
            species: SpeciesId::Duck,
            walk_fps: 9.0,
            recipe: PaletteSkin::DuckCayugaBlack,
        },
        PaletteSkinSpec {
            id: "duck_chocolate",
            name: "Chocolate Duck",
            species: SpeciesId::Duck,
            walk_fps: 9.0,
            recipe: PaletteSkin::DuckChocolate,
        },
        PaletteSkinSpec {
            id: "duck_swan_cygnet",
            name: "Swan / Cygnet",
            species: SpeciesId::Duck,
            walk_fps: 9.0,
            recipe: PaletteSkin::DuckSwanCygnet,
        },
        // Parrot (6)
        PaletteSkinSpec {
            id: "parrot_scarlet_macaw",
            name: "Scarlet Macaw",
            species: SpeciesId::Parrot,
            walk_fps: 9.0,
            recipe: PaletteSkin::ParrotScarletMacaw,
        },
        PaletteSkinSpec {
            id: "parrot_blue_gold_macaw",
            name: "Blue & Gold Macaw",
            species: SpeciesId::Parrot,
            walk_fps: 9.0,
            recipe: PaletteSkin::ParrotBlueGoldMacaw,
        },
        PaletteSkinSpec {
            id: "parrot_cockatiel",
            name: "Cockatiel",
            species: SpeciesId::Parrot,
            walk_fps: 9.0,
            recipe: PaletteSkin::ParrotCockatiel,
        },
        PaletteSkinSpec {
            id: "parrot_white_cockatoo",
            name: "White Cockatoo",
            species: SpeciesId::Parrot,
            walk_fps: 9.0,
            recipe: PaletteSkin::ParrotWhiteCockatoo,
        },
        PaletteSkinSpec {
            id: "parrot_african_grey",
            name: "African Grey",
            species: SpeciesId::Parrot,
            walk_fps: 9.0,
            recipe: PaletteSkin::ParrotAfricanGrey,
        },
        PaletteSkinSpec {
            id: "parrot_cyber",
            name: "Cyber Parrot",
            species: SpeciesId::Parrot,
            walk_fps: 9.0,
            recipe: PaletteSkin::ParrotCyber,
        },
        // Bee (6)
        PaletteSkinSpec {
            id: "bee_bumblebee",
            name: "Bumblebee",
            species: SpeciesId::Bee,
            walk_fps: 10.0,
            recipe: PaletteSkin::BeeBumblebee,
        },
        PaletteSkinSpec {
            id: "bee_sakura",
            name: "Sakura Bee",
            species: SpeciesId::Bee,
            walk_fps: 10.0,
            recipe: PaletteSkin::BeeSakura,
        },
        PaletteSkinSpec {
            id: "bee_mint",
            name: "Mint Bee",
            species: SpeciesId::Bee,
            walk_fps: 10.0,
            recipe: PaletteSkin::BeeMint,
        },
        PaletteSkinSpec {
            id: "bee_royal_queen",
            name: "Royal Queen",
            species: SpeciesId::Bee,
            walk_fps: 10.0,
            recipe: PaletteSkin::BeeRoyalQueen,
        },
        PaletteSkinSpec {
            id: "bee_shadow_wasp",
            name: "Shadow Wasp",
            species: SpeciesId::Bee,
            walk_fps: 10.0,
            recipe: PaletteSkin::BeeShadowWasp,
        },
        PaletteSkinSpec {
            id: "bee_cyber",
            name: "Cyber Bee",
            species: SpeciesId::Bee,
            walk_fps: 10.0,
            recipe: PaletteSkin::BeeCyber,
        },
    ]
}

#[derive(Clone, Copy)]
struct Ramp {
    outline: [u8; 3],
    sh: [u8; 3],
    mid: [u8; 3],
    hi: [u8; 3],
}

impl Ramp {
    const fn new(outline: [u8; 3], sh: [u8; 3], mid: [u8; 3], hi: [u8; 3]) -> Self {
        Self {
            outline,
            sh,
            mid,
            hi,
        }
    }

    fn sample(self, t: f32) -> [u8; 3] {
        let t = t.clamp(0.0, 1.0);
        if t < 0.55 {
            lerp_rgb(self.sh, self.mid, t / 0.55)
        } else {
            lerp_rgb(self.mid, self.hi, (t - 0.55) / 0.45)
        }
    }
}

fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * t).round() as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * t).round() as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * t).round() as u8,
    ]
}

fn blend_outline(orig: [u8; 3], target: [u8; 3], lum: f32, max_lum: f32) -> [u8; 3] {
    let f = (lum / max_lum.max(1.0)).clamp(0.22, 1.0);
    [
        (target[0] as f32 * f + orig[0] as f32 * (1.0 - f) * 0.45)
            .round()
            .clamp(0.0, 255.0) as u8,
        (target[1] as f32 * f + orig[1] as f32 * (1.0 - f) * 0.45)
            .round()
            .clamp(0.0, 255.0) as u8,
        (target[2] as f32 * f + orig[2] as f32 * (1.0 - f) * 0.45)
            .round()
            .clamp(0.0, 255.0) as u8,
    ]
}

fn luma(rgb: [u8; 3]) -> f32 {
    0.299 * rgb[0] as f32 + 0.587 * rgb[1] as f32 + 0.114 * rgb[2] as f32
}

/// Deterministic integer hash for crisp pixel-art spots/stars/stripes that stay locked to body.
fn px_hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32)
        .wrapping_mul(374_761_393)
        .wrapping_add((y as u32).wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(2_246_822_519));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

/// Smooth-ish organic blob mask evaluated in normalized body space (so patterns track across frames).
fn spot_mask(rx: f32, ry: f32, centers: &[(f32, f32, f32)]) -> bool {
    centers.iter().any(|&(cx, cy, rad)| {
        let dx = rx - cx;
        let dy = ry - cy;
        dx * dx + dy * dy <= rad * rad
    })
}

struct BodyComponent {
    mask: [bool; (TILE * TILE) as usize],
    bx0: u32,
    by0: u32,
    bx1: u32,
    by1: u32,
}

fn find_largest_component(base: &RgbaImage, ox: u32, oy: u32) -> BodyComponent {
    let mut comp = [0i32; (TILE * TILE) as usize];
    let mut q = VecDeque::new();
    let mut cur_id = 0i32;
    let mut best_id = 0i32;
    let mut best_count = 0usize;

    for y in 0..TILE {
        for x in 0..TILE {
            let idx = (y * TILE + x) as usize;
            if comp[idx] != 0 || base.get_pixel(ox + x, oy + y)[3] == 0 {
                continue;
            }
            cur_id += 1;
            comp[idx] = cur_id;
            q.clear();
            q.push_back((x, y));
            let mut count = 0usize;
            while let Some((cx, cy)) = q.pop_front() {
                count += 1;
                let y0 = cy.saturating_sub(1);
                let y1 = (cy + 1).min(TILE - 1);
                let x0 = cx.saturating_sub(1);
                let x1 = (cx + 1).min(TILE - 1);
                for ny in y0..=y1 {
                    for nx in x0..=x1 {
                        let nidx = (ny * TILE + nx) as usize;
                        if comp[nidx] == 0 && base.get_pixel(ox + nx, oy + ny)[3] > 0 {
                            comp[nidx] = cur_id;
                            q.push_back((nx, ny));
                        }
                    }
                }
            }
            if count > best_count {
                best_count = count;
                best_id = cur_id;
            }
        }
    }

    let mut mask = [false; (TILE * TILE) as usize];
    let mut bx0 = TILE;
    let mut by0 = TILE;
    let mut bx1 = 0u32;
    let mut by1 = 0u32;
    for y in 0..TILE {
        for x in 0..TILE {
            let idx = (y * TILE + x) as usize;
            if comp[idx] == best_id && best_id != 0 {
                mask[idx] = true;
                bx0 = bx0.min(x);
                by0 = by0.min(y);
                bx1 = bx1.max(x);
                by1 = by1.max(y);
            }
        }
    }
    if bx1 < bx0 {
        bx0 = 0;
        by0 = 0;
        bx1 = TILE - 1;
        by1 = TILE - 1;
    }
    BodyComponent {
        mask,
        bx0,
        by0,
        bx1,
        by1,
    }
}

fn is_edge_of_body(body: &BodyComponent, x: u32, y: u32) -> bool {
    let left = x == 0 || !body.mask[(y * TILE + (x - 1)) as usize];
    let right = x + 1 >= TILE || !body.mask[(y * TILE + (x + 1)) as usize];
    let up = y == 0 || !body.mask[((y - 1) * TILE + x) as usize];
    let down = y + 1 >= TILE || !body.mask[((y + 1) * TILE + x) as usize];
    left || right || up || down
}

/// Apply a programmatic palette/pattern recipe to a base 256x384 sprite sheet.
pub fn apply_palette_skin(base: &RgbaImage, recipe: PaletteSkin) -> RgbaImage {
    let mut out = base.clone();
    let cols = base.width() / TILE;
    let rows = base.height() / TILE;

    for row in 0..rows {
        for col in 0..cols {
            let ox = col * TILE;
            let oy = row * TILE;
            let body = find_largest_component(base, ox, oy);
            let bw = (body.bx1 - body.bx0 + 1).max(1) as f32;
            let bh = (body.by1 - body.by0 + 1).max(1) as f32;

            for y in 0..TILE {
                for x in 0..TILE {
                    if !body.mask[(y * TILE + x) as usize] {
                        continue;
                    }
                    let px = *base.get_pixel(ox + x, oy + y);
                    let rgb = [px[0], px[1], px[2]];
                    let rx = (x.saturating_sub(body.bx0) as f32) / bw;
                    let ry = (y.saturating_sub(body.by0) as f32) / bh;
                    let on_edge = is_edge_of_body(&body, x, y);

                    let new_rgb =
                        remap_pixel(recipe, rgb, row, rx, ry, x as i32, y as i32, on_edge);
                    out.put_pixel(
                        ox + x,
                        oy + y,
                        Rgba([new_rgb[0], new_rgb[1], new_rgb[2], px[3]]),
                    );
                }
            }
        }
    }

    out
}

#[allow(clippy::too_many_arguments)]
fn remap_pixel(
    recipe: PaletteSkin,
    rgb: [u8; 3],
    row: u32,
    rx: f32,
    ry: f32,
    px: i32,
    py: i32,
    on_edge: bool,
) -> [u8; 3] {
    match recipe {
        PaletteSkin::BunnyStrawberryPink
        | PaletteSkin::BunnyTuxedoBlack
        | PaletteSkin::BunnyCyber
        | PaletteSkin::BunnyGoldenCaramel
        | PaletteSkin::BunnyMintPistachio
        | PaletteSkin::BunnyGalaxyCosmos => remap_bunny(recipe, rgb, row, rx, ry, px, py, on_edge),

        PaletteSkin::CatSiamese
        | PaletteSkin::CatCalico
        | PaletteSkin::CatBlackPanther
        | PaletteSkin::CatBritishBlue
        | PaletteSkin::CatGingerTiger => remap_cat(recipe, rgb, row, rx, ry, px, py),

        PaletteSkin::DogDalmatian
        | PaletteSkin::DogShibaInu
        | PaletteSkin::DogSiberianHusky
        | PaletteSkin::DogBlackAndTan
        | PaletteSkin::DogChocolateLab
        | PaletteSkin::DogFawnPug => remap_dog(recipe, rgb, row, rx, ry),

        PaletteSkin::FoxArctic
        | PaletteSkin::FoxSilver
        | PaletteSkin::FoxFennec
        | PaletteSkin::FoxCross
        | PaletteSkin::FoxShadow
        | PaletteSkin::FoxAutumnGold => remap_fox(recipe, rgb, row, rx, ry),

        PaletteSkin::FrogPoisonDart
        | PaletteSkin::FrogGoldenPoison
        | PaletteSkin::FrogAlbinoStrawberry
        | PaletteSkin::FrogToad
        | PaletteSkin::FrogCyber
        | PaletteSkin::FrogBullfrog => remap_frog(recipe, rgb, row, rx, ry, px, py, on_edge),

        PaletteSkin::DuckMallard
        | PaletteSkin::DuckRubberDucky
        | PaletteSkin::DuckMandarin
        | PaletteSkin::DuckCayugaBlack
        | PaletteSkin::DuckChocolate
        | PaletteSkin::DuckSwanCygnet => remap_duck(recipe, rgb, row, rx, ry),

        PaletteSkin::ParrotScarletMacaw
        | PaletteSkin::ParrotBlueGoldMacaw
        | PaletteSkin::ParrotCockatiel
        | PaletteSkin::ParrotWhiteCockatoo
        | PaletteSkin::ParrotAfricanGrey
        | PaletteSkin::ParrotCyber => remap_parrot(recipe, rgb, row, rx, ry, px, py, on_edge),

        PaletteSkin::BeeBumblebee
        | PaletteSkin::BeeSakura
        | PaletteSkin::BeeMint
        | PaletteSkin::BeeRoyalQueen
        | PaletteSkin::BeeShadowWasp
        | PaletteSkin::BeeCyber => remap_bee(recipe, rgb, row, rx, ry, px, py, on_edge),
    }
}

#[allow(clippy::too_many_arguments)]
fn remap_bunny(
    recipe: PaletteSkin,
    rgb: [u8; 3],
    row: u32,
    rx: f32,
    ry: f32,
    px: i32,
    py: i32,
    on_edge: bool,
) -> [u8; 3] {
    let [r, g, b] = [rgb[0] as i32, rgb[1] as i32, rgb[2] as i32];
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    let sat = max_c - min_c;
    let lum = luma(rgb);

    // Protect pink inner ears/blush/hearts and orange/green carrot
    let is_warm_or_green = (r - g) > 22 || (g - r) > 18 || (r - b) > 28;
    if is_warm_or_green || sat > 62 {
        return rgb;
    }

    let is_outline = lum < 85.0;
    let t = ((lum - 110.0) / 145.0).clamp(0.0, 1.0);

    match recipe {
        PaletteSkin::BunnyStrawberryPink => {
            let ramp = Ramp::new(
                [72, 34, 52],
                [204, 124, 152],
                [250, 186, 206],
                [255, 226, 238],
            );
            if is_outline {
                blend_outline(rgb, ramp.outline, lum, 85.0)
            } else {
                ramp.sample(t)
            }
        }
        PaletteSkin::BunnyTuxedoBlack => {
            // Keep front muzzle / chest / belly / lower paws crisp tuxedo white
            let tuxedo_white =
                row != 4 && ((rx < 0.34 && ry > 0.42 && ry < 0.90) || (rx < 0.46 && ry > 0.72));
            if tuxedo_white && !is_outline {
                return rgb;
            }
            let ramp = Ramp::new([16, 18, 26], [30, 32, 44], [58, 62, 76], [94, 98, 118]);
            if is_outline {
                blend_outline(rgb, ramp.outline, lum, 85.0)
            } else {
                ramp.sample(t)
            }
        }
        PaletteSkin::BunnyCyber => {
            let ramp = Ramp::new([12, 18, 38], [22, 26, 52], [44, 48, 86], [76, 84, 134]);
            if is_outline {
                if on_edge && (ry < 0.45 || (px + py) % 5 == 0) {
                    return [34, 211, 238];
                }
                return [12, 16, 36];
            }
            // Subtle glowing cyan & magenta circuit highlights
            if ry > 0.56 && rx > 0.46 && rx < 0.72 && (py % 4 == 0) {
                return if (px / 3) % 2 == 0 {
                    [56, 238, 255]
                } else {
                    [236, 72, 186]
                };
            }
            if rx > 0.22 && rx < 0.36 && ry > 0.44 && ry < 0.58 && lum < 170.0 {
                return [56, 238, 255];
            }
            ramp.sample(t)
        }
        PaletteSkin::BunnyGoldenCaramel => {
            let ramp = Ramp::new(
                [68, 40, 22],
                [182, 118, 52],
                [234, 176, 102],
                [254, 222, 160],
            );
            if is_outline {
                blend_outline(rgb, ramp.outline, lum, 85.0)
            } else {
                ramp.sample(t)
            }
        }
        PaletteSkin::BunnyMintPistachio => {
            let ramp = Ramp::new(
                [34, 72, 54],
                [116, 188, 146],
                [174, 234, 192],
                [222, 250, 228],
            );
            if is_outline {
                blend_outline(rgb, ramp.outline, lum, 85.0)
            } else {
                // Cute small darker-mint clover spot on hip
                if spot_mask(rx, ry, &[(0.66, 0.70, 0.055), (0.61, 0.74, 0.045)]) && row != 4 {
                    [78, 166, 112]
                } else {
                    ramp.sample(t)
                }
            }
        }
        PaletteSkin::BunnyGalaxyCosmos => {
            let ramp = Ramp::new([18, 14, 42], [44, 28, 96], [84, 52, 152], [148, 108, 214]);
            if is_outline {
                blend_outline(rgb, ramp.outline, lum, 85.0)
            } else {
                // Single crisp pixel stars locked to body grid
                let h = px_hash((rx * 40.0) as i32, (ry * 40.0) as i32, 77);
                if h.is_multiple_of(89) && ry > 0.25 && ry < 0.85 {
                    [254, 240, 168]
                } else if h.is_multiple_of(73) && ry > 0.20 && ry < 0.88 {
                    [196, 181, 255]
                } else {
                    let grad = (1.0 - ry * 0.45).clamp(0.45, 1.0);
                    ramp.sample((t * 0.65 + (1.0 - grad) * 0.35).clamp(0.0, 1.0))
                }
            }
        }
        _ => rgb,
    }
}

#[allow(clippy::too_many_arguments)]
fn remap_cat(
    recipe: PaletteSkin,
    rgb: [u8; 3],
    row: u32,
    rx: f32,
    ry: f32,
    px: i32,
    py: i32,
) -> [u8; 3] {
    let [r, g, b] = [rgb[0] as i32, rgb[1] as i32, rgb[2] as i32];
    let lum = luma(rgb);

    // Protect blue fish in Eat row
    if row == 3 && b > r + 10 {
        return rgb;
    }
    // Protect pink nose/inner ears/blush/hearts (distinctly magenta/pink, not orange fur)
    if r > 180 && b > 100 && (r - g) > 32 && (b + 12) >= g {
        return rgb;
    }
    // Protect deep dark eyes/outline
    let is_outline = lum < 68.0;
    let is_dark_fur_or_stripe = lum < 115.0 && r > b + 20;
    let is_cream = r > 205 && g > 180 && b > 130 && (r - b) < 95;
    let t = ((lum - 80.0) / 165.0).clamp(0.0, 1.0);

    match recipe {
        PaletteSkin::CatSiamese => {
            if is_outline {
                return blend_outline(rgb, [46, 32, 24], lum, 68.0);
            }
            let is_point = if row == 4 {
                ry < 0.45 || rx > 0.72 || (rx < 0.35 && ry > 0.48)
            } else {
                ry < 0.25
                    || rx > 0.74
                    || ry > 0.84
                    || (rx > 0.20 && rx < 0.56 && ry > 0.28 && ry < 0.58)
            };
            let ramp = if is_point {
                Ramp::new([34, 24, 18], [58, 40, 30], [92, 66, 48], [132, 98, 72])
            } else {
                Ramp::new(
                    [58, 44, 34],
                    [182, 160, 134],
                    [224, 206, 180],
                    [248, 238, 220],
                )
            };
            ramp.sample(t)
        }
        PaletteSkin::CatCalico => {
            if is_outline {
                return rgb;
            }
            let orange_patch = spot_mask(
                rx,
                ry,
                &[(0.28, 0.25, 0.16), (0.62, 0.62, 0.14), (0.82, 0.42, 0.12)],
            );
            let dark_patch = spot_mask(
                rx,
                ry,
                &[(0.52, 0.22, 0.13), (0.45, 0.62, 0.14), (0.78, 0.72, 0.11)],
            );
            if dark_patch && !is_cream {
                Ramp::new([20, 20, 26], [34, 36, 44], [58, 62, 74], [88, 92, 108]).sample(t)
            } else if orange_patch && !is_cream {
                Ramp::new(
                    [68, 32, 14],
                    [192, 104, 38],
                    [242, 148, 56],
                    [254, 194, 108],
                )
                .sample(t)
            } else {
                Ramp::new(
                    [60, 56, 56],
                    [192, 188, 192],
                    [234, 232, 236],
                    [252, 252, 255],
                )
                .sample(t)
            }
        }
        PaletteSkin::CatBlackPanther => {
            // Vivid yellow/gold eye glint inside head area
            if !on_edge_approx(rx, ry)
                && lum > 195.0
                && row != 4
                && ry > 0.26
                && ry < 0.56
                && rx > 0.22
                && rx < 0.58
                && !is_cream
            {
                return [250, 204, 21];
            }
            if is_outline {
                return blend_outline(rgb, [14, 14, 20], lum, 68.0);
            }
            let ramp = Ramp::new([14, 14, 20], [26, 28, 36], [46, 50, 62], [78, 84, 102]);
            ramp.sample(t * 0.85)
        }
        PaletteSkin::CatBritishBlue => {
            if is_outline {
                return blend_outline(rgb, [32, 38, 52], lum, 68.0);
            }
            let ramp = if is_cream {
                Ramp::new(
                    [48, 56, 72],
                    [142, 154, 174],
                    [186, 198, 216],
                    [218, 226, 240],
                )
            } else {
                Ramp::new(
                    [32, 38, 52],
                    [86, 98, 118],
                    [124, 138, 160],
                    [164, 178, 198],
                )
            };
            ramp.sample(t)
        }
        PaletteSkin::CatGingerTiger => {
            if is_outline {
                return blend_outline(rgb, [54, 20, 8], lum, 68.0);
            }
            // High-contrast dark tiger stripes
            let stripe = is_dark_fur_or_stripe
                || (!is_cream && ((px + py / 3) % 7 == 0) && ry > 0.20 && ry < 0.85);
            let ramp = if stripe {
                Ramp::new([46, 18, 8], [76, 30, 12], [116, 48, 18], [156, 68, 26])
            } else if is_cream {
                Ramp::new(
                    [64, 34, 16],
                    [220, 172, 112],
                    [248, 216, 168],
                    [255, 240, 210],
                )
            } else {
                Ramp::new([58, 22, 8], [198, 86, 18], [244, 132, 32], [255, 178, 66])
            };
            ramp.sample(t)
        }
        _ => rgb,
    }
}

fn on_edge_approx(rx: f32, ry: f32) -> bool {
    !(0.05..=0.95).contains(&rx) || !(0.05..=0.95).contains(&ry)
}

fn remap_dog(recipe: PaletteSkin, rgb: [u8; 3], row: u32, rx: f32, ry: f32) -> [u8; 3] {
    let [r, g, b] = [rgb[0] as i32, rgb[1] as i32, rgb[2] as i32];
    let lum = luma(rgb);

    // Protect pink tongue
    if (r - g) > 85 && b < g + 40 {
        return rgb;
    }
    // Protect bone in Eat row (left-front mouth region)
    if row == 3 && rx < 0.48 && ry > 0.40 && ry < 0.86 && lum > 175.0 && (r - b) < 70 {
        return rgb;
    }
    let is_outline = lum < 64.0;
    let is_cream = lum > 180.0 && (r - b) < 88;
    let t = ((lum - 70.0) / 170.0).clamp(0.0, 1.0);

    match recipe {
        PaletteSkin::DogDalmatian => {
            if is_outline {
                return blend_outline(rgb, [24, 26, 34], lum, 64.0);
            }
            let spotted = spot_mask(
                rx,
                ry,
                &[
                    (0.24, 0.22, 0.075),
                    (0.46, 0.18, 0.06),
                    (0.32, 0.56, 0.065),
                    (0.56, 0.52, 0.08),
                    (0.70, 0.68, 0.07),
                    (0.44, 0.78, 0.055),
                    (0.78, 0.44, 0.05),
                ],
            );
            if spotted {
                Ramp::new([14, 16, 22], [24, 26, 34], [44, 48, 58], [72, 76, 88]).sample(t)
            } else {
                Ramp::new(
                    [56, 56, 64],
                    [198, 200, 208],
                    [238, 240, 246],
                    [254, 254, 255],
                )
                .sample(t)
            }
        }
        PaletteSkin::DogShibaInu => {
            if is_outline {
                return blend_outline(rgb, [68, 36, 16], lum, 64.0);
            }
            let ramp = if is_cream {
                Ramp::new(
                    [74, 48, 28],
                    [224, 200, 168],
                    [248, 232, 204],
                    [255, 246, 228],
                )
            } else {
                Ramp::new(
                    [68, 36, 16],
                    [198, 126, 48],
                    [238, 168, 76],
                    [254, 208, 118],
                )
            };
            ramp.sample(t)
        }
        PaletteSkin::DogSiberianHusky => {
            if is_outline {
                return blend_outline(rgb, [30, 36, 48], lum, 64.0);
            }
            let ramp = if is_cream {
                Ramp::new(
                    [56, 62, 76],
                    [202, 210, 224],
                    [238, 242, 250],
                    [254, 254, 255],
                )
            } else {
                Ramp::new(
                    [30, 36, 48],
                    [86, 94, 110],
                    [128, 138, 156],
                    [174, 184, 200],
                )
            };
            ramp.sample(t)
        }
        PaletteSkin::DogBlackAndTan => {
            if is_outline {
                return blend_outline(rgb, [16, 16, 22], lum, 64.0);
            }
            // Keep rich tan points on muzzle/cheeks/chest/paws
            let ramp = if is_cream {
                Ramp::new([54, 28, 14], [166, 98, 42], [218, 142, 68], [244, 182, 104])
            } else {
                Ramp::new([16, 16, 22], [28, 30, 38], [50, 54, 66], [78, 84, 100])
            };
            ramp.sample(t)
        }
        PaletteSkin::DogChocolateLab => {
            if is_outline {
                return blend_outline(rgb, [34, 18, 10], lum, 64.0);
            }
            let ramp = if is_cream {
                Ramp::new([40, 22, 12], [96, 56, 32], [134, 84, 52], [168, 112, 74])
            } else {
                Ramp::new([32, 16, 8], [72, 40, 22], [108, 62, 36], [148, 92, 56])
            };
            ramp.sample(t)
        }
        PaletteSkin::DogFawnPug => {
            if is_outline {
                return blend_outline(rgb, [46, 34, 24], lum, 64.0);
            }
            // Dark charcoal muzzle mask and ear tips
            let dark_mask = (rx > 0.08 && rx < 0.36 && ry > 0.34 && ry < 0.62)
                || (ry < 0.34 && (rx > 0.42 || rx < 0.16));
            let ramp = if dark_mask {
                Ramp::new([24, 20, 18], [46, 38, 34], [76, 64, 56], [108, 92, 82])
            } else if is_cream {
                Ramp::new(
                    [62, 48, 32],
                    [214, 192, 152],
                    [242, 224, 188],
                    [254, 242, 214],
                )
            } else {
                Ramp::new(
                    [58, 42, 26],
                    [176, 146, 104],
                    [214, 182, 134],
                    [240, 214, 168],
                )
            };
            ramp.sample(t)
        }
        _ => rgb,
    }
}

fn remap_fox(recipe: PaletteSkin, rgb: [u8; 3], row: u32, rx: f32, ry: f32) -> [u8; 3] {
    let [r, g, b] = [rgb[0] as i32, rgb[1] as i32, rgb[2] as i32];
    let lum = luma(rgb);

    // Protect crimson berry in Eat row
    if row == 3 && r > 140 && g < 72 && (r - g) > 95 {
        return rgb;
    }
    let is_outline = lum < 54.0;
    let is_cream = lum > 170.0 && (r - b) < 92;
    let t = ((lum - 60.0) / 170.0).clamp(0.0, 1.0);

    match recipe {
        PaletteSkin::FoxArctic => {
            if is_outline {
                return blend_outline(rgb, [56, 66, 86], lum, 54.0);
            }
            let ramp = if is_cream {
                Ramp::new(
                    [64, 74, 96],
                    [214, 224, 238],
                    [242, 246, 252],
                    [255, 255, 255],
                )
            } else {
                Ramp::new(
                    [56, 66, 86],
                    [178, 192, 212],
                    [220, 230, 244],
                    [248, 252, 255],
                )
            };
            ramp.sample(t)
        }
        PaletteSkin::FoxSilver => {
            if is_outline {
                return blend_outline(rgb, [24, 26, 34], lum, 54.0);
            }
            let ramp = if is_cream {
                Ramp::new(
                    [52, 56, 68],
                    [186, 194, 208],
                    [228, 234, 242],
                    [250, 252, 255],
                )
            } else {
                Ramp::new([24, 26, 34], [64, 70, 84], [104, 112, 130], [156, 166, 186])
            };
            ramp.sample(t)
        }
        PaletteSkin::FoxFennec => {
            if is_outline {
                return blend_outline(rgb, [74, 52, 30], lum, 54.0);
            }
            let ramp = if is_cream {
                Ramp::new(
                    [82, 62, 40],
                    [232, 212, 178],
                    [250, 238, 214],
                    [255, 250, 236],
                )
            } else {
                Ramp::new(
                    [74, 52, 30],
                    [198, 158, 108],
                    [234, 196, 142],
                    [252, 226, 182],
                )
            };
            ramp.sample(t)
        }
        PaletteSkin::FoxCross => {
            if is_outline {
                return blend_outline(rgb, [28, 18, 14], lum, 54.0);
            }
            // Smoky dark dorsal cross along back & lower legs
            let dark_band = (ry > 0.34 && ry < 0.62 && rx > 0.34 && rx < 0.72) || ry > 0.78;
            let ramp = if is_cream {
                Ramp::new(
                    [54, 38, 26],
                    [196, 168, 138],
                    [232, 212, 186],
                    [248, 236, 218],
                )
            } else if dark_band {
                Ramp::new([26, 18, 14], [46, 34, 28], [78, 56, 44], [116, 82, 58])
            } else {
                Ramp::new([48, 22, 10], [164, 72, 28], [216, 112, 44], [244, 158, 76])
            };
            ramp.sample(t)
        }
        PaletteSkin::FoxShadow => {
            if is_outline {
                return blend_outline(rgb, [16, 10, 28], lum, 54.0);
            }
            let ramp = if is_cream {
                Ramp::new([32, 20, 54], [74, 52, 112], [112, 82, 160], [156, 122, 208])
            } else {
                Ramp::new([16, 10, 28], [32, 22, 54], [56, 40, 88], [94, 68, 136])
            };
            ramp.sample(t)
        }
        PaletteSkin::FoxAutumnGold => {
            if is_outline {
                return blend_outline(rgb, [68, 28, 10], lum, 54.0);
            }
            let ramp = if is_cream {
                Ramp::new(
                    [74, 42, 18],
                    [234, 204, 148],
                    [252, 232, 192],
                    [255, 246, 222],
                )
            } else {
                Ramp::new([68, 28, 10], [202, 108, 22], [244, 152, 36], [255, 202, 82])
            };
            ramp.sample(t)
        }
        _ => rgb,
    }
}

#[allow(clippy::too_many_arguments)]
fn remap_frog(
    recipe: PaletteSkin,
    rgb: [u8; 3],
    _row: u32,
    rx: f32,
    ry: f32,
    px: i32,
    py: i32,
    on_edge: bool,
) -> [u8; 3] {
    let [r, g, b] = [rgb[0] as i32, rgb[1] as i32, rgb[2] as i32];
    let lum = luma(rgb);

    // Protect pink blush & tongue (also Frog's pink/red Eat tongue)
    if r > 175 && (r - g) > 30 && (r - b) > 15 {
        return rgb;
    }
    // Protect black flying bug attached to tongue tip in Eat row (very dark small pixels far left)
    if _row == 3 && rx < 0.24 && lum < 75.0 {
        return rgb;
    }
    let is_outline = lum < 62.0;
    let is_belly = r > 175 && g > 175 && b > 95 && (r - g).abs() < 40;
    let t = ((lum - 65.0) / 165.0).clamp(0.0, 1.0);

    match recipe {
        PaletteSkin::FrogPoisonDart => {
            if is_outline {
                return blend_outline(rgb, [10, 22, 58], lum, 62.0);
            }
            let spot = spot_mask(
                rx,
                ry,
                &[(0.48, 0.34, 0.065), (0.66, 0.48, 0.075), (0.58, 0.68, 0.06)],
            );
            if spot && !is_belly {
                return [18, 24, 42];
            }
            let ramp = if is_belly {
                Ramp::new(
                    [18, 42, 88],
                    [72, 168, 232],
                    [134, 212, 250],
                    [194, 236, 255],
                )
            } else {
                Ramp::new([12, 26, 72], [20, 88, 206], [42, 146, 244], [108, 198, 255])
            };
            ramp.sample(t)
        }
        PaletteSkin::FrogGoldenPoison => {
            if is_outline {
                return blend_outline(rgb, [74, 46, 8], lum, 62.0);
            }
            let ramp = if is_belly {
                Ramp::new(
                    [82, 56, 12],
                    [234, 206, 98],
                    [252, 236, 152],
                    [255, 248, 204],
                )
            } else {
                Ramp::new([74, 46, 8], [216, 154, 18], [250, 204, 34], [255, 236, 104])
            };
            ramp.sample(t)
        }
        PaletteSkin::FrogAlbinoStrawberry => {
            if is_outline {
                return blend_outline(rgb, [98, 44, 58], lum, 62.0);
            }
            let ramp = if is_belly {
                Ramp::new(
                    [106, 56, 68],
                    [242, 224, 228],
                    [252, 242, 244],
                    [255, 252, 252],
                )
            } else {
                Ramp::new(
                    [98, 44, 58],
                    [224, 158, 174],
                    [248, 198, 210],
                    [255, 232, 238],
                )
            };
            ramp.sample(t)
        }
        PaletteSkin::FrogToad => {
            if is_outline {
                return blend_outline(rgb, [46, 32, 20], lum, 62.0);
            }
            let ramp = if is_belly {
                Ramp::new(
                    [58, 42, 26],
                    [192, 166, 126],
                    [224, 202, 164],
                    [244, 228, 198],
                )
            } else {
                Ramp::new([46, 32, 20], [118, 86, 56], [156, 120, 82], [192, 156, 114])
            };
            ramp.sample(t)
        }
        PaletteSkin::FrogCyber => {
            if is_outline {
                if on_edge && (ry < 0.60 || (px + py) % 4 == 0) {
                    return [52, 255, 138];
                }
                return [10, 24, 20];
            }
            if is_belly && (py % 4 == 0) {
                return [52, 255, 138];
            }
            let ramp = Ramp::new([10, 24, 20], [20, 38, 34], [38, 66, 58], [66, 108, 92]);
            ramp.sample(t)
        }
        PaletteSkin::FrogBullfrog => {
            if is_outline {
                return blend_outline(rgb, [24, 34, 18], lum, 62.0);
            }
            let ramp = if is_belly {
                Ramp::new(
                    [38, 48, 26],
                    [148, 158, 106],
                    [192, 198, 146],
                    [224, 228, 184],
                )
            } else {
                Ramp::new([24, 34, 18], [62, 82, 38], [94, 118, 56], [134, 158, 82])
            };
            ramp.sample(t)
        }
        _ => rgb,
    }
}

fn remap_duck(recipe: PaletteSkin, rgb: [u8; 3], row: u32, rx: f32, ry: f32) -> [u8; 3] {
    let [r, g, b] = [rgb[0] as i32, rgb[1] as i32, rgb[2] as i32];
    let lum = luma(rgb);

    // Protect pink cheeks & hearts
    if r > 200 && b > 140 && (r - g) > 20 && (r - b) < 80 {
        return rgb;
    }
    // Protect bread crumbs in Eat row (very bottom near ground/bill)
    if row == 3 && ry > 0.84 && rx < 0.56 {
        return rgb;
    }
    let is_orange_bill_or_feet = (r - b) > 55 && r > 145 && g > 70;
    let is_outline = lum < 75.0 && !is_orange_bill_or_feet;
    let t = ((lum - 110.0) / 145.0).clamp(0.0, 1.0);

    // Approximate head/neck cutoff (upright vs Sleep/Eat)
    let is_head = if row == 4 || row == 3 {
        rx < 0.44 && ry < 0.72
    } else {
        ry < 0.42
    };
    let is_neck_ring = if row == 4 || row == 3 {
        (0.42..=0.47).contains(&rx) && ry < 0.76
    } else {
        (0.42..=0.47).contains(&ry)
    };

    match recipe {
        PaletteSkin::DuckMallard => {
            if is_outline {
                return blend_outline(rgb, [24, 38, 28], lum, 75.0);
            }
            if is_orange_bill_or_feet {
                return Ramp::new(
                    [64, 48, 12],
                    [198, 154, 42],
                    [234, 194, 62],
                    [250, 224, 108],
                )
                .sample(t);
            }
            if is_head {
                Ramp::new([12, 44, 28], [18, 96, 56], [28, 146, 84], [62, 192, 118]).sample(t)
            } else if is_neck_ring {
                [242, 244, 246]
            } else if rx < 0.48 {
                Ramp::new([48, 24, 14], [116, 62, 34], [156, 88, 50], [192, 124, 76]).sample(t)
            } else {
                Ramp::new(
                    [44, 42, 40],
                    [134, 130, 124],
                    [176, 172, 166],
                    [214, 212, 206],
                )
                .sample(t)
            }
        }
        PaletteSkin::DuckRubberDucky => {
            if is_outline {
                return blend_outline(rgb, [92, 60, 10], lum, 75.0);
            }
            if is_orange_bill_or_feet {
                return rgb;
            }
            Ramp::new(
                [92, 60, 10],
                [228, 174, 16],
                [254, 218, 36],
                [255, 244, 120],
            )
            .sample(t)
        }
        PaletteSkin::DuckMandarin => {
            if is_outline {
                return blend_outline(rgb, [32, 24, 36], lum, 75.0);
            }
            if is_orange_bill_or_feet {
                return [234, 88, 42];
            }
            if is_head {
                if ry < 0.24 {
                    Ramp::new(
                        [22, 28, 52],
                        [28, 114, 136],
                        [56, 168, 186],
                        [124, 214, 226],
                    )
                    .sample(t)
                } else {
                    Ramp::new(
                        [58, 26, 12],
                        [202, 108, 38],
                        [244, 152, 66],
                        [254, 202, 118],
                    )
                    .sample(t)
                }
            } else if rx < 0.50 {
                Ramp::new([34, 18, 42], [96, 48, 112], [142, 74, 158], [186, 118, 198]).sample(t)
            } else {
                Ramp::new([38, 24, 14], [192, 102, 34], [238, 148, 52], [254, 194, 98]).sample(t)
            }
        }
        PaletteSkin::DuckCayugaBlack => {
            if is_outline {
                return blend_outline(rgb, [10, 18, 18], lum, 75.0);
            }
            if is_orange_bill_or_feet {
                return Ramp::new([18, 22, 28], [46, 54, 64], [74, 84, 98], [108, 120, 138])
                    .sample(t);
            }
            Ramp::new([10, 18, 18], [22, 40, 38], [38, 72, 64], [74, 128, 106]).sample(t)
        }
        PaletteSkin::DuckChocolate => {
            if is_outline {
                return blend_outline(rgb, [38, 22, 12], lum, 75.0);
            }
            if is_orange_bill_or_feet {
                return Ramp::new([52, 28, 12], [146, 78, 28], [192, 108, 42], [224, 144, 68])
                    .sample(t);
            }
            Ramp::new([38, 22, 12], [86, 52, 30], [126, 78, 46], [166, 112, 72]).sample(t)
        }
        PaletteSkin::DuckSwanCygnet => {
            if is_outline {
                return blend_outline(rgb, [44, 48, 60], lum, 75.0);
            }
            if is_orange_bill_or_feet {
                return Ramp::new([18, 20, 26], [42, 46, 56], [72, 78, 92], [108, 116, 132])
                    .sample(t);
            }
            Ramp::new(
                [48, 52, 66],
                [202, 208, 220],
                [238, 242, 248],
                [255, 255, 255],
            )
            .sample(t)
        }
        _ => rgb,
    }
}

#[allow(clippy::too_many_arguments)]
fn remap_parrot(
    recipe: PaletteSkin,
    rgb: [u8; 3],
    row: u32,
    rx: f32,
    ry: f32,
    px: i32,
    py: i32,
    on_edge: bool,
) -> [u8; 3] {
    let [r, g, b] = [rgb[0] as i32, rgb[1] as i32, rgb[2] as i32];
    let lum = luma(rgb);
    let is_outline = lum < 72.0;

    // Protect pink blush cheeks & hearts
    if r > 195 && b > 105 && (r - g) > 35 && (b + 12) >= g {
        return rgb;
    }
    // Protect held brown nut in Eat row (left side lower chest/beak area)
    if row == 3 && rx < 0.42 && ry > 0.36 && r > g && g > b && (r - b) > 35 && lum < 175.0 {
        return rgb;
    }

    // Classify parrot base regions
    let is_green_plumage = g > r + 10 && g > b + 20;
    let is_yellow_breast = r > 175 && g > 145 && b < 155 && (r - g) < 55 && (g - b) > 25;
    let is_red_wing = r > g + 40 && r > b + 45;
    let is_beak =
        rx < 0.34 && ry > 0.16 && ry < 0.56 && r > 150 && g > 65 && (r - g) > 28 && !is_red_wing;
    let t = ((lum - 70.0) / 170.0).clamp(0.0, 1.0);

    match recipe {
        PaletteSkin::ParrotScarletMacaw => {
            if is_outline {
                return blend_outline(rgb, [56, 18, 22], lum, 72.0);
            }
            if is_beak {
                return Ramp::new(
                    [74, 62, 54],
                    [198, 184, 168],
                    [234, 224, 210],
                    [252, 248, 240],
                )
                .sample(t);
            }
            if is_red_wing || (rx > 0.56 && ry > 0.55) {
                Ramp::new([18, 30, 68], [36, 72, 168], [56, 118, 226], [108, 174, 248]).sample(t)
            } else if is_yellow_breast && rx > 0.36 && ry > 0.42 {
                Ramp::new(
                    [68, 46, 14],
                    [202, 148, 32],
                    [248, 198, 56],
                    [255, 232, 128],
                )
                .sample(t)
            } else if is_green_plumage || is_yellow_breast {
                Ramp::new([68, 18, 20], [164, 34, 38], [224, 52, 52], [252, 108, 92]).sample(t)
            } else {
                rgb
            }
        }
        PaletteSkin::ParrotBlueGoldMacaw => {
            if is_outline {
                return blend_outline(rgb, [16, 30, 52], lum, 72.0);
            }
            if is_beak {
                return Ramp::new([16, 18, 24], [38, 42, 52], [64, 70, 84], [102, 110, 126])
                    .sample(t);
            }
            if is_yellow_breast {
                Ramp::new(
                    [68, 44, 12],
                    [204, 146, 26],
                    [248, 196, 52],
                    [255, 232, 122],
                )
                .sample(t)
            } else if is_green_plumage || is_red_wing {
                Ramp::new(
                    [14, 38, 68],
                    [28, 104, 176],
                    [42, 158, 228],
                    [104, 208, 248],
                )
                .sample(t)
            } else {
                rgb
            }
        }
        PaletteSkin::ParrotCockatiel => {
            if is_outline {
                return blend_outline(rgb, [48, 44, 48], lum, 72.0);
            }
            if is_beak {
                return Ramp::new(
                    [58, 54, 56],
                    [136, 128, 128],
                    [176, 168, 168],
                    [214, 206, 206],
                )
                .sample(t);
            }
            if ry < 0.42 && (is_green_plumage || is_yellow_breast) {
                Ramp::new(
                    [74, 62, 18],
                    [212, 188, 62],
                    [248, 228, 102],
                    [255, 246, 168],
                )
                .sample(t)
            } else if is_red_wing {
                Ramp::new(
                    [68, 64, 68],
                    [182, 178, 182],
                    [224, 222, 226],
                    [250, 248, 252],
                )
                .sample(t)
            } else if is_green_plumage || is_yellow_breast {
                Ramp::new(
                    [48, 46, 54],
                    [122, 120, 130],
                    [164, 162, 172],
                    [206, 204, 212],
                )
                .sample(t)
            } else {
                rgb
            }
        }
        PaletteSkin::ParrotWhiteCockatoo => {
            if is_outline {
                return blend_outline(rgb, [48, 50, 62], lum, 72.0);
            }
            if is_beak {
                return Ramp::new([22, 24, 30], [52, 56, 68], [84, 90, 106], [124, 130, 148])
                    .sample(t);
            }
            if is_red_wing || (ry < 0.28 && rx > 0.20 && rx < 0.48) {
                Ramp::new(
                    [72, 66, 30],
                    [212, 198, 102],
                    [248, 238, 156],
                    [255, 250, 208],
                )
                .sample(t)
            } else if is_green_plumage || is_yellow_breast {
                Ramp::new(
                    [58, 58, 68],
                    [198, 202, 214],
                    [234, 236, 244],
                    [254, 254, 255],
                )
                .sample(t)
            } else {
                rgb
            }
        }
        PaletteSkin::ParrotAfricanGrey => {
            if is_outline {
                return blend_outline(rgb, [34, 36, 44], lum, 72.0);
            }
            if is_beak {
                return Ramp::new([14, 16, 20], [34, 36, 44], [58, 62, 72], [92, 98, 112])
                    .sample(t);
            }
            // Bright crimson tail feathers
            if rx > 0.68 && ry > 0.62 && (is_green_plumage || is_red_wing || is_yellow_breast) {
                Ramp::new([64, 14, 18], [168, 28, 36], [224, 48, 54], [250, 102, 96]).sample(t)
            } else if is_yellow_breast && rx < 0.45 && ry < 0.48 {
                Ramp::new(
                    [58, 60, 68],
                    [186, 190, 200],
                    [224, 228, 236],
                    [248, 250, 255],
                )
                .sample(t)
            } else if is_green_plumage || is_yellow_breast || is_red_wing {
                Ramp::new(
                    [38, 40, 48],
                    [108, 114, 126],
                    [148, 156, 168],
                    [192, 198, 210],
                )
                .sample(t)
            } else {
                rgb
            }
        }
        PaletteSkin::ParrotCyber => {
            if is_outline {
                if on_edge && (ry < 0.45 || (px + py) % 5 == 0) {
                    return [34, 224, 248];
                }
                return [12, 16, 38];
            }
            if is_beak {
                return Ramp::new(
                    [16, 26, 48],
                    [44, 122, 168],
                    [56, 214, 248],
                    [174, 246, 255],
                )
                .sample(t);
            }
            if is_red_wing {
                Ramp::new(
                    [58, 14, 52],
                    [186, 42, 142],
                    [242, 76, 192],
                    [255, 168, 228],
                )
                .sample(t)
            } else if is_yellow_breast {
                Ramp::new(
                    [16, 38, 64],
                    [36, 128, 178],
                    [56, 218, 248],
                    [156, 244, 255],
                )
                .sample(t)
            } else if is_green_plumage {
                if (py % 5 == 0) && rx > 0.36 && rx < 0.72 {
                    return [56, 238, 255];
                }
                Ramp::new([14, 18, 42], [28, 34, 72], [48, 56, 108], [86, 102, 168]).sample(t)
            } else {
                rgb
            }
        }
        _ => rgb,
    }
}

#[allow(clippy::too_many_arguments)]
fn remap_bee(
    recipe: PaletteSkin,
    rgb: [u8; 3],
    row: u32,
    rx: f32,
    ry: f32,
    px: i32,
    py: i32,
    on_edge: bool,
) -> [u8; 3] {
    let [r, g, b] = [rgb[0] as i32, rgb[1] as i32, rgb[2] as i32];
    let lum = luma(rgb);
    let is_outline = lum < 52.0;

    // Protect pink flower petals/blush/hearts and green flower stem in Eat row
    if r > 185 && b > 95 && (r - g) > 32 && (b + 12) >= g {
        return rgb;
    }
    if row == 3 && g > r + 15 && g > b + 15 && rx < 0.38 && ry > 0.50 {
        return rgb;
    }

    let is_wing = b >= r + 10 && b >= g - 15 && lum > 110.0;
    let is_yellow_body = r > b + 28 && g > b + 10 && lum > 82.0;
    let is_stripe = (52.0..=98.0).contains(&lum) && !is_wing;
    let t = ((lum - 82.0) / 165.0).clamp(0.0, 1.0);
    let ts = ((lum - 48.0) / 55.0).clamp(0.0, 1.0);

    match recipe {
        PaletteSkin::BeeBumblebee => {
            if is_outline {
                return blend_outline(rgb, [24, 20, 18], lum, 52.0);
            }
            if is_wing {
                return Ramp::new(
                    [74, 86, 98],
                    [168, 188, 206],
                    [214, 228, 240],
                    [244, 250, 255],
                )
                .sample(((lum - 110.0) / 135.0).clamp(0.0, 1.0));
            }
            // Cute fluffy white tail tip
            if is_yellow_body && rx > 0.72 && ry > 0.45 {
                return Ramp::new(
                    [64, 62, 68],
                    [194, 192, 200],
                    [234, 232, 238],
                    [252, 252, 255],
                )
                .sample(t);
            }
            if is_yellow_body {
                Ramp::new([72, 44, 10], [186, 118, 24], [238, 168, 42], [255, 214, 98]).sample(t)
            } else if is_stripe {
                Ramp::new([14, 14, 18], [26, 26, 32], [44, 44, 54], [66, 66, 78]).sample(ts)
            } else {
                rgb
            }
        }
        PaletteSkin::BeeSakura => {
            if is_outline {
                return blend_outline(rgb, [68, 28, 46], lum, 52.0);
            }
            if is_wing {
                return Ramp::new(
                    [102, 64, 84],
                    [224, 178, 200],
                    [248, 214, 228],
                    [255, 240, 246],
                )
                .sample(((lum - 110.0) / 135.0).clamp(0.0, 1.0));
            }
            if is_yellow_body {
                Ramp::new(
                    [78, 34, 54],
                    [216, 126, 158],
                    [250, 178, 204],
                    [255, 224, 236],
                )
                .sample(t)
            } else if is_stripe {
                Ramp::new([48, 18, 32], [86, 34, 58], [124, 52, 84], [162, 76, 114]).sample(ts)
            } else {
                rgb
            }
        }
        PaletteSkin::BeeMint => {
            if is_outline {
                return blend_outline(rgb, [20, 56, 48], lum, 52.0);
            }
            if is_wing {
                return Ramp::new(
                    [52, 92, 88],
                    [156, 218, 212],
                    [206, 242, 238],
                    [238, 255, 252],
                )
                .sample(((lum - 110.0) / 135.0).clamp(0.0, 1.0));
            }
            if is_yellow_body {
                Ramp::new(
                    [24, 68, 56],
                    [104, 198, 168],
                    [156, 234, 208],
                    [214, 252, 238],
                )
                .sample(t)
            } else if is_stripe {
                Ramp::new([14, 42, 38], [26, 74, 66], [42, 108, 96], [64, 142, 126]).sample(ts)
            } else {
                rgb
            }
        }
        PaletteSkin::BeeRoyalQueen => {
            if is_outline {
                return blend_outline(rgb, [46, 20, 58], lum, 52.0);
            }
            if is_wing {
                return Ramp::new(
                    [74, 56, 98],
                    [192, 174, 224],
                    [228, 216, 246],
                    [252, 246, 255],
                )
                .sample(((lum - 110.0) / 135.0).clamp(0.0, 1.0));
            }
            if is_yellow_body {
                Ramp::new(
                    [74, 48, 12],
                    [218, 164, 34],
                    [252, 208, 68],
                    [255, 240, 148],
                )
                .sample(t)
            } else if is_stripe {
                Ramp::new([36, 14, 56], [72, 28, 108], [108, 44, 158], [148, 74, 202]).sample(ts)
            } else {
                rgb
            }
        }
        PaletteSkin::BeeShadowWasp => {
            if is_outline {
                return blend_outline(rgb, [16, 12, 24], lum, 52.0);
            }
            if is_wing {
                return Ramp::new(
                    [42, 34, 58],
                    [104, 88, 134],
                    [146, 128, 178],
                    [192, 178, 220],
                )
                .sample(((lum - 110.0) / 135.0).clamp(0.0, 1.0));
            }
            if is_yellow_body {
                Ramp::new([22, 18, 30], [42, 36, 56], [68, 58, 86], [104, 92, 128]).sample(t)
            } else if is_stripe {
                Ramp::new([64, 16, 48], [148, 32, 92], [214, 48, 124], [248, 104, 168]).sample(ts)
            } else {
                rgb
            }
        }
        PaletteSkin::BeeCyber => {
            if is_outline {
                if on_edge && (ry < 0.45 || (px + py) % 5 == 0) {
                    return [56, 238, 255];
                }
                return [12, 16, 36];
            }
            if is_wing {
                return Ramp::new(
                    [18, 68, 92],
                    [44, 174, 212],
                    [96, 232, 252],
                    [202, 250, 255],
                )
                .sample(((lum - 110.0) / 135.0).clamp(0.0, 1.0));
            }
            if is_yellow_body {
                Ramp::new([14, 22, 46], [26, 42, 82], [48, 72, 128], [86, 118, 186]).sample(t)
            } else if is_stripe {
                if (px / 3) % 2 == 0 {
                    [56, 238, 255]
                } else {
                    [242, 76, 192]
                }
            } else {
                rgb
            }
        }
        _ => rgb,
    }
}
