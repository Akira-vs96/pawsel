use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, ColorImage, TextureHandle, TextureOptions, ViewportBuilder, ViewportCommand, ViewportId,
};
use raw_window_handle::HasWindowHandle;

use crate::assets::watcher::{AssetWatcher, HotReloadEvent};
use crate::assets::{AccessoryId, AssetManager, SpeciesId, pixel_art};
use crate::config::{AppConfig, MonitorSelection, SavedPetEntry};
use crate::platform::single_instance::SingleInstanceGuard;
use crate::platform::tray::{TrayAction, TrayController};
use crate::platform::{self, ClickThroughController, SessionBackend};
use crate::sim::{MonitorRect, PetWorld, RectF, VirtualBounds, fsm, physics};
use crate::ui::manager::{self, ManagerAction, ManagerState, ManagerTab};
use crate::ui::overlay::{self, OverlayAction, OverlayInteraction};

pub struct AppOptions {
    pub assets_dir: Option<PathBuf>,
    pub open_manager: bool,
    pub force_wayland: bool,
    pub fps_log: bool,
    pub smoke_test_secs: Option<u64>,
    pub backend: SessionBackend,
    pub single_instance: Option<SingleInstanceGuard>,
}

struct SharedState {
    config: AppConfig,
    assets: AssetManager,
    world: PetWorld,
    manager_state: ManagerState,
    skin_textures: HashMap<String, (u64, TextureHandle)>,
    accessory_textures: HashMap<AccessoryId, TextureHandle>,
    litter_prop_textures: HashMap<SpeciesId, TextureHandle>,
    monitors: Vec<MonitorRect>,
    backend: SessionBackend,
    tray_available: bool,
    pets_visible: bool,
    pending_manager_actions: Vec<ManagerAction>,
    manager_close_requested: bool,
    manager_should_quit: bool,
    overlay_fps: f32,
}

pub struct PawselApp {
    shared: Arc<Mutex<SharedState>>,
    config_path: PathBuf,
    watcher: AssetWatcher,
    single_instance: Option<SingleInstanceGuard>,
    tray: TrayController,
    click_through: ClickThroughController,
    overlay_interaction: OverlayInteraction,
    show_manager: bool,
    manager_icon: Arc<egui::IconData>,
    last_always_on_top_cmd: Option<bool>,
    should_quit: bool,
    last_frame: Instant,
    started_at: Instant,
    smoke_test_secs: Option<u64>,
    fps_log: bool,
    fps_window_start: Instant,
    fps_frame_count: u32,
    fps_log_last: Instant,
    synced_assets_revision: u64,
    hitbox_scratch: Vec<RectF>,
    last_window_bounds: Option<VirtualBounds>,
}

impl PawselApp {
    pub fn new(opts: AppOptions) -> Self {
        let config_path = AppConfig::default_config_path();
        let mut config = AppConfig::load_or_default(&config_path);
        config.system.autostart = platform::is_autostart_enabled();

        let custom_dir = opts
            .assets_dir
            .unwrap_or_else(AppConfig::default_custom_assets_dir);
        let assets = AssetManager::new(custom_dir.clone());
        let watcher = AssetWatcher::start(&custom_dir);

        let backend = opts.backend;
        let monitors = platform::list_monitors();
        let bounds = compute_target_bounds(&monitors, &config);

        let mut world = PetWorld::new(config.physics.clone(), 0x5041_5753_454C_0001);
        for saved in &config.pets {
            world.spawn_pet(
                saved.name.clone(),
                saved.species.clone(),
                saved.skin_id.clone(),
                saved.accessory,
                &bounds,
            );
        }
        if world.pets.is_empty() {
            world.spawn_pet(
                "Bunny".to_string(),
                SpeciesId::Bunny,
                "classic_white".to_string(),
                AccessoryId::None,
                &bounds,
            );
        }
        for pet in &mut world.pets {
            pet.has_baked_fx = assets.get_skin(&pet.skin_id).has_baked_fx;
        }

        let tray = TrayController::new();
        let show_manager = opts.open_manager || !tray.available;
        let icon_img = pixel_art::generate_app_icon(64);
        let manager_icon = Arc::new(egui::IconData {
            rgba: icon_img.into_raw(),
            width: 64,
            height: 64,
        });
        let now = Instant::now();

        log::info!(
            "Pawsel initialized | backend={} | monitors={} | pets={} | tray={}",
            backend.display_name(),
            monitors.len(),
            world.pets.len(),
            tray.available
        );

        let mut manager_state = ManagerState::default();
        if let Some(first) = world.pets.first() {
            manager_state.selected_pet_id = Some(first.id);
            manager_state.selected_species = first.species.clone();
            manager_state.selected_skin_id = first.skin_id.clone();
            manager_state.selected_accessory = first.accessory;
        }

        let shared = Arc::new(Mutex::new(SharedState {
            config,
            assets,
            world,
            manager_state,
            skin_textures: HashMap::new(),
            accessory_textures: HashMap::new(),
            litter_prop_textures: HashMap::new(),
            monitors,
            backend,
            tray_available: tray.available,
            pets_visible: true,
            pending_manager_actions: Vec::new(),
            manager_close_requested: false,
            manager_should_quit: false,
            overlay_fps: 60.0,
        }));

        Self {
            shared,
            config_path,
            watcher,
            single_instance: opts.single_instance,
            tray,
            click_through: ClickThroughController::new(),
            overlay_interaction: OverlayInteraction::default(),
            show_manager,
            manager_icon,
            last_always_on_top_cmd: None,
            should_quit: false,
            last_frame: now,
            started_at: now,
            smoke_test_secs: opts.smoke_test_secs,
            fps_log: opts.fps_log,
            fps_window_start: now,
            fps_frame_count: 0,
            fps_log_last: now,
            synced_assets_revision: 0,
            hitbox_scratch: Vec::with_capacity(8),
            last_window_bounds: Some(bounds),
        }
    }

