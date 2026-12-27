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

        // First skin must be the new Default / Classic Pixel 256x384 multi-frame (6x4) sprite sheet
        let default_skin = skins[0];
        assert!(
            !default_skin.is_retro,
            "Default skin must be new Classic Pixel"
        );
        assert!(
            !default_skin.procedural_anim,
            "Default 6x4 skin must use real sprite frames for {species:?}"
        );
        assert!(
            default_skin.has_baked_fx,
            "Default 6x4 skin must mark baked FX (food/Zzz/hearts) for {species:?}"
        );
        assert_eq!(default_skin.manifest.frame_width, 64);
        assert_eq!(default_skin.manifest.frame_height, 64);
        assert_eq!(default_skin.sheet_width(), 256);
        assert_eq!(default_skin.sheet_height(), 384);
        assert_eq!(default_skin.manifest.name, "Default / Classic Pixel");
        assert_eq!(
            default_skin.sheet().get_pixel(0, 0)[3],
            0,
            "Top-left corner must be transparent"
        );
        for anim in [
            AnimationKind::Idle,
            AnimationKind::Walk,
            AnimationKind::Jump,
            AnimationKind::Eat,
            AnimationKind::Sleep,
            AnimationKind::Pet,
        ] {
            assert_eq!(
                default_skin.clip(anim).frames,
                4,
                "Expected 4 frames for {species:?} {anim:?}"
            );
            assert!(!default_skin.uses_procedural_anim(anim));
        }

        // Old procedural 32x32 sprites must be preserved as Retro / Minimal (V1)
        let retro = skins
            .iter()
            .find(|s| s.is_retro && s.manifest.name == "Retro / Minimal (V1)")
            .unwrap_or_else(|| panic!("Missing Retro / Minimal (V1) skin for {species:?}"));
        assert!(!retro.has_baked_fx);

        for skin in skins {
            validate_manifest_against_sheet(
                &skin.manifest,
                skin.sheet_width(),
                skin.sheet_height(),
            )
            .expect("Built-in skin must pass manifest validation");
        }
    }

    // Verify all 6 species have 7 Classic Pixel multi-frame skins (1 default + 6 new)
    for species in SpeciesId::BUILTIN {
        let classic: Vec<_> = mgr
            .skins_for_species(&species)
            .into_iter()
            .filter(|s| !s.is_retro && !s.is_custom)
            .collect();
        assert_eq!(
            classic.len(),
            7,
            "Expected 7 Classic Pixel multi-frame skins for {species:?}, got {}",
            classic.len()
        );
        for s in classic {
            assert_eq!((s.sheet_width(), s.sheet_height()), (256, 384));
            assert!(!s.procedural_anim && s.has_baked_fx);
        }
    }

    // Verify Cat has Tortoiseshell from raw sheet + Bunny has all 6 multi-frame variants
    let cat_skins: Vec<_> = mgr
        .skins_for_species(&SpeciesId::Cat)
        .into_iter()
        .map(|s| s.manifest.id.clone())
        .collect();
    for expected in [
        "ginger_tabby",
        "cat_tortoiseshell",
        "cat_siamese",
        "cat_calico",
        "cat_black_panther",
        "cat_british_blue",
        "cat_ginger_tiger",
    ] {
        assert!(
            cat_skins.contains(&expected.to_string()),
            "Missing Cat skin {expected}"
        );
    }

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
        "mint_pistachio",
        "galaxy_cosmos",
        "retro_v1_classic_white",
        "retro_v1_wizard_hat",
    ] {
        assert!(
            bunny_skins.contains(&expected.to_string()),
            "Missing Bunny skin {expected}"
        );
    }

    // Verify lazy materialization on palette skins (not yet materialized until accessed)
    let galaxy = mgr.get_skin_exact("galaxy_cosmos").unwrap();
    assert!(!galaxy.is_materialized());
    let g_sheet = galaxy.sheet();
    assert!(galaxy.is_materialized());
    assert_eq!((g_sheet.width(), g_sheet.height()), (256, 384));
    let base_bunny = mgr.get_skin_exact("classic_white").unwrap().sheet();
    assert_ne!(g_sheet.as_raw(), base_bunny.as_raw());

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

#[test]
fn walk_pose_has_tilt_and_no_high_jump_and_jump_state_arcs() {
    // Walk pose must have subtle waddle tilt and tiny step bob (NOT a high hop)
    let walk_a = compute_anim_pose(AnimationKind::Walk, 0.2, 1.0, true);
    let walk_b = compute_anim_pose(AnimationKind::Walk, 0.5, 1.0, true);
    assert!(
        walk_a.offset_y.abs() <= 0.04 && walk_b.offset_y.abs() <= 0.04,
        "Walk must not hop high (got {}, {})",
        walk_a.offset_y,
        walk_b.offset_y
    );
    assert!(
        walk_a.rotation_rad.abs() > 0.01 || walk_b.rotation_rad.abs() > 0.01,
        "Walk must include gentle waddle tilt"
    );

    // Jump state launches upward with takeoff stretch, emits dust, and lands cleanly with squash
    let bounds = VirtualBounds::from_local_size(1280.0, 720.0, 40.0);
    let physics = PhysicsConfig::default();
    let mut world = PetWorld::new(physics.clone(), 99);
    let pid = world.spawn_pet(
        "Bunny".to_string(),
        SpeciesId::Bunny,
        "classic_white".to_string(),
        AccessoryId::None,
        &bounds,
    );
    let floor_y = world.get_pet(pid).unwrap().y;
    let mut out = Vec::new();
    {
        let PetWorld { pets, rng, .. } = &mut world;
        let pet = pets.iter_mut().find(|p| p.id == pid).unwrap();
        fsm::trigger_jump(pet, &physics, rng, &mut out);
        assert_eq!(pet.state, PetState::Jump);
        assert!(pet.vy < -150.0);
        assert!(pet.squash > 1.15);
    }
    assert!(out.iter().any(|p| p.kind == ParticleKind::Dust));

    let mut min_y = floor_y;
    let mut landed = false;
    for _ in 0..120 {
        world.step(0.016, &bounds, None);
        let p = world.get_pet(pid).unwrap();
        min_y = min_y.min(p.y);
        if p.on_ground && p.state == PetState::Idle {
            landed = true;
            break;
        }
    }
    assert!(
        min_y < floor_y - 20.0,
        "Jump must arc upward above the floor"
    );
    assert!(landed, "Jump must land and transition back to Idle");
}

