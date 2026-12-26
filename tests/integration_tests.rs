use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use image::RgbaImage;
use pawsel::assets::manifest::{
    SCHEMA_VERSION, SkinManifest, ValidationError, parse_manifest, validate_manifest_against_sheet,
};
use pawsel::assets::watcher::{AssetWatcher, HotReloadEvent};
use pawsel::assets::{AccessoryId, AnimationKind, AssetManager, SpeciesId, accessory_anchor};
use pawsel::config::{AppConfig, PhysicsConfig};
use pawsel::sim::physics::clamp_pet_to_bounds;
use pawsel::sim::{
    MAX_PARTICLES, MonitorRect, ParticleKind, PetState, PetWorld, VirtualBounds, fsm,
};
use pawsel::ui::pixel_editor::{EditorTool, PixelEditorState};
use pawsel::ui::sprite_render::compute_anim_pose;

fn unique_temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pawsel_test_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn builtin_species_and_skins_load_cleanly() {
    let dir = unique_temp_dir("builtins");
    let mgr = AssetManager::new(dir.clone());
    assert!(mgr.errors.is_empty());

    for species in SpeciesId::BUILTIN {
        let skins = mgr.skins_for_species(&species);
        assert!(!skins.is_empty(), "Expected built-in skins for {species:?}");

        // First skin must be the new Default / Classic Pixel 64x64 sprite
        let default_skin = skins[0];
        assert!(
            !default_skin.is_retro,
            "Default skin must be new Classic Pixel"
        );
        assert!(default_skin.procedural_anim);
        assert_eq!(default_skin.manifest.frame_width, 64);
        assert_eq!(default_skin.manifest.frame_height, 64);
        assert_eq!(default_skin.manifest.name, "Default / Classic Pixel");
        assert_eq!(
            default_skin.sheet.get_pixel(0, 0)[3],
            0,
            "Top-left corner must be transparent"
        );

        // Old procedural 32x32 sprites must be preserved as Retro / Minimal (V1)
        let has_retro = skins
            .iter()
            .any(|s| s.is_retro && s.manifest.name == "Retro / Minimal (V1)");
        assert!(
            has_retro,
            "Missing Retro / Minimal (V1) skin for {species:?}"
        );

        for skin in skins {
            validate_manifest_against_sheet(
                &skin.manifest,
                skin.sheet.width(),
                skin.sheet.height(),
            )
            .expect("Built-in skin must pass manifest validation");
        }
    }

    // Verify Bunny HD skins exist alongside Retro V1 skins
    let bunny_skins: Vec<_> = mgr
        .skins_for_species(&SpeciesId::Bunny)
        .into_iter()
        .map(|s| s.manifest.id.clone())
        .collect();
    for expected in [
        "classic_white",
        "strawberry_pink",
        "tuxedo_black",
        "cyber_bunny",
        "golden_caramel",
        "retro_v1_classic_white",
        "retro_v1_wizard_hat",
    ] {
        assert!(
            bunny_skins.contains(&expected.to_string()),
            "Missing Bunny skin {expected}"
        );
    }

    // Verify all 6 wearable accessories load cleanly as 48x48 RGBA images with valid anchors
    for acc in AccessoryId::ALL {
        if acc == AccessoryId::None {
            continue;
        }
        let img = mgr
            .accessory_image(acc)
            .unwrap_or_else(|| panic!("Missing accessory image for {acc:?}"));
        assert_eq!((img.width(), img.height()), (48, 48));
        assert_eq!(img.get_pixel(0, 0)[3], 0);
        for sp in SpeciesId::BUILTIN {
            let anchor = accessory_anchor(&sp, acc);
            assert!(anchor.rel_x > 0.0 && anchor.rel_x < 1.0);
            assert!(anchor.rel_y > 0.0 && anchor.rel_y < 1.0);
            assert!(anchor.rel_size > 0.1 && anchor.rel_size < 1.0);
        }
    }

    // Verify procedural animation poses are finite across all 7 states
    for kind in AnimationKind::ALL {
        let pose = compute_anim_pose(kind, 1.23, 1.0, true);
        assert!(pose.offset_x.is_finite() && pose.offset_y.is_finite());
        assert!(pose.scale_x > 0.5 && pose.scale_x < 2.0);
        assert!(pose.scale_y > 0.5 && pose.scale_y < 2.0);
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fsm_state_transitions_and_particles() {
    let bounds = VirtualBounds::from_local_size(1280.0, 720.0, 40.0);
    let mut world = PetWorld::new(PhysicsConfig::default(), 42);
    let pid = world.spawn_pet(
        "Bunny".to_string(),
        SpeciesId::Bunny,
        "classic_white".to_string(),
        AccessoryId::None,
        &bounds,
    );

    let mut out = Vec::new();
    let pet = world.get_pet_mut(pid).unwrap();
    fsm::trigger_pet(pet, 2.0, &mut out);
    assert_eq!(pet.state, PetState::Petting);
    assert!(out.iter().any(|p| p.kind == ParticleKind::Heart));

    out.clear();
    fsm::trigger_feed(pet, 2.0, &mut out);
    assert_eq!(pet.state, PetState::Eat);
    assert!(
        out.iter()
            .any(|p| matches!(&p.kind, ParticleKind::Text(t) if t == "crunch!"))
    );

    fsm::trigger_sleep(pet);
    assert_eq!(pet.state, PetState::Sleep);

    out.clear();
    pet.on_ground = true;
    fsm::trigger_play(pet, &PhysicsConfig::default(), &mut out);
    assert_eq!(pet.state, PetState::Play);
    assert!(out.iter().any(|p| p.kind == ParticleKind::Ball));
}

#[test]
fn strict_four_sided_clamping_and_extreme_values() {
    let bounds = VirtualBounds::from_local_size(800.0, 600.0, 40.0);
    let mut world = PetWorld::new(PhysicsConfig::default(), 7);
    let pid = world.spawn_pet(
        "Bunny".to_string(),
        SpeciesId::Bunny,
        "classic_white".to_string(),
        AccessoryId::None,
        &bounds,
    );

    // Drag outside all four edges and toss with huge velocity
    let pet = world.get_pet_mut(pid).unwrap();
    pet.x = -5000.0;
    pet.y = -5000.0;
    clamp_pet_to_bounds(pet, &bounds, 2.0);
    assert_eq!(pet.x, 0.0);
    assert_eq!(pet.y, 0.0);

    pet.x = 50000.0;
    pet.y = 50000.0;
    clamp_pet_to_bounds(pet, &bounds, 2.0);
    assert!(pet.x <= bounds.right() - 64.0 + 0.001);
    assert!(pet.y <= bounds.bottom() - 64.0 + 0.001);

    // NaN / Inf resilience
    pet.x = f32::NAN;
    pet.y = f32::INFINITY;
    pet.vx = f32::NEG_INFINITY;
    pet.vy = f32::NAN;
    world.step(f32::NAN, &bounds, None);
    world.step(0.05, &bounds, None);
    let pet = world.get_pet(pid).unwrap();
    assert!(pet.x.is_finite() && pet.y.is_finite());
    assert!(pet.vx.is_finite() && pet.vy.is_finite());
    assert!(pet.x >= bounds.x && pet.x <= bounds.right() - 64.0 + 0.001);
    assert!(pet.y >= bounds.y && pet.y <= bounds.bottom() - 64.0 + 0.001);
}

#[test]
fn multi_monitor_negative_coords_and_dpi_scales() {
    let monitors = vec![
        MonitorRect {
            name: "Left".to_string(),
            x: -1920.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
            work_x: -1920.0,
            work_y: 0.0,
            work_width: 1920.0,
            work_height: 1040.0,
            scale_factor: 1.5,
            is_primary: false,
        },
        MonitorRect {
            name: "Primary".to_string(),
            x: 0.0,
            y: 0.0,
            width: 2560.0,
            height: 1440.0,
            work_x: 0.0,
            work_y: 0.0,
            work_width: 2560.0,
            work_height: 1392.0,
            scale_factor: 2.0,
            is_primary: true,
        },
    ];
    let bounds = VirtualBounds::from_monitors(&monitors, true);
    assert_eq!(bounds.x, -1920.0);
    assert_eq!(bounds.right(), 2560.0);

    for scale in [1.0f32, 1.25, 1.5, 2.0, 3.0, 4.0] {
        let mut world = PetWorld::new(
            PhysicsConfig {
                scale,
                ..Default::default()
            },
            1,
        );
        let pid = world.spawn_pet(
            "Fox".to_string(),
            SpeciesId::RedFox,
            "autumn_fox".to_string(),
            AccessoryId::None,
            &bounds,
        );
        let p = world.get_pet(pid).unwrap();
        let size = p.pixel_size(scale);
        assert!((size - 32.0 * scale).abs() < 0.01);
        assert!(p.hitbox(scale).contains(p.x + size * 0.5, p.y + size * 0.5));
        assert!(!p.hitbox(scale).contains(p.x - 10.0, p.y - 10.0));
    }
}

#[test]
fn degenerate_tiny_viewport_does_not_panic() {
    let tiny = VirtualBounds::from_local_size(16.0, 16.0, 0.0);
    let mut world = PetWorld::new(PhysicsConfig::default(), 9);
    let pid = world.spawn_pet(
        "Frog".to_string(),
        SpeciesId::Frog,
        "meadow_green".to_string(),
        AccessoryId::None,
        &tiny,
    );
    for _ in 0..100 {
        world.step(0.033, &tiny, None);
    }
    let p = world.get_pet(pid).unwrap();
    assert!(p.x.is_finite() && p.y.is_finite());
}

#[test]
fn particle_pool_is_bounded_over_long_run() {
    let bounds = VirtualBounds::from_local_size(1280.0, 720.0, 40.0);
    let mut world = PetWorld::new(PhysicsConfig::default(), 123);
    for _ in 0..6 {
        world.spawn_pet(
            "Cat".to_string(),
            SpeciesId::Cat,
            "ginger_tabby".to_string(),
            AccessoryId::Bowtie,
            &bounds,
        );
    }
    for step in 0..10_000 {
        if step % 20 == 0 {
            let mut out = Vec::new();
            for p in &mut world.pets {
                fsm::trigger_pet(p, 2.0, &mut out);
            }
            for pt in out {
                world.push_particle(pt);
            }
        }
        world.step(0.016, &bounds, None);
        assert!(world.particles.len() <= MAX_PARTICLES);
    }
}

#[test]
fn corrupted_manifest_and_png_fallback_gracefully() {
    assert!(matches!(
        parse_manifest("{not json"),
        Err(ValidationError::InvalidJson(_))
    ));

    let bad_schema = serde_json::json!({
        "schema_version": 99,
        "id": "bad",
        "name": "Bad",
        "species": "bunny",
        "sprite_sheet": "sheet.png",
        "frame_width": 32,
        "frame_height": 32,
        "animations": { "idle": { "row": 0, "frames": 1, "fps": 2.0 } }
    })
    .to_string();
    assert_eq!(
        parse_manifest(&bad_schema).unwrap_err(),
        ValidationError::UnsupportedSchemaVersion(99)
    );

    let traversal = serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "id": "bad",
        "name": "Bad",
        "species": "bunny",
        "sprite_sheet": "../secret.png",
        "frame_width": 32,
        "frame_height": 32,
        "animations": { "idle": { "row": 0, "frames": 1, "fps": 2.0 } }
    })
    .to_string();
    assert!(matches!(
        parse_manifest(&traversal),
        Err(ValidationError::InvalidSpritePath(_))
    ));

    let dir = unique_temp_dir("corrupt_custom");
    let broken = dir.join("broken_skin");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join("skin.json"), "{ invalid json").unwrap();

    let tiny_png = dir.join("tiny_skin");
    fs::create_dir_all(&tiny_png).unwrap();
    let m = SkinManifest {
        schema_version: SCHEMA_VERSION,
        id: "tiny_skin".to_string(),
        name: "Tiny".to_string(),
        species: "bunny".to_string(),
        author: "Test".to_string(),
        sprite_sheet: "sheet.png".to_string(),
        frame_width: 32,
        frame_height: 32,
        animations: SkinManifest::default_animations(),
    };
    fs::write(
        tiny_png.join("skin.json"),
        serde_json::to_string_pretty(&m).unwrap(),
    )
    .unwrap();
    RgbaImage::new(16, 16)
        .save(tiny_png.join("sheet.png"))
        .unwrap();

    let mgr = AssetManager::new(dir.clone());
    assert_eq!(mgr.errors.len(), 2);
    // Asking for broken skin safely falls back to default Bunny skin
    assert_eq!(mgr.get_skin("broken_skin").manifest.id, "classic_white");
    assert_eq!(mgr.get_skin("tiny_skin").manifest.id, "classic_white");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pixel_editor_draw_fill_undo_redo_and_save_roundtrip() {
    let dir = unique_temp_dir("editor_roundtrip");
    let mut mgr = AssetManager::new(dir.clone());
    let mut editor = PixelEditorState::default();
    editor.skin_name = "Test Mint Bunny".to_string();
    editor.species = SpeciesId::Bunny;
    editor.active_anim = AnimationKind::Idle;
    editor.active_frame = 0;

    editor.tool = EditorTool::Pencil;
    editor.color = [34, 197, 94, 255];
    editor.apply_tool(5, 5, true);
    assert_eq!(
        editor.current_frame_image().get_pixel(5, 5).0,
        [34, 197, 94, 255]
    );

    assert!(editor.undo());
    assert_eq!(editor.current_frame_image().get_pixel(5, 5).0, [0, 0, 0, 0]);
    assert!(editor.redo());
    assert_eq!(
        editor.current_frame_image().get_pixel(5, 5).0,
        [34, 197, 94, 255]
    );

    editor.tool = EditorTool::Fill;
    editor.color = [56, 189, 248, 255];
    editor.apply_tool(0, 0, true);
    assert_eq!(
        editor.current_frame_image().get_pixel(0, 0).0,
        [56, 189, 248, 255]
    );

    let (manifest, sheet) = editor.build_sprite_sheet();
    mgr.save_custom_skin(&manifest, &sheet)
        .expect("Editor skin should save and reload cleanly");
    assert!(mgr.get_skin_exact("test_mint_bunny").is_some());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_config_falls_back_to_default() {
    let dir = unique_temp_dir("corrupt_cfg");
    let cfg_path = dir.join("config.json");
    fs::write(&cfg_path, "not valid json!").unwrap();
    let cfg = AppConfig::load_or_default(&cfg_path);
    assert_eq!(cfg.schema_version, 1);
    assert_eq!(cfg.pets.len(), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn hot_reload_watcher_detects_custom_skin_write() {
    let dir = unique_temp_dir("hot_reload");
    let mut watcher = AssetWatcher::start(&dir);

    let skin_dir = dir.join("live_skin");
    fs::create_dir_all(&skin_dir).unwrap();
    let manifest = SkinManifest {
        schema_version: SCHEMA_VERSION,
        id: "live_skin".to_string(),
        name: "Live Skin".to_string(),
        species: "duck".to_string(),
        author: "Test".to_string(),
        sprite_sheet: "sprite_sheet.png".to_string(),
        frame_width: 32,
        frame_height: 32,
        animations: SkinManifest::default_animations(),
    };
    let sheet = RgbaImage::new(128, 224);
    sheet.save(skin_dir.join("sprite_sheet.png")).unwrap();
    fs::write(
        skin_dir.join("skin.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut saw_reload = false;
    while Instant::now() < deadline {
        if let Some(HotReloadEvent::Reloaded) = watcher.poll() {
            saw_reload = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        saw_reload,
        "Expected hot-reload event after writing custom skin"
    );

    let mgr = AssetManager::new(dir.clone());
    assert!(mgr.get_skin_exact("live_skin").is_some());
    assert!(mgr.errors.is_empty());

    let _ = fs::remove_dir_all(&dir);
}