    fn ensure_textures(&mut self, ctx: &egui::Context, shared: &mut SharedState) {
        let rev = shared.assets.revision();
        upload_needed_textures(ctx, shared, self.show_manager);

        // Prune removed custom skins only when asset revision advances
        if self.synced_assets_revision != rev {
            shared
                .skin_textures
                .retain(|id, _| shared.assets.get_skin_exact(id).is_some());
            self.synced_assets_revision = rev;
        }
    }

    fn persist_config(&self, shared: &mut SharedState) {
        shared.config.pets = shared
            .world
            .pets
            .iter()
            .map(|p| SavedPetEntry {
                name: p.name.clone(),
                species: p.species.clone(),
                skin_id: p.skin_id.clone(),
                accessory: p.accessory,
            })
            .collect();
        if let Err(err) = shared.config.save(&self.config_path) {
            log::warn!("Failed to save config: {err}");
        }
    }

    fn focus_or_open_manager(&mut self, ctx: &egui::Context) {
        let mgr_id = ViewportId::from_hash_of("pawsel_manager");
        if self.show_manager {
            ctx.send_viewport_cmd_to(mgr_id, ViewportCommand::Visible(true));
            ctx.send_viewport_cmd_to(mgr_id, ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd_to(mgr_id, ViewportCommand::Focus);
        } else {
            self.show_manager = true;
        }
    }

    fn handle_tray_actions(&mut self, ctx: &egui::Context, shared: &mut SharedState) {
        while let Some(action) = self.tray.poll() {
            match action {
                TrayAction::OpenManager => {
                    self.focus_or_open_manager(ctx);
                }
                TrayAction::SpawnPet => {
                    let bounds = self.current_local_bounds(None);
                    let sp = shared.manager_state.selected_species.clone();
                    let skin = shared.manager_state.selected_skin_id.clone();
                    let acc = shared.manager_state.selected_accessory;
                    let baked = shared.assets.get_skin(&skin).has_baked_fx;
                    let pid = shared
                        .world
                        .spawn_pet(sp.display_name(), sp, skin, acc, &bounds);
                    if let Some(pet) = shared.world.get_pet_mut(pid) {
                        pet.has_baked_fx = baked;
                    }
                    shared.pets_visible = true;
                    self.persist_config(shared);
                }
                TrayAction::TogglePetsVisible => {
                    shared.pets_visible = !shared.pets_visible;
                }
                TrayAction::PetAll => {
                    let mut out = Vec::new();
                    let scale = shared.world.physics.scale;
                    for pet in &mut shared.world.pets {
                        fsm::trigger_pet(pet, scale, &mut out);
                    }
                    for p in out {
                        shared.world.push_particle(p);
                    }
                }
                TrayAction::FeedAll => {
                    let mut out = Vec::new();
                    let scale = shared.world.physics.scale;
                    for pet in &mut shared.world.pets {
                        fsm::trigger_feed(pet, scale, &mut out);
                    }
                    for p in out {
                        shared.world.push_particle(p);
                    }
                }
                TrayAction::SleepAll => {
                    let bounds = self.current_local_bounds(None);
                    let scale = shared.world.physics.scale;
                    let PetWorld {
                        pets, rng, props, ..
                    } = &mut shared.world;
                    for pet in pets.iter_mut() {
                        fsm::trigger_sleep_with_bounds(pet, &bounds, scale, rng, props);
                    }
                }
                TrayAction::TogglePause => {
                    shared.world.paused = !shared.world.paused;
                }
                TrayAction::Quit => {
                    self.should_quit = true;
                }
            }
        }
    }

    fn handle_hot_reload(&mut self, shared: &mut SharedState) {
        if let Some(evt) = self.watcher.poll() {
            match evt {
                HotReloadEvent::Reloaded => {
                    let reloaded = shared.assets.reload_custom_skins();
                    let msg = if shared.assets.errors.is_empty() {
                        format!("Hot-reloaded {} custom skin(s)", reloaded.len())
                    } else {
                        format!(
                            "Hot-reload completed with {} error(s); invalid skins fell back safely",
                            shared.assets.errors.len()
                        )
                    };
                    log::info!("{msg}");
                    shared.manager_state.hot_reload_log.push(msg.clone());
                    shared.manager_state.status_banner =
                        Some((msg, shared.assets.errors.is_empty()));
                }
                HotReloadEvent::WatcherError(err) => {
                    log::warn!("Hot-reload watcher error: {err}");
                }
            }
        }
    }

    fn handle_overlay_actions(
        &mut self,
        ctx: &egui::Context,
        shared: &mut SharedState,
        actions: Vec<OverlayAction>,
    ) {
        let mut out = Vec::new();
        let scale = shared.world.physics.scale;
        let physics = shared.world.physics.clone();
        for action in actions {
            match action {
                OverlayAction::Pet(id) => {
                    if let Some(pet) = shared.world.get_pet_mut(id) {
                        fsm::trigger_pet(pet, scale, &mut out);
                    }
                }
                OverlayAction::Feed(id) => {
                    if let Some(pet) = shared.world.get_pet_mut(id) {
                        fsm::trigger_feed(pet, scale, &mut out);
                    }
                }
                OverlayAction::Sleep(id) => {
                    let bounds = self.current_local_bounds(None);
                    let PetWorld {
                        pets, rng, props, ..
                    } = &mut shared.world;
                    if let Some(pet) = pets.iter_mut().find(|p| p.id == id) {
                        fsm::trigger_sleep_with_bounds(pet, &bounds, scale, rng, props);
                    }
                }
                OverlayAction::Play(id) => {
                    if let Some(pet) = shared.world.get_pet_mut(id) {
                        fsm::trigger_play(pet, &physics, &mut out);
                    }
                }
                OverlayAction::ChaseCursor(id) => {
                    let PetWorld { pets, rng, .. } = &mut shared.world;
                    if let Some(pet) = pets.iter_mut().find(|p| p.id == id) {
                        fsm::trigger_chase_cursor(pet, rng);
                    }
                }
                OverlayAction::UseLitter(id) => {
                    let bounds = self.current_local_bounds(None);
                    let PetWorld {
                        pets, rng, props, ..
                    } = &mut shared.world;
                    if let Some(pet) = pets.iter_mut().find(|p| p.id == id) {
                        fsm::trigger_use_litter(pet, &bounds, scale, rng, props);
                    }
                }
                OverlayAction::PickUp(id) => {
                    if let Some(pet) = shared.world.get_pet_mut(id) {
                        pet.vy = -physics.jump_height * 0.9;
                        pet.on_ground = false;
                        pet.state = crate::sim::PetState::Fall;
                    }
                }
                OverlayAction::SetAccessory(id, acc) => {
                    let mut updated = false;
                    if let Some(pet) = shared.world.get_pet_mut(id) {
                        pet.accessory = acc;
                        updated = true;
                    }
                    if updated {
                        if shared.manager_state.selected_pet_id == Some(id) {
                            shared.manager_state.selected_accessory = acc;
                        }
                        self.persist_config(shared);
                    }
                }
                OverlayAction::ToggleAlwaysOnTop => {
                    shared.config.system.always_on_top = !shared.config.system.always_on_top;
                    self.persist_config(shared);
                }
                OverlayAction::HidePets => {
                    shared.pets_visible = false;
                }
                OverlayAction::Remove(id) => {
                    if shared.world.pets.len() > 1 {
                        shared.world.remove_pet(id);
                        self.persist_config(shared);
                    }
                }
                OverlayAction::OpenSettings => {
                    self.focus_or_open_manager(ctx);
                }
                OverlayAction::Quit => {
                    self.should_quit = true;
                }
            }
        }
        for p in out {
            shared.world.push_particle(p);
        }
    }

    fn apply_monitor_bounds(&mut self, ctx: &egui::Context, shared: &mut SharedState) {
        shared.monitors = platform::list_monitors();
        let bounds = compute_target_bounds(&shared.monitors, &shared.config);
        let ppp = ctx.pixels_per_point().max(1.0);
        ctx.send_viewport_cmd_to(
            ViewportId::ROOT,
            ViewportCommand::OuterPosition(egui::Pos2::new(bounds.x / ppp, bounds.y / ppp)),
        );
        ctx.send_viewport_cmd_to(
            ViewportId::ROOT,
            ViewportCommand::InnerSize(egui::Vec2::new(
                (bounds.width / ppp).max(320.0),
                (bounds.height / ppp).max(240.0),
            )),
        );
        let local = VirtualBounds::from_local_size(
            (bounds.width / ppp).max(320.0),
            (bounds.height / ppp).max(240.0),
            0.0,
        );
        let scale = shared.world.physics.scale;
        for pet in &mut shared.world.pets {
            physics::clamp_pet_to_bounds(pet, &local, scale);
        }
        self.last_window_bounds = Some(local);
    }

    fn handle_manager_actions(
        &mut self,
        ctx: &egui::Context,
        shared: &mut SharedState,
        actions: Vec<ManagerAction>,
    ) {
        for action in actions {
            match action {
                ManagerAction::SpawnPet {
                    species,
                    skin_id,
                    accessory,
                } => {
                    let bounds = self.current_local_bounds(None);
                    let baked = shared.assets.get_skin(&skin_id).has_baked_fx;
                    if !shared.config.system.multi_pet_mode && !shared.world.pets.is_empty() {
                        if let Some(pet) = shared.world.pets.first_mut() {
                            pet.name = species.display_name();
                            pet.species = species;
                            pet.skin_id = skin_id;
                            pet.accessory = accessory;
                            pet.has_baked_fx = baked;
                        }
                    } else {
                        let pid = shared.world.spawn_pet(
                            species.display_name(),
                            species,
                            skin_id,
                            accessory,
                            &bounds,
                        );
                        if let Some(pet) = shared.world.get_pet_mut(pid) {
                            pet.has_baked_fx = baked;
                        }
                    }
                    shared.pets_visible = true;
                    self.persist_config(shared);
                }
                ManagerAction::RemovePet(id) => {
                    if shared.world.pets.len() > 1 {
                        shared.world.remove_pet(id);
                        self.persist_config(shared);
                    } else {
                        shared.manager_state.status_banner = Some((
                            "At least one pet must stay on the desktop.".to_string(),
                            false,
                        ));
                    }
                }
                ManagerAction::ApplySkin {
                    pet_id,
                    skin_id,
                    accessory,
                } => {
                    let (new_species, baked) = shared
                        .assets
                        .get_skin_exact(&skin_id)
                        .map(|s| (Some(s.species.clone()), s.has_baked_fx))
                        .unwrap_or((None, false));
                    let applied_name = if let Some(pet) = shared.world.get_pet_mut(pet_id) {
                        if let Some(sp) = new_species {
                            if pet.name == pet.species.display_name() {
                                pet.name = sp.display_name();
                            }
                            pet.species = sp;
                        }
                        pet.skin_id = skin_id.clone();
                        pet.accessory = accessory;
                        pet.has_baked_fx = baked;
                        Some(pet.name.clone())
                    } else {
                        None
                    };
                    if let Some(name) = applied_name {
                        self.persist_config(shared);
                        shared.manager_state.status_banner =
                            Some((format!("Applied skin '{skin_id}' to {name}"), true));
                    }
                }
                ManagerAction::SetAccessory { pet_id, accessory } => {
                    if let Some(pet) = shared.world.get_pet_mut(pet_id) {
                        pet.accessory = accessory;
                        self.persist_config(shared);
                    }
                }
                ManagerAction::SaveEditorSkin => {
                    let (manifest, sheet) = shared.manager_state.editor.build_sprite_sheet();
                    let id = manifest.id.clone();
                    match shared.assets.save_custom_skin(&manifest, &sheet) {
                        Ok(dir) => {
                            shared.manager_state.selected_skin_id = id.clone();
                            shared.manager_state.editor.dirty = false;
                            shared.manager_state.editor.status_message =
                                Some((format!("Saved to {} & hot-reloaded!", dir.display()), true));
                            shared
                                .manager_state
                                .hot_reload_log
                                .push(format!("Saved custom skin '{id}'"));
                            if let Some(pid) = shared.manager_state.selected_pet_id
                                && let Some(pet) = shared.world.get_pet_mut(pid)
                            {
                                pet.skin_id = id;
                                pet.has_baked_fx = false;
                            }
                            self.persist_config(shared);
                        }
                        Err(err) => {
                            shared.manager_state.editor.status_message = Some((err, false));
                        }
                    }
                }
                ManagerAction::ImportSpriteFile(path) => {
                    match shared.assets.import_sprite_file(&path) {
                        Ok(id) => {
                            shared.manager_state.selected_skin_id = id.clone();
                            shared.manager_state.status_banner =
                                Some((format!("Imported custom skin '{id}' successfully!"), true));
                        }
                        Err(err) => {
                            shared.manager_state.status_banner =
                                Some((format!("Import failed: {err}"), false));
                        }
                    }
                }
                ManagerAction::OpenSkinsFolder => {
                    if let Err(err) = platform::open_folder(&shared.assets.custom_dir) {
                        shared.manager_state.status_banner = Some((err, false));
                    }
                }
                ManagerAction::TriggerReload => {
                    let list = shared.assets.reload_custom_skins();
                    let msg = format!(
                        "Reloaded {} custom skin(s) ({} error(s))",
                        list.len(),
                        shared.assets.errors.len()
                    );
                    shared.manager_state.hot_reload_log.push(msg.clone());
                    shared.manager_state.status_banner =
                        Some((msg, shared.assets.errors.is_empty()));
                }
                ManagerAction::ToggleAutostart(enabled) => match platform::set_autostart(enabled) {
                    Ok(()) => {
                        self.persist_config(shared);
                    }
                    Err(err) => {
                        shared.manager_state.status_banner = Some((err, false));
                    }
                },
                ManagerAction::SaveConfig => {
                    shared.config.sanitize();
                    shared.world.physics = shared.config.physics.clone();
                    self.persist_config(shared);
                }
                ManagerAction::ResetPhysicsDefaults => {
                    shared.config.physics = Default::default();
                    shared.world.physics = shared.config.physics.clone();
                    self.persist_config(shared);
                }
                ManagerAction::ExportSkinToCustom(skin_id) => {
                    if let Some(skin) = shared.assets.get_skin_exact(&skin_id).cloned() {
                        let mut manifest = skin.manifest.clone();
                        if !skin.is_custom {
                            manifest.id = format!("{}_copy", manifest.id);
                            manifest.name = format!("{} Copy", manifest.name);
                        }
                        match shared.assets.save_custom_skin(&manifest, skin.sheet()) {
                            Ok(dir) => {
                                shared.manager_state.status_banner =
                                    Some((format!("Exported skin to {}", dir.display()), true));
                            }
                            Err(err) => {
                                shared.manager_state.status_banner = Some((err, false));
                            }
                        }
                    }
                }
                ManagerAction::TogglePause => {
                    shared.world.paused = !shared.world.paused;
                }
                ManagerAction::TogglePetsVisible => {
                    shared.pets_visible = !shared.pets_visible;
                }
                ManagerAction::SetAlwaysOnTop(enabled) => {
                    shared.config.system.always_on_top = enabled;
                    self.persist_config(shared);
                }
                ManagerAction::UpdateMonitorBounds => {
                    self.apply_monitor_bounds(ctx, shared);
                }
                ManagerAction::QuitApp => {
                    self.should_quit = true;
                }
            }
        }
    }

    fn current_local_bounds(&self, viewport_size: Option<(f32, f32)>) -> VirtualBounds {
        if let Some((w, h)) = viewport_size
            && w > 1.0
            && h > 1.0
        {
            return VirtualBounds::from_local_size(w, h, 0.0);
        }
        if let Some(b) = &self.last_window_bounds {
            return VirtualBounds::from_local_size(b.width, b.height, 0.0);
        }
        VirtualBounds::from_local_size(1280.0, 720.0, 0.0)
    }

    fn sync_click_through(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        shared: &SharedState,
    ) {
        let Ok(wh) = frame.window_handle() else {
            return;
        };
        let handle = wh.as_raw();
        let always_on_top = shared.config.system.always_on_top;
        if self.last_always_on_top_cmd != Some(always_on_top) {
            let level = if always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
            self.last_always_on_top_cmd = Some(always_on_top);
        }
        self.click_through.apply_window_hints(handle, always_on_top);

        self.hitbox_scratch.clear();
        if shared.pets_visible {
            let scale = shared.world.physics.scale;
            self.hitbox_scratch.extend(
                shared
                    .world
                    .pets
                    .iter()
                    .filter(|p| {
                        !shared
                            .world
                            .props
                            .iter()
                            .any(|pr| pr.pet_id == p.id && pr.hide_separate_pet)
                    })
                    .map(|p| p.hitbox(scale).expand(6.0)),
            );
            self.hitbox_scratch.extend(
                shared
                    .world
                    .props
                    .iter()
                    .filter(|pr| pr.hide_separate_pet)
                    .map(|pr| pr.rect().expand(6.0)),
            );
            if let Some(menu_r) = self.overlay_interaction.context_menu_rect {
                self.hitbox_scratch.push(menu_r.expand(2.0));
            }
            if let Some(sub_r) = self.overlay_interaction.context_submenu_rect {
                self.hitbox_scratch.push(sub_r.expand(2.0));
            }
        }

        let full_interactive = shared.pets_visible
            && (self.overlay_interaction.dragging_pet.is_some()
                || shared
                    .world
                    .pets
                    .iter()
                    .any(|p| p.state == crate::sim::PetState::GrabCursor));
        let cursor = ctx.input(|i| i.pointer.hover_pos().map(|p| (p.x, p.y)));
        let vp_size = ctx.input(|i| i.viewport_rect().size());
        let ppp = ctx.pixels_per_point();

        if let Some(passthrough) = self.click_through.sync_input_regions(
            handle,
            &self.hitbox_scratch,
            ppp,
            (vp_size.x, vp_size.y),
            full_interactive,
            cursor,
        ) {
            ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(passthrough));
        }
    }
}