#[test]
fn idle_breathing_and_look_around() {
    let mut min_sy = f32::INFINITY;
    let mut max_sy = f32::NEG_INFINITY;
    for i in 0..60 {
        let pose = compute_anim_pose(AnimationKind::Idle, i as f32 * 0.1, 1.0, true);
        assert_eq!(pose.offset_y, 0.0);
        assert_eq!(pose.rotation_rad, 0.0);
        min_sy = min_sy.min(pose.scale_y);
        max_sy = max_sy.max(pose.scale_y);
    }
    assert!(min_sy >= 0.96 && max_sy <= 1.04 && max_sy > min_sy + 0.03);

    // Idle pet periodically changes facing direction
    let bounds = VirtualBounds::from_local_size(800.0, 600.0, 40.0);
    let physics = PhysicsConfig {
        idle_snooze_timer: 120.0,
        ..Default::default()
    };
    let mut world = PetWorld::new(physics, 7);
    let pid = world.spawn_pet(
        "Cat".to_string(),
        SpeciesId::Cat,
        "ginger_tabby".to_string(),
        AccessoryId::None,
        &bounds,
    );
    let initial_facing = {
        let p = world.get_pet_mut(pid).unwrap();
        p.state = PetState::Idle;
        p.state_timer = 30.0;
        p.look_cooldown = 0.05;
        p.facing
    };
    let mut saw_flip = false;
    for _ in 0..300 {
        world.step(0.04, &bounds, None);
        if world.get_pet(pid).unwrap().facing != initial_facing {
            saw_flip = true;
            break;
        }
    }
    assert!(saw_flip, "Idle pet should periodically look around");
}

#[test]
fn x11_shape_throttling_logic() {
    use pawsel::platform::{SHAPE_MIN_INTERVAL, should_update_input_shape};

    let base = [(100, 100, 72, 72)];
    // First call must always update
    assert!(should_update_input_shape(
        false,
        false,
        false,
        (1920, 1080),
        (1920, 1080),
        &[],
        &base,
        Duration::ZERO
    ));
    // Tiny movement (<5 px) even after interval must NOT update
    assert!(!should_update_input_shape(
        true,
        false,
        false,
        (1920, 1080),
        (1920, 1080),
        &base,
        &[(103, 102, 72, 72)],
        SHAPE_MIN_INTERVAL + Duration::from_millis(10)
    ));
    // Large movement (>=5 px) BEFORE interval must NOT update
    assert!(!should_update_input_shape(
        true,
        false,
        false,
        (1920, 1080),
        (1920, 1080),
        &base,
        &[(112, 100, 72, 72)],
        Duration::from_millis(16)
    ));
    // Large movement (>=5 px) AT/AFTER interval MUST update
    assert!(should_update_input_shape(
        true,
        false,
        false,
        (1920, 1080),
        (1920, 1080),
        &base,
        &[(105, 100, 72, 72)],
        SHAPE_MIN_INTERVAL
    ));
    // Drag mode toggle or pet count change updates immediately
    assert!(should_update_input_shape(
        true,
        false,
        true,
        (1920, 1080),
        (1920, 1080),
        &base,
        &base,
        Duration::ZERO
    ));
    assert!(should_update_input_shape(
        true,
        false,
        false,
        (1920, 1080),
        (1920, 1080),
        &base,
        &[(100, 100, 72, 72), (200, 100, 72, 72)],
        Duration::ZERO
    ));
}