impl eframe::App for PawselApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame = now;

        // Rolling overlay FPS tracker
        self.fps_frame_count += 1;
        let fps_elapsed = now.duration_since(self.fps_window_start);
        let mut updated_fps = None;
        if fps_elapsed >= Duration::from_secs(1) {
            let fps = self.fps_frame_count as f32 / fps_elapsed.as_secs_f32().max(0.001);
            updated_fps = Some(fps);
            self.fps_window_start = now;
            self.fps_frame_count = 0;
        }

        if let Some(secs) = self.smoke_test_secs
            && self.started_at.elapsed() >= Duration::from_secs(secs)
        {
            let shared = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            log::info!(
                "Smoke test completed cleanly after {secs}s | pets={} | particles={} | fps={:.1} | backend={} | click_through_active={} | manager_open={}",
                shared.world.pets.len(),
                shared.world.particles.len(),
                shared.overlay_fps,
                shared.backend.display_name(),
                self.click_through.click_through_active(),
                self.show_manager
            );
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }

        // Ctrl+Q cleanly quits from either viewport
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Q)) {
            self.should_quit = true;
        }

        let vp_size = ctx.input(|i| i.viewport_rect().size());
        let local_bounds = self.current_local_bounds(Some((vp_size.x, vp_size.y)));
        self.last_window_bounds = Some(local_bounds.clone());
        let ppp = ctx.pixels_per_point();
        let os_cursor_info = frame.window_handle().ok().and_then(|wh| {
            self.click_through
                .query_cursor_local_and_buttons(wh.as_raw(), ppp)
        });
        let os_mouse_button_down = os_cursor_info.is_some_and(|(_, _, btn)| btn);
        let cursor = os_cursor_info
            .map(|(x, y, _)| (x, y))
            .or_else(|| ctx.input(|i| i.pointer.hover_pos().map(|p| (p.x, p.y))));
        let esc_or_click = ctx.input(|i| {
            i.key_pressed(egui::Key::Escape)
                || i.pointer.primary_pressed()
                || i.pointer.secondary_pressed()
        }) || os_mouse_button_down;

        let shared_arc = Arc::clone(&self.shared);
        let mut shared = shared_arc.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(fps) = updated_fps {
            shared.overlay_fps = fps;
            if self.fps_log && now.duration_since(self.fps_log_last) >= Duration::from_secs(2) {
                log::info!(
                    "Overlay tick | fps={fps:.1} | pets={} | particles={} | manager_open={}",
                    shared.world.pets.len(),
                    shared.world.particles.len(),
                    self.show_manager
                );
                self.fps_log_last = now;
            }
        }

        // Drain actions / close / quit flags queued by the deferred Manager viewport
        if shared.manager_should_quit {
            shared.manager_should_quit = false;
            self.should_quit = true;
        }
        if shared.manager_close_requested {
            shared.manager_close_requested = false;
            if shared.config.system.close_to_tray && shared.tray_available {
                self.show_manager = false;
            } else {
                self.should_quit = true;
            }
        }
        let pending_mgr = std::mem::take(&mut shared.pending_manager_actions);
        if !pending_mgr.is_empty() {
            self.handle_manager_actions(&ctx, &mut shared, pending_mgr);
        }

        self.handle_tray_actions(&ctx, &mut shared);
        if self
            .single_instance
            .as_ref()
            .is_some_and(SingleInstanceGuard::take_activation_request)
        {
            self.focus_or_open_manager(&ctx);
        }
        self.handle_hot_reload(&mut shared);
        if self.should_quit {
            self.persist_config(&mut shared);
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }

        self.ensure_textures(&ctx, &mut shared);
        let was_grabbing = shared
            .world
            .pets
            .iter()
            .any(|p| p.state == crate::sim::PetState::GrabCursor);
        shared
            .world
            .step_with_input(dt, &local_bounds, cursor, esc_or_click);

        // Actually drag the real OS cursor during GrabCursor (pointer warping with anti-trap)
        if let Some((wx, wy)) = shared.world.desired_cursor_warp
            && let Ok(wh) = frame.window_handle()
        {
            let warped = self
                .click_through
                .warp_cursor_local(wh.as_raw(), wx, wy, ppp);
            if !warped {
                shared.world.force_release_all_grabs();
            }
        }
        let suppress_pointer_press = was_grabbing && esc_or_click;

        if shared.pets_visible {
            let always_on_top = shared.config.system.always_on_top;
            let SharedState {
                world,
                assets,
                skin_textures,
                accessory_textures,
                litter_prop_textures,
                ..
            } = &mut *shared;
            let overlay_actions = overlay::render_overlay(
                ui,
                world,
                assets,
                skin_textures,
                accessory_textures,
                litter_prop_textures,
                &mut self.overlay_interaction,
                always_on_top,
                suppress_pointer_press,
                dt,
            );
            if !overlay_actions.is_empty() {
                self.handle_overlay_actions(&ctx, &mut shared, overlay_actions);
            }
        }

        self.sync_click_through(&ctx, frame, &shared);

        let interval_ms = if !shared.pets_visible {
            100
        } else if shared.world.paused {
            50
        } else {
            16
        };
        drop(shared);

        // Secondary dark-themed Customization Manager as an independent DEFERRED viewport
        // so focusing/minimizing it never blocks or throttles the overlay viewport.
        if self.show_manager {
            let mgr_id = ViewportId::from_hash_of("pawsel_manager");
            let builder = ViewportBuilder::default()
                .with_title("Pawsel — Companion Manager & Studio")
                .with_inner_size([1040.0, 680.0])
                .with_min_inner_size([820.0, 520.0])
                .with_decorations(true)
                .with_transparent(false)
                .with_icon(Arc::clone(&self.manager_icon));

            let shared_ref = Arc::clone(&self.shared);
            ctx.show_viewport_deferred(mgr_id, builder, move |mgr_ui, _class| {
                let vctx = mgr_ui.ctx().clone();
                let close_req = vctx.input(|i| i.viewport().close_requested());
                let quit_req = vctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Q));
                let is_focused = vctx.input(|i| i.viewport().focused == Some(true));
                let is_minimized = vctx.input(|i| i.viewport().minimized == Some(true));
                let mgr_dt = vctx.input(|i| i.stable_dt).clamp(0.001, 0.05);

                let (has_actions, animate_preview, uploaded_now) = {
                    let mut st = shared_ref.lock().unwrap_or_else(|e| e.into_inner());
                    if close_req {
                        st.manager_close_requested = true;
                    }
                    if quit_req {
                        st.manager_should_quit = true;
                    }
                    let mut uploaded = upload_needed_textures(&vctx, &mut st, true);
                    let prev_tab = st.manager_state.tab;
                    let prev_species = st.manager_state.selected_species.clone();
                    let tray_available = st.tray_available;
                    let pets_visible = st.pets_visible;
                    let backend = st.backend;
                    let overlay_fps = st.overlay_fps;
                    let SharedState {
                        manager_state,
                        config,
                        world,
                        assets,
                        skin_textures,
                        accessory_textures,
                        monitors,
                        pending_manager_actions,
                        ..
                    } = &mut *st;

                    let actions = manager::render_manager(
                        mgr_ui,
                        manager_state,
                        config,
                        world,
                        assets,
                        skin_textures,
                        accessory_textures,
                        monitors,
                        backend,
                        tray_available,
                        pets_visible,
                        overlay_fps,
                        mgr_dt,
                    );
                    let tab_or_species_changed = manager_state.tab != prev_tab
                        || manager_state.selected_species != prev_species;
                    let had = !actions.is_empty() || close_req || quit_req;
                    pending_manager_actions.extend(actions);
                    let anim_tab =
                        matches!(manager_state.tab, ManagerTab::ChoosePet | ManagerTab::Skins);
                    if tab_or_species_changed {
                        let _ = upload_needed_textures(&vctx, &mut st, true);
                        uploaded = true;
                    }
                    (had, anim_tab, uploaded)
                };

                if has_actions || uploaded_now {
                    vctx.request_repaint_of(ViewportId::ROOT);
                }
                if uploaded_now {
                    vctx.request_repaint_of(mgr_id);
                }
                if is_focused && !is_minimized && animate_preview {
                    vctx.request_repaint_after_for(Duration::from_millis(50), mgr_id);
                }
            });
        }

        // Independent overlay repaint tick (never gated on Manager focus)
        ctx.request_repaint_after_for(Duration::from_millis(interval_ms), ViewportId::ROOT);
    }
}

fn upload_needed_textures(
    ctx: &egui::Context,
    shared: &mut SharedState,
    include_manager: bool,
) -> bool {
    use std::collections::BTreeSet;

    let opts = TextureOptions::NEAREST;
    let mut uploaded = false;
    let mut needed: BTreeSet<String> = shared
        .world
        .pets
        .iter()
        .map(|p| p.skin_id.clone())
        .collect();
    if include_manager {
        match shared.manager_state.tab {
            ManagerTab::ChoosePet => {
                for sp in SpeciesId::BUILTIN {
                    needed.insert(sp.default_skin_id().to_string());
                }
            }
            ManagerTab::Skins => {
                needed.insert(shared.manager_state.selected_skin_id.clone());
                for s in shared
                    .assets
                    .skins_for_species(&shared.manager_state.selected_species)
                {
                    needed.insert(s.manifest.id.clone());
                }
            }
            _ => {}
        }
    }

    for id in needed {
        let Some(skin) = shared.assets.get_skin_exact(&id) else {
            continue;
        };
        let skin_rev = skin.revision;
        let needs_upload = shared
            .skin_textures
            .get(&id)
            .is_none_or(|(cached_rev, _)| *cached_rev != skin_rev);
        if needs_upload {
            let sheet = skin.sheet();
            let size = [sheet.width() as usize, sheet.height() as usize];
            let img = ColorImage::from_rgba_unmultiplied(size, sheet.as_raw());
            let tex = ctx.load_texture(format!("skin_{id}_{skin_rev}"), img, opts);
            shared.skin_textures.insert(id, (skin_rev, tex));
            uploaded = true;
        }
    }

    for acc in AccessoryId::ALL {
        if acc == AccessoryId::None || shared.accessory_textures.contains_key(&acc) {
            continue;
        }
        if let Some(rgba) = shared.assets.accessory_image(acc) {
            let size = [rgba.width() as usize, rgba.height() as usize];
            let img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            let tex = ctx.load_texture(format!("acc_{acc:?}"), img, opts);
            shared.accessory_textures.insert(acc, tex);
            uploaded = true;
        }
    }

    for sp in SpeciesId::BUILTIN {
        if !shared.litter_prop_textures.contains_key(&sp)
            && let Some(rgba) = shared.assets.litter_prop_image(&sp)
        {
            let size = [rgba.width() as usize, rgba.height() as usize];
            let img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            let tex = ctx.load_texture(format!("litter_{}", sp.slug()), img, opts);
            shared.litter_prop_textures.insert(sp, tex);
            uploaded = true;
        }
    }
    uploaded
}

pub fn compute_target_bounds(monitors: &[MonitorRect], config: &AppConfig) -> VirtualBounds {
    let selected: Vec<MonitorRect> = match &config.system.monitor_selection {
        MonitorSelection::All => monitors.to_vec(),
        MonitorSelection::Primary => monitors
            .iter()
            .find(|m| m.is_primary)
            .cloned()
            .or_else(|| monitors.first().cloned())
            .into_iter()
            .collect(),
        MonitorSelection::Named(name) => monitors
            .iter()
            .find(|m| m.name == *name)
            .cloned()
            .or_else(|| monitors.first().cloned())
            .into_iter()
            .collect(),
    };
    VirtualBounds::from_monitors(&selected, config.physics.snap_to_taskbar)
}