#[test]
fn single_frame_png_import_and_corrupt_rejection() {
    let dir = unique_temp_dir("png_import");
    let mut mgr = AssetManager::new(dir.clone());

    // 64x64 single-frame sprite must import as 1 frame with procedural animation enabled
    let single = dir.join("my_hero.png");
    RgbaImage::new(64, 64).save(&single).unwrap();
    let id = mgr
        .import_sprite_file(&single)
        .expect("64x64 single-frame PNG should import cleanly");
    let skin = mgr.get_skin_exact(&id).expect("Imported skin must exist");
    assert_eq!(skin.manifest.frame_width, 64);
    assert_eq!(skin.manifest.frame_height, 64);
    assert!(skin.uses_procedural_anim(AnimationKind::Walk));
    assert!(skin.uses_procedural_anim(AnimationKind::Jump));

    // Corrupt/empty PNG must return Err without panicking
    let corrupt = dir.join("broken.png");
    fs::write(&corrupt, b"not a png").unwrap();
    assert!(mgr.import_sprite_file(&corrupt).is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn all_six_species_24_frames_and_jump_phases() {
    use pawsel::ui::sprite_render::jump_phase_frame;

    let dir = unique_temp_dir("all_frames");
    let mgr = AssetManager::new(dir.clone());
    let anims = [
        AnimationKind::Idle,
        AnimationKind::Walk,
        AnimationKind::Jump,
        AnimationKind::Eat,
        AnimationKind::Sleep,
        AnimationKind::Pet,
    ];

    // Check all 192 frames across all 8 default species
    for sp in SpeciesId::BUILTIN {
        let skin = mgr.get_skin_exact(sp.default_skin_id()).unwrap();
        for anim in anims {
            let is_centered_flight = (sp == SpeciesId::Parrot && anim == AnimationKind::Jump)
                || (sp == SpeciesId::Bee && anim != AnimationKind::Sleep);
            for f in 0..4u32 {
                let frame = skin.extract_frame(anim, f);
                assert_eq!((frame.width(), frame.height()), (64, 64));
                assert_eq!(
                    frame.get_pixel(0, 0)[3],
                    0,
                    "{sp:?} {anim:?} frame {f} must have transparent corner"
                );
                let mut bottom_y = None;
                for y in (0..64).rev() {
                    if (0..64).any(|x| frame.get_pixel(x, y)[3] > 0) {
                        bottom_y = Some(y + 1);
                        break;
                    }
                }
                let by = bottom_y.unwrap_or_else(|| panic!("{sp:?} {anim:?} frame {f} is empty"));
                if is_centered_flight {
                    assert!(
                        (2..=62).contains(&by),
                        "{sp:?} {anim:?} frame {f} bottom={by} (expected centered 2..=62)"
                    );
                } else {
                    assert!(
                        (61..=62).contains(&by),
                        "{sp:?} {anim:?} frame {f} bottom={by} (expected 61..=62)"
                    );
                }
            }
        }
    }

    // Verify jump phase mapping
    assert_eq!(jump_phase_frame(-200.0, true, 1.58, true), 0);
    assert_eq!(jump_phase_frame(-180.0, false, 1.40, true), 1);
    assert_eq!(jump_phase_frame(10.0, false, 1.20, true), 2);
    assert_eq!(jump_phase_frame(200.0, false, 0.90, true), 3);

    // Verify has_baked_fx suppresses duplicate Zzz and Heart particles
    let bounds = VirtualBounds::from_local_size(800.0, 600.0, 0.0);
    let mut world = PetWorld::new(PhysicsConfig::default(), 5);
    let pid = world.spawn_pet(
        "Bunny".to_string(),
        SpeciesId::Bunny,
        "classic_white".to_string(),
        AccessoryId::None,
        &bounds,
    );
    let mut out = Vec::new();
    {
        let pet = world.get_pet_mut(pid).unwrap();
        pet.has_baked_fx = true;
        fsm::trigger_pet(pet, 2.0, &mut out);
        assert!(!out.iter().any(|p| p.kind == ParticleKind::Heart));
        fsm::trigger_sleep(pet);
    }
    world.step(0.05, &bounds, None);
    assert!(
        !world.particles.iter().any(|p| p.kind == ParticleKind::Zzz),
        "Baked FX skin must not spawn duplicate Zzz particles"
    );

    // Verify all 6 species' Walk frames are genuinely distinct and accessory anchors stay in bounds
    for sp in SpeciesId::BUILTIN {
        let skin = mgr.get_skin_exact(sp.default_skin_id()).unwrap();
        let w0 = skin.extract_frame(AnimationKind::Walk, 0);
        let w1 = skin.extract_frame(AnimationKind::Walk, 1);
        let w2 = skin.extract_frame(AnimationKind::Walk, 2);
        let w3 = skin.extract_frame(AnimationKind::Walk, 3);
        assert_ne!(w0.as_raw(), w1.as_raw(), "{sp:?} Walk 0 vs 1 must differ");
        assert_ne!(w1.as_raw(), w2.as_raw(), "{sp:?} Walk 1 vs 2 must differ");
        assert_ne!(w2.as_raw(), w3.as_raw(), "{sp:?} Walk 2 vs 3 must differ");
        for anim in anims {
            for acc in AccessoryId::ALL {
                if acc == AccessoryId::None {
                    continue;
                }
                let a = pawsel::assets::accessory_anchor_for_skin(&sp, acc, anim, true);
                assert!(
                    (0.1..=0.9).contains(&a.rel_x)
                        && (0.05..=0.95).contains(&a.rel_y)
                        && (0.15..=0.8).contains(&a.rel_size),
                    "Out-of-bounds anchor for {sp:?} {anim:?} {acc:?}: {a:?}"
                );
            }
        }
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn palette_skins_differ_and_optional_qa_sheet() {
    let dir = unique_temp_dir("palette_qa");
    let mgr = AssetManager::new(dir.clone());
    let qa_dir = std::env::var_os("PAWSEL_QA_DIR").map(PathBuf::from);
    let tile = 64u32;
    let mut qa_img = qa_dir
        .as_ref()
        .map(|_| RgbaImage::new(7 * 2 * tile, SpeciesId::BUILTIN.len() as u32 * tile));

    for (si, sp) in SpeciesId::BUILTIN.iter().enumerate() {
        let base = mgr.get_skin_exact(sp.default_skin_id()).unwrap().sheet();
        let classic: Vec<_> = mgr
            .skins_for_species(sp)
            .into_iter()
            .filter(|s| !s.is_retro && !s.is_custom)
            .collect();
        assert_eq!(classic.len(), 7);
        for (ci, skin) in classic.iter().enumerate() {
            let sheet = skin.sheet();
            if skin.manifest.id != sp.default_skin_id() {
                assert_ne!(
                    sheet.as_raw(),
                    base.as_raw(),
                    "Skin {} must differ from base {}",
                    skin.manifest.id,
                    sp.default_skin_id()
                );
            }
            if let Some(ref mut canvas) = qa_img {
                let idle = skin.extract_frame(AnimationKind::Idle, 0);
                let eat = skin.extract_frame(AnimationKind::Eat, 1);
                let ox = (ci as u32) * 2 * tile;
                let oy = (si as u32) * tile;
                for y in 0..tile {
                    for x in 0..tile {
                        canvas.put_pixel(ox + x, oy + y, *idle.get_pixel(x, y));
                        canvas.put_pixel(ox + tile + x, oy + y, *eat.get_pixel(x, y));
                    }
                }
            }
        }
    }

    if let (Some(out_dir), Some(img)) = (qa_dir, qa_img) {
        fs::create_dir_all(&out_dir).unwrap();
        img.save(out_dir.join("qa_all_skins_idle_eat.png")).unwrap();
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn props_and_interaction_sprites_embedded_for_all_species() {
    let dir = unique_temp_dir("props_interactions");
    let mgr = AssetManager::new(dir.clone());
    for sp in SpeciesId::BUILTIN {
        for (kind, img_opt) in [
            ("litter", mgr.litter_prop_image(&sp)),
            ("grab", mgr.cursor_grab_image(&sp)),
            ("chase", mgr.cursor_chase_image(&sp)),
            ("litter_use", mgr.litter_use_image(&sp)),
        ] {
            let img = img_opt.unwrap_or_else(|| panic!("Missing {kind} sprite for {sp:?}"));
            assert_eq!((img.width(), img.height()), (64, 64));
            assert_eq!(
                img.get_pixel(0, 0)[3],
                0,
                "{kind} sprite for {sp:?} must have transparent top-left corner"
            );
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn parrot_and_bee_flight_and_sleep_props() {
    let bounds = VirtualBounds::from_local_size(1280.0, 720.0, 40.0);
    let mut world = PetWorld::new(PhysicsConfig::default(), 77);

    let bee_id = world.spawn_pet(
        "Bee".to_string(),
        SpeciesId::Bee,
        "honey_bee".to_string(),
        AccessoryId::None,
        &bounds,
    );
    let parrot_id = world.spawn_pet(
        "Parrot".to_string(),
        SpeciesId::Parrot,
        "emerald_parrot".to_string(),
        AccessoryId::None,
        &bounds,
    );

    // Bee spawns airborne and ignores gravity
    {
        let bee = world.get_pet(bee_id).unwrap();
        assert_eq!(bee.state, PetState::Fly);
        assert!(!bee.on_ground);
        assert!(bee.y < bounds.floor_y - 100.0);
    }
    for _ in 0..40 {
        world.step(0.03, &bounds, None);
    }
    assert!(
        !world.get_pet(bee_id).unwrap().on_ground,
        "Bee must stay airborne (ignore gravity)"
    );

    // Trigger sleep for both -> Beehive at top corner for Bee, perch for Parrot
    {
        let PetWorld {
            pets, rng, props, ..
        } = &mut world;
        for pet in pets.iter_mut() {
            fsm::trigger_sleep_with_bounds(pet, &bounds, 2.0, rng, props);
        }
    }
    assert!(
        world
            .props
            .iter()
            .any(|p| p.pet_id == bee_id && p.is_sleep_prop && p.y < 30.0),
        "Bee must spawn beehive in top corner"
    );
    assert!(
        world
            .props
            .iter()
            .any(|p| p.pet_id == parrot_id && p.is_sleep_prop),
        "Parrot must spawn sleep perch"
    );

    // Step until Bee enters hive and emits Zzz
    let mut saw_zzz = false;
    for _ in 0..400 {
        world.step(0.03, &bounds, None);
        if world.particles.iter().any(|p| p.kind == ParticleKind::Zzz) {
            saw_zzz = true;
            break;
        }
    }
    assert!(
        saw_zzz,
        "Sleeping Bee/Parrot should emit Zzz from sleep prop"
    );
}

#[test]
fn cursor_chase_grab_and_release_per_species() {
    let bounds = VirtualBounds::from_local_size(1280.0, 720.0, 40.0);

    // Ground-only non-climbers (Bunny, Dog, RedFox, Duck) must NEVER latch onto side walls
    for sp in [
        SpeciesId::Bunny,
        SpeciesId::Dog,
        SpeciesId::RedFox,
        SpeciesId::Duck,
    ] {
        let mut world = PetWorld::new(PhysicsConfig::default(), 13);
        let pid = world.spawn_pet(
            sp.display_name(),
            sp.clone(),
            sp.default_skin_id().to_string(),
            AccessoryId::None,
            &bounds,
        );
        {
            let PetWorld { pets, rng, .. } = &mut world;
            let pet = pets.iter_mut().find(|p| p.id == pid).unwrap();
            pet.x = bounds.x + 2.0; // right at left wall
            fsm::trigger_chase_cursor(pet, rng);
        }
        let high_cursor = Some((bounds.x + 12.0, bounds.y + 120.0));
        for _ in 0..40 {
            world.step(0.03, &bounds, high_cursor);
            assert!(
                world.get_pet(pid).unwrap().wall_climb_side.is_none(),
                "{sp:?} must NOT climb vertical walls"
            );
        }
    }

    // Cat and Frog CAN climb side walls for a high cursor near the wall
    for sp in [SpeciesId::Cat, SpeciesId::Frog] {
        let mut world = PetWorld::new(PhysicsConfig::default(), 19);
        let pid = world.spawn_pet(
            sp.display_name(),
            sp.clone(),
            sp.default_skin_id().to_string(),
            AccessoryId::None,
            &bounds,
        );
        {
            let PetWorld { pets, rng, .. } = &mut world;
            let pet = pets.iter_mut().find(|p| p.id == pid).unwrap();
            pet.x = bounds.x + 2.0;
            fsm::trigger_chase_cursor(pet, rng);
        }
        let high_cursor = Some((bounds.x + 12.0, bounds.y + 120.0));
        let mut climbed = false;
        for _ in 0..30 {
            world.step(0.03, &bounds, high_cursor);
            if world.get_pet(pid).unwrap().wall_climb_side.is_some() {
                climbed = true;
                break;
            }
        }
        assert!(climbed, "{sp:?} should climb side wall for high cursor");
    }

    // GrabCursor catches on contact and releases immediately on sharp mouse movement
    let mut world = PetWorld::new(PhysicsConfig::default(), 23);
    let pid = world.spawn_pet(
        "Bee".to_string(),
        SpeciesId::Bee,
        "honey_bee".to_string(),
        AccessoryId::None,
        &bounds,
    );
    let (cx, cy) = {
        let PetWorld { pets, rng, .. } = &mut world;
        let pet = pets.iter_mut().find(|p| p.id == pid).unwrap();
        fsm::trigger_chase_cursor(pet, rng);
        (pet.x + 32.0, pet.y + 32.0)
    };
    world.step(0.03, &bounds, Some((cx, cy)));
    assert_eq!(world.get_pet(pid).unwrap().state, PetState::GrabCursor);
    let first_warp = world
        .desired_cursor_warp
        .expect("GrabCursor must emit desired_cursor_warp");
    // Next frame keeps cursor at the warped position -> pet keeps dragging it away
    world.step(0.03, &bounds, Some(first_warp));
    assert_eq!(world.get_pet(pid).unwrap().state, PetState::GrabCursor);
    let second_warp = world
        .desired_cursor_warp
        .expect("GrabCursor must keep updating desired_cursor_warp");
    assert_ne!(
        first_warp, second_warp,
        "Pet should drag the OS cursor to a new position"
    );
    // Sudden large user pull (> GRAB_RESISTANCE_THRESHOLD_PX) -> release immediately
    world.step(0.03, &bounds, Some((second_warp.0 + 120.0, second_warp.1)));
    assert_ne!(
        world.get_pet(pid).unwrap().state,
        PetState::GrabCursor,
        "User pulling mouse past resistance threshold must release GrabCursor"
    );
    assert!(
        world.desired_cursor_warp.is_none(),
        "desired_cursor_warp must clear on release"
    );

    // Timeout (2.5–3.5s) must auto-release GrabCursor even if user does not resist
    let p_timeout = {
        let PetWorld { pets, rng, .. } = &mut world;
        let pet = pets.iter_mut().find(|p| p.id == pid).unwrap();
        fsm::trigger_chase_cursor(pet, rng);
        (pet.x + 32.0, pet.y + 32.0)
    };
    world.step(0.03, &bounds, Some(p_timeout));
    assert_eq!(world.get_pet(pid).unwrap().state, PetState::GrabCursor);
    let mut released_by_timeout = false;
    for _ in 0..160 {
        let cur = world.desired_cursor_warp.unwrap_or((cx, cy));
        world.step(0.03, &bounds, Some(cur));
        if world.get_pet(pid).unwrap().state != PetState::GrabCursor {
            released_by_timeout = true;
            break;
        }
    }
    assert!(
        released_by_timeout,
        "GrabCursor must auto-release after max hold duration"
    );

    // Esc / mouse click force_release_grab must immediately release GrabCursor
    let p_esc = {
        let PetWorld { pets, rng, .. } = &mut world;
        let pet = pets.iter_mut().find(|p| p.id == pid).unwrap();
        fsm::trigger_chase_cursor(pet, rng);
        (pet.x + 32.0, pet.y + 32.0)
    };
    world.step(0.03, &bounds, Some(p_esc));
    assert_eq!(world.get_pet(pid).unwrap().state, PetState::GrabCursor);
    let cur = world.desired_cursor_warp.unwrap_or((cx, cy));
    world.step_with_input(0.03, &bounds, Some(cur), true);
    assert_ne!(
        world.get_pet(pid).unwrap().state,
        PetState::GrabCursor,
        "Esc or mouse click must immediately release GrabCursor"
    );
    assert!(world.desired_cursor_warp.is_none());
}

#[test]
fn use_litter_full_lifecycle_and_fadeout() {
    use pawsel::sim::LitterPhase;

    let bounds = VirtualBounds::from_local_size(1280.0, 720.0, 40.0);
    let mut world = PetWorld::new(PhysicsConfig::default(), 31);
    let pid = world.spawn_pet(
        "Cat".to_string(),
        SpeciesId::Cat,
        "ginger_tabby".to_string(),
        AccessoryId::None,
        &bounds,
    );
    {
        let PetWorld {
            pets, rng, props, ..
        } = &mut world;
        let pet = pets.iter_mut().find(|p| p.id == pid).unwrap();
        fsm::trigger_use_litter(pet, &bounds, 2.0, rng, props);
    }
    assert_eq!(world.get_pet(pid).unwrap().state, PetState::UseLitter);
    assert_eq!(world.props.len(), 1);

    let mut saw_interacting = false;
    let mut saw_leaving = false;
    for _ in 0..500 {
        world.step(0.03, &bounds, None);
        let p = world.get_pet(pid).unwrap();
        if p.state == PetState::UseLitter && p.litter_phase == LitterPhase::Interacting {
            saw_interacting = true;
        }
        if p.state == PetState::UseLitter && p.litter_phase == LitterPhase::Leaving {
            saw_leaving = true;
        }
        if world.props.is_empty() {
            break;
        }
    }
    assert!(
        saw_interacting,
        "Pet must reach Interacting phase at litter"
    );
    assert!(saw_leaving, "Pet must transition to Leaving phase");
    assert!(
        world.props.is_empty(),
        "Litter prop must fade out and be removed after use"
    );
}

#[test]
fn layered_litter_preserves_pet_visibility_except_bee_and_cursor_anchors_mirror() {
    use pawsel::sim::{Facing, LitterPhase};
    use pawsel::ui::sprite_render::pixel_cursor_anchor;

    let bounds = VirtualBounds::from_local_size(1280.0, 720.0, 40.0);

    // Non-Bee species stay visible (hide_separate_pet == false) in their own active skin
    for (sp, skin_id) in [
        (SpeciesId::Cat, "cat_tortoiseshell"),
        (SpeciesId::RedFox, "arctic_fox"),
        (SpeciesId::Parrot, "emerald_parrot"),
    ] {
        let mut world = PetWorld::new(PhysicsConfig::default(), 41);
        let pid = world.spawn_pet(
            sp.display_name(),
            sp.clone(),
            skin_id.to_string(),
            AccessoryId::None,
            &bounds,
        );
        {
            let PetWorld {
                pets, rng, props, ..
            } = &mut world;
            let pet = pets.iter_mut().find(|p| p.id == pid).unwrap();
            fsm::trigger_use_litter(pet, &bounds, 2.0, rng, props);
        }
        let mut saw_interacting = false;
        for _ in 0..300 {
            world.step(0.03, &bounds, None);
            let p = world.get_pet(pid).unwrap();
            if p.state == PetState::UseLitter && p.litter_phase == LitterPhase::Interacting {
                saw_interacting = true;
                assert_eq!(p.skin_id, skin_id);
                let prop = world.props.iter().find(|pr| pr.pet_id == pid).unwrap();
                assert!(
                    !prop.hide_separate_pet,
                    "{sp:?} must stay visible over empty prop so active skin is preserved"
                );
                break;
            }
        }
        assert!(
            saw_interacting,
            "{sp:?} should reach UseLitter::Interacting"
        );
    }

    // Bee hides inside the beehive during both UseLitter::Interacting and Sleep
    {
        let mut world = PetWorld::new(PhysicsConfig::default(), 43);
        let bee_id = world.spawn_pet(
            "Bee".to_string(),
            SpeciesId::Bee,
            "honey_bee".to_string(),
            AccessoryId::None,
            &bounds,
        );
        {
            let PetWorld {
                pets, rng, props, ..
            } = &mut world;
            let bee = pets.iter_mut().find(|p| p.id == bee_id).unwrap();
            fsm::trigger_use_litter(bee, &bounds, 2.0, rng, props);
        }
        let mut bee_hid_litter = false;
        for _ in 0..300 {
            world.step(0.03, &bounds, None);
            let p = world.get_pet(bee_id).unwrap();
            if p.state == PetState::UseLitter && p.litter_phase == LitterPhase::Interacting {
                let prop = world.props.iter().find(|pr| pr.pet_id == bee_id).unwrap();
                assert!(prop.hide_separate_pet, "Bee should hide inside its hive");
                bee_hid_litter = true;
                break;
            }
        }
        assert!(bee_hid_litter);

        {
            let PetWorld {
                pets, rng, props, ..
            } = &mut world;
            let bee = pets.iter_mut().find(|p| p.id == bee_id).unwrap();
            fsm::trigger_sleep_with_bounds(bee, &bounds, 2.0, rng, props);
        }
        let mut bee_hid_sleep = false;
        for _ in 0..300 {
            world.step(0.03, &bounds, None);
            let p = world.get_pet(bee_id).unwrap();
            if p.state == PetState::Sleep && p.sleep_at_home {
                let prop = world
                    .props
                    .iter()
                    .find(|pr| pr.pet_id == bee_id && pr.is_sleep_prop)
                    .unwrap();
                assert!(prop.hide_separate_pet, "Sleeping Bee should hide in hive");
                bee_hid_sleep = true;
                break;
            }
        }
        assert!(bee_hid_sleep);
    }

    // Parrot stays visible sleeping on its perch
    {
        let mut world = PetWorld::new(PhysicsConfig::default(), 47);
        let parrot_id = world.spawn_pet(
            "Parrot".to_string(),
            SpeciesId::Parrot,
            "emerald_parrot".to_string(),
            AccessoryId::None,
            &bounds,
        );
        {
            let PetWorld {
                pets, rng, props, ..
            } = &mut world;
            let parrot = pets.iter_mut().find(|p| p.id == parrot_id).unwrap();
            fsm::trigger_sleep_with_bounds(parrot, &bounds, 2.0, rng, props);
        }
        let mut parrot_visible_sleep = false;
        for _ in 0..300 {
            world.step(0.03, &bounds, None);
            let p = world.get_pet(parrot_id).unwrap();
            if p.state == PetState::Sleep && p.sleep_at_home {
                let prop = world
                    .props
                    .iter()
                    .find(|pr| pr.pet_id == parrot_id && pr.is_sleep_prop)
                    .unwrap();
                assert!(
                    !prop.hide_separate_pet,
                    "Sleeping Parrot must stay visible on its perch"
                );
                parrot_visible_sleep = true;
                break;
            }
        }
        assert!(parrot_visible_sleep);
    }

    // Grabbed pixel cursor anchors mirror symmetrically for every built-in species
    for sp in SpeciesId::BUILTIN {
        let left = pixel_cursor_anchor(&sp, Facing::Left);
        let right = pixel_cursor_anchor(&sp, Facing::Right);
        assert!(
            ((left.0 + right.0) - 1.0).abs() < 1e-4,
            "Cursor anchor X did not mirror for {sp:?}: left={left:?}, right={right:?}"
        );
        assert!(
            (left.1 - right.1).abs() < 1e-4,
            "Cursor anchor Y changed on flip for {sp:?}: left={left:?}, right={right:?}"
        );
    }
}

#[test]
fn accessory_anchors_calibration_and_qa_sheet() {
    use image::{Rgba, imageops};
    use pawsel::assets::{
        accessory_anchor_for_skin_id, animation_anchor_delta, mirror_anchor_x_64,
        should_hide_accessory, species_base_anchors,
    };

    // Exact 64x64 horizontal mirroring
    assert!((mirror_anchor_x_64(21.0, false) - 21.0).abs() < 1e-4);
    assert!((mirror_anchor_x_64(21.0, true) - 43.0).abs() < 1e-4);
    assert!((mirror_anchor_x_64(32.0, true) - 32.0).abs() < 1e-4);

    // Hide Glasses / Backpack / Bowtie during Sleep; keep hats visible
    for acc in [
        AccessoryId::Glasses,
        AccessoryId::Backpack,
        AccessoryId::Bowtie,
    ] {
        assert!(should_hide_accessory(acc, AnimationKind::Sleep, false));
        assert!(!should_hide_accessory(acc, AnimationKind::Idle, false));
        assert!(!should_hide_accessory(acc, AnimationKind::Walk, false));
    }
    for acc in [
        AccessoryId::WizardHat,
        AccessoryId::StrawHat,
        AccessoryId::Crown,
    ] {
        assert!(!should_hide_accessory(acc, AnimationKind::Sleep, false));
        assert!(should_hide_accessory(acc, AnimationKind::Sleep, true));
    }

    let anims = [
        AnimationKind::Idle,
        AnimationKind::Walk,
        AnimationKind::Jump,
        AnimationKind::Eat,
        AnimationKind::Sleep,
        AnimationKind::Pet,
    ];
    for sp in SpeciesId::BUILTIN {
        let base = species_base_anchors(&sp);
        assert!(base.scale > 0.6 && base.scale < 1.3);
        for anim in anims {
            let delta = animation_anchor_delta(&sp, anim);
            assert!(
                delta.dx.is_finite()
                    && delta.dy.is_finite()
                    && delta.back_dx.is_finite()
                    && delta.back_dy.is_finite()
            );
            for acc in AccessoryId::ALL {
                if acc == AccessoryId::None {
                    continue;
                }
                let a = accessory_anchor_for_skin_id(&sp, sp.default_skin_id(), acc, anim, true);
                assert!((0.08..=0.92).contains(&a.rel_x));
                assert!((0.05..=0.95).contains(&a.rel_y));
                assert!((0.15..=0.80).contains(&a.rel_size));
            }
        }
    }

    let Some(out_dir) = std::env::var_os("PAWSEL_QA_DIR").map(PathBuf::from) else {
        return;
    };
    fs::create_dir_all(&out_dir).unwrap();

    let dir = unique_temp_dir("acc_qa");
    let mgr = AssetManager::new(dir.clone());

    let alpha_blit = |dst: &mut RgbaImage, src: &RgbaImage, ox: i32, oy: i32| {
        for y in 0..src.height() {
            for x in 0..src.width() {
                let spx = *src.get_pixel(x, y);
                if spx[3] == 0 {
                    continue;
                }
                let dx = ox + x as i32;
                let dy = oy + y as i32;
                if dx < 0 || dy < 0 || dx >= dst.width() as i32 || dy >= dst.height() as i32 {
                    continue;
                }
                let dpx = *dst.get_pixel(dx as u32, dy as u32);
                let sa = spx[3] as f32 / 255.0;
                let da = dpx[3] as f32 / 255.0;
                let out_a = sa + da * (1.0 - sa);
                if out_a <= 0.001 {
                    continue;
                }
                let blend = |sc: u8, dc: u8| {
                    ((sc as f32 * sa + dc as f32 * da * (1.0 - sa)) / out_a)
                        .round()
                        .clamp(0.0, 255.0) as u8
                };
                dst.put_pixel(
                    dx as u32,
                    dy as u32,
                    Rgba([
                        blend(spx[0], dpx[0]),
                        blend(spx[1], dpx[1]),
                        blend(spx[2], dpx[2]),
                        (out_a * 255.0).round() as u8,
                    ]),
                );
            }
        }
    };

    let draw_crosshair = |dst: &mut RgbaImage, cx: i32, cy: i32, col: Rgba<u8>| {
        for d in -2..=2 {
            for (x, y) in [(cx + d, cy), (cx, cy + d)] {
                if x >= 0 && y >= 0 && x < dst.width() as i32 && y < dst.height() as i32 {
                    dst.put_pixel(x as u32, y as u32, col);
                }
            }
        }
    };

    let render_cell = |sp: &SpeciesId,
                       skin_id: &str,
                       anim: AnimationKind,
                       accs: &[AccessoryId],
                       flip_right: bool,
                       markers: bool|
     -> RgbaImage {
        let mut cell = RgbaImage::from_pixel(64, 64, Rgba([40, 46, 62, 255]));
        let skin = mgr.get_skin_exact(skin_id).unwrap();
        let mut pet = skin.extract_frame(anim, 0);
        if flip_right {
            pet = imageops::flip_horizontal(&pet);
        }
        alpha_blit(&mut cell, &pet, 0, 0);

        for &acc in accs {
            if should_hide_accessory(acc, anim, skin.is_retro) {
                continue;
            }
            let Some(acc_img) = mgr.accessory_image(acc) else {
                continue;
            };
            let anchor = accessory_anchor_for_skin_id(sp, skin_id, acc, anim, true);
            let px_size = (64.0 * anchor.rel_size).round().max(4.0) as u32;
            let mut scaled =
                imageops::resize(acc_img, px_size, px_size, imageops::FilterType::Nearest);
            let flip_u = if acc == AccessoryId::Backpack {
                !flip_right
            } else {
                flip_right
            };
            if flip_u {
                scaled = imageops::flip_horizontal(&scaled);
            }
            let cx = mirror_anchor_x_64(anchor.rel_x * 64.0, flip_right);
            let cy = anchor.rel_y * 64.0;
            alpha_blit(
                &mut cell,
                &scaled,
                (cx - px_size as f32 * 0.5).round() as i32,
                (cy - px_size as f32 * 0.5).round() as i32,
            );
        }

        if markers {
            let b = species_base_anchors(sp);
            let d = animation_anchor_delta(sp, anim);
            let (sdx, sdy) = if skin_id == "cat_tortoiseshell" {
                match anim {
                    AnimationKind::Idle => (-2.5, -2.5),
                    AnimationKind::Walk => (1.0, 1.0),
                    AnimationKind::Eat => (-1.0, -3.0),
                    AnimationKind::Pet => (1.5, -3.5),
                    _ => (0.0, 0.0),
                }
            } else {
                (0.0, 0.0)
            };
            let ex = mirror_anchor_x_64(b.eyes.x + d.dx + sdx, flip_right).round() as i32;
            let ey = (b.eyes.y + d.dy + sdy).round() as i32;
            let bx = mirror_anchor_x_64(b.back.x + d.back_dx + sdx, flip_right).round() as i32;
            let by = (b.back.y + d.back_dy + sdy).round() as i32;
            draw_crosshair(&mut cell, ex, ey, Rgba([56, 238, 255, 255]));
            draw_crosshair(&mut cell, bx, by, Rgba([244, 114, 182, 255]));
        }
        cell
    };

    let rows: Vec<(SpeciesId, &str)> = vec![
        (SpeciesId::Bunny, "classic_white"),
        (SpeciesId::Cat, "ginger_tabby"),
        (SpeciesId::Cat, "cat_tortoiseshell"),
        (SpeciesId::Dog, "golden_shiba"),
        (SpeciesId::RedFox, "autumn_fox"),
        (SpeciesId::Frog, "meadow_green"),
        (SpeciesId::Duck, "sunny_yellow"),
        (SpeciesId::Parrot, "emerald_parrot"),
        (SpeciesId::Bee, "honey_bee"),
    ];

    // Sheet 1: Idle (L, R), Walk (L, R), Idle markers-only
    let zoom = 2u32;
    let tile = 64 * zoom;
    let pad = 6u32;
    let cols1 = 5u32;
    let mut sheet1 = RgbaImage::from_pixel(
        cols1 * (tile + pad) + pad,
        rows.len() as u32 * (tile + pad) + pad,
        Rgba([20, 24, 34, 255]),
    );
    for (ri, (sp, skin_id)) in rows.iter().enumerate() {
        let combos = [
            (
                AnimationKind::Idle,
                vec![AccessoryId::Glasses, AccessoryId::Backpack],
                false,
                false,
            ),
            (
                AnimationKind::Idle,
                vec![AccessoryId::Glasses, AccessoryId::Backpack],
                true,
                false,
            ),
            (
                AnimationKind::Walk,
                vec![AccessoryId::Glasses, AccessoryId::Backpack],
                false,
                false,
            ),
            (
                AnimationKind::Walk,
                vec![AccessoryId::Glasses, AccessoryId::Backpack],
                true,
                false,
            ),
            (AnimationKind::Idle, vec![], false, true),
        ];
        for (ci, (anim, accs, flip, markers)) in combos.iter().enumerate() {
            let cell = render_cell(sp, skin_id, *anim, accs, *flip, *markers);
            let scaled = imageops::resize(&cell, tile, tile, imageops::FilterType::Nearest);
            let ox = (pad + ci as u32 * (tile + pad)) as i32;
            let oy = (pad + ri as u32 * (tile + pad)) as i32;
            alpha_blit(&mut sheet1, &scaled, ox, oy);
        }
    }
    sheet1
        .save(out_dir.join("qa_accessories_idle_walk.png"))
        .unwrap();

    // Sheet 2: WizardHat, StrawHat, Crown, Bowtie (Idle), Jump+Glasses+Backpack, Eat+G+B, Pet+G+B, Sleep+Hat+G+B
    let cols2 = 8u32;
    let mut sheet2 = RgbaImage::from_pixel(
        cols2 * (tile + pad) + pad,
        rows.len() as u32 * (tile + pad) + pad,
        Rgba([20, 24, 34, 255]),
    );
    for (ri, (sp, skin_id)) in rows.iter().enumerate() {
        let combos = [
            (AnimationKind::Idle, vec![AccessoryId::WizardHat]),
            (AnimationKind::Idle, vec![AccessoryId::StrawHat]),
            (AnimationKind::Idle, vec![AccessoryId::Crown]),
            (AnimationKind::Idle, vec![AccessoryId::Bowtie]),
            (
                AnimationKind::Jump,
                vec![AccessoryId::Glasses, AccessoryId::Backpack],
            ),
            (
                AnimationKind::Eat,
                vec![AccessoryId::Glasses, AccessoryId::Backpack],
            ),
            (
                AnimationKind::Pet,
                vec![AccessoryId::Glasses, AccessoryId::Backpack],
            ),
            (
                AnimationKind::Sleep,
                vec![
                    AccessoryId::Crown,
                    AccessoryId::Glasses,
                    AccessoryId::Backpack,
                ],
            ),
        ];
        for (ci, (anim, accs)) in combos.iter().enumerate() {
            let cell = render_cell(sp, skin_id, *anim, accs, false, false);
            let scaled = imageops::resize(&cell, tile, tile, imageops::FilterType::Nearest);
            let ox = (pad + ci as u32 * (tile + pad)) as i32;
            let oy = (pad + ri as u32 * (tile + pad)) as i32;
            alpha_blit(&mut sheet2, &scaled, ox, oy);
        }
    }
    sheet2
        .save(out_dir.join("qa_accessories_all_states.png"))
        .unwrap();

    let _ = fs::remove_dir_all(&dir);
}
