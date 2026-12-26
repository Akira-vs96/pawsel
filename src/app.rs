use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions, ViewportBuilder, ViewportId};
use raw_window_handle::HasWindowHandle;

use crate::assets::watcher::{AssetWatcher, HotReloadEvent};
use crate::assets::{AccessoryId, AssetManager, SpeciesId};
use crate::config::{AppConfig, MonitorSelection, SavedPetEntry};
use crate::platform::tray::{TrayAction, TrayController};
use crate::platform::{self, ClickThroughController, SessionBackend};
use crate::sim::{MonitorRect, PetId, PetWorld, RectF, VirtualBounds, fsm};
use crate::ui::manager::{self, ManagerAction, ManagerState};
use crate::ui::overlay::{self, OverlayAction, OverlayInteraction};

pub struct AppOptions {
    pub assets_dir: Option<PathBuf>,
    pub open_manager: bool,
    pub force_wayland: bool,
    pub smoke_test_secs: Option<u64>,
    pub backend: SessionBackend,
}

pub struct PawselApp {
    config: AppConfig,
    config_path: PathBuf,
    assets: AssetManager,
    watcher: AssetWatcher,
    world: PetWorld,
    tray: TrayController,
    click_through: ClickThroughController,
    backend: SessionBackend,
    monitors: Vec<MonitorRect>,
    skin_textures: HashMap<String, (u64, TextureHandle)>,
    accessory_textures: HashMap<AccessoryId, TextureHandle>,
    overlay_interaction: OverlayInteraction,
    manager_state: ManagerState,
    show_manager: bool,
    pets_visible: bool,
    last_always_on_top_cmd: Option<bool>,
    should_quit: bool,
    last_frame: Instant,
    started_at: Instant,
    smoke_test_secs: Option<u64>,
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

        let tray = TrayController::new();
        let show_manager = opts.open_manager || !tray.available;
        let now = Instant::now();

        log::info!(
            "Pawsel initialized | backend={} | monitors={} | pets={} | tray={}",
            backend.display_name(),
            monitors.len(),
            world.pets.len(),
            tray.available
        );

        Self {
            config,
            config_path,
            assets,
            watcher,
            world,
            tray,
            click_through: ClickThroughController::new(),
            backend,
            monitors,
            skin_textures: HashMap::new(),
            accessory_textures: HashMap::new(),
            overlay_interaction: OverlayInteraction::default(),
            manager_state: ManagerState::default(),
            show_manager,
            pets_visible: true,
            last_always_on_top_cmd: None,
            should_quit: false,
            last_frame: now,
            started_at: now,
            smoke_test_secs: opts.smoke_test_secs,
            last_window_bounds: Some(bounds),
        }
    }

    fn ensure_textures(&mut self, ctx: &egui::Context) {
        let opts = TextureOptions::NEAREST;
        let active_ids: Vec<(String, u64)> = self
            .assets
            .all_skins()
            .map(|s| (s.manifest.id.clone(), s.revision))
            .collect();

        for (id, rev) in active_ids {
            let needs_upload = self
                .skin_textures
                .get(&id)
                .is_none_or(|(cached_rev, _)| *cached_rev != rev);
            if needs_upload && let Some(skin) = self.assets.get_skin_exact(&id) {
                let size = [skin.sheet.width() as usize, skin.sheet.height() as usize];
                let img = ColorImage::from_rgba_unmultiplied(size, skin.sheet.as_raw());
                let tex = ctx.load_texture(format!("skin_{id}_{rev}"), img, opts);
                self.skin_textures.insert(id, (rev, tex));
            }
        }

        for acc in AccessoryId::ALL {
            if acc == AccessoryId::None || self.accessory_textures.contains_key(&acc) {
                continue;
            }
            if let Some(rgba) = self.assets.accessory_image(acc) {
                let size = [rgba.width() as usize, rgba.height() as usize];
                let img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                let tex = ctx.load_texture(format!("acc_{acc:?}"), img, opts);
                self.accessory_textures.insert(acc, tex);
            }
        }
    }

    fn persist_config(&mut self) {
        self.config.pets = self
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
        if let Err(err) = self.config.save(&self.config_path) {
            log::warn!("Failed to save config: {err}");
        }
    }

    fn handle_tray_actions(&mut self) {
        while let Some(action) = self.tray.poll() {
            match action {
                TrayAction::OpenManager => self.show_manager = true,
                TrayAction::SpawnPet => {
                    let bounds = self.current_local_bounds(None);
                    let sp = self.manager_state.selected_species.clone();
                    let skin = self.manager_state.selected_skin_id.clone();
                    let acc = self.manager_state.selected_accessory;
                    self.world
                        .spawn_pet(sp.display_name(), sp, skin, acc, &bounds);
                    self.pets_visible = true;
                    self.persist_config();
                }
                TrayAction::TogglePetsVisible => {
                    self.pets_visible = !self.pets_visible;
                }
                TrayAction::PetAll => {
                    let mut out = Vec::new();
                    for pet in &mut self.world.pets {
                        fsm::trigger_pet(pet, self.world.physics.scale, &mut out);
                    }
                    for p in out {
                        self.world.push_particle(p);
                    }
                }
                TrayAction::FeedAll => {
                    let mut out = Vec::new();
                    for pet in &mut self.world.pets {
                        fsm::trigger_feed(pet, self.world.physics.scale, &mut out);
                    }
                    for p in out {
                        self.world.push_particle(p);
                    }
                }
                TrayAction::SleepAll => {
                    for pet in &mut self.world.pets {
                        fsm::trigger_sleep(pet);
                    }
                }
                TrayAction::TogglePause => {
                    self.world.paused = !self.world.paused;
                }
                TrayAction::Quit => {
                    self.should_quit = true;
                }
            }
        }
    }

    fn handle_hot_reload(&mut self) {
        if let Some(evt) = self.watcher.poll() {
            match evt {
                HotReloadEvent::Reloaded => {
                    let reloaded = self.assets.reload_custom_skins();
                    let msg = if self.assets.errors.is_empty() {
                        format!("Hot-reloaded {} custom skin(s)", reloaded.len())
                    } else {
                        format!(
                            "Hot-reload completed with {} error(s); invalid skins fell back safely",
                            self.assets.errors.len()
                        )
                    };
                    log::info!("{msg}");
                    self.manager_state.hot_reload_log.push(msg.clone());
                    self.manager_state.status_banner = Some((msg, self.assets.errors.is_empty()));
                }
                HotReloadEvent::WatcherError(err) => {
                    log::warn!("Hot-reload watcher error: {err}");
                }
            }
        }
    }

    fn handle_overlay_actions(&mut self, actions: Vec<OverlayAction>) {
        let mut out = Vec::new();
        let scale = self.world.physics.scale;
        let physics = self.world.physics.clone();
        for action in actions {
            match action {
                OverlayAction::Pet(id) => {
                    if let Some(pet) = self.world.get_pet_mut(id) {
                        fsm::trigger_pet(pet, scale, &mut out);
                    }
                }
                OverlayAction::Feed(id) => {
                    if let Some(pet) = self.world.get_pet_mut(id) {
                        fsm::trigger_feed(pet, scale, &mut out);
                    }
                }
                OverlayAction::Sleep(id) => {
                    if let Some(pet) = self.world.get_pet_mut(id) {
                        fsm::trigger_sleep(pet);
                    }
                }
                OverlayAction::Play(id) => {
                    if let Some(pet) = self.world.get_pet_mut(id) {
                        fsm::trigger_play(pet, &physics, &mut out);
                    }
                }
                OverlayAction::PickUp(id) => {
                    if let Some(pet) = self.world.get_pet_mut(id) {
                        pet.vy = -physics.jump_height * 0.9;
                        pet.on_ground = false;
                        pet.state = crate::sim::PetState::Fall;
                    }
                }
                OverlayAction::ToggleAlwaysOnTop => {
                    self.config.system.always_on_top = !self.config.system.always_on_top;
                    self.persist_config();
                }
                OverlayAction::HidePets => {
                    self.pets_visible = false;
                }
                OverlayAction::Remove(id) => {
                    if self.world.pets.len() > 1 {
                        self.world.remove_pet(id);
                        self.persist_config();
                    }
                }
                OverlayAction::OpenSettings => {
                    self.show_manager = true;
                }
                OverlayAction::Quit => {
                    self.should_quit = true;
                }
            }
        }
        for p in out {
            self.world.push_particle(p);
        }
    }

    fn handle_manager_actions(&mut self, actions: Vec<ManagerAction>) {
        for action in actions {
            match action {
                ManagerAction::SpawnPet {
                    species,
                    skin_id,
                    accessory,
                } => {
                    let bounds = self.current_local_bounds(None);
                    if !self.config.system.multi_pet_mode && !self.world.pets.is_empty() {
                        if let Some(pet) = self.world.pets.first_mut() {
                            pet.name = species.display_name();
                            pet.species = species;
                            pet.skin_id = skin_id;
                            pet.accessory = accessory;
                        }
                    } else {
                        self.world.spawn_pet(
                            species.display_name(),
                            species,
                            skin_id,
                            accessory,
                            &bounds,
                        );
                    }
                    self.persist_config();
                }
                ManagerAction::RemovePet(id) => {
                    if self.world.pets.len() > 1 {
                        self.world.remove_pet(id);
                        self.persist_config();
                    } else {
                        self.manager_state.status_banner = Some((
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
                    let applied_name = if let Some(pet) = self.world.get_pet_mut(pet_id) {
                        pet.skin_id = skin_id.clone();
                        pet.accessory = accessory;
                        Some(pet.name.clone())
                    } else {
                        None
                    };
                    if let Some(name) = applied_name {
                        self.persist_config();
                        self.manager_state.status_banner =
                            Some((format!("Applied skin '{skin_id}' to {name}"), true));
                    }
                }
                ManagerAction::SaveEditorSkin => {
                    let (manifest, sheet) = self.manager_state.editor.build_sprite_sheet();
                    let id = manifest.id.clone();
                    match self.assets.save_custom_skin(&manifest, &sheet) {
                        Ok(dir) => {
                            self.manager_state.selected_skin_id = id.clone();
                            self.manager_state.editor.dirty = false;
                            self.manager_state.editor.status_message =
                                Some((format!("Saved to {} & hot-reloaded!", dir.display()), true));
                            self.manager_state
                                .hot_reload_log
                                .push(format!("Saved custom skin '{id}'"));
                            if let Some(pid) = self.manager_state.selected_pet_id
                                && let Some(pet) = self.world.get_pet_mut(pid)
                            {
                                pet.skin_id = id;
                            }
                            self.persist_config();
                        }
                        Err(err) => {
                            self.manager_state.editor.status_message = Some((err, false));
                        }
                    }
                }
                ManagerAction::ImportSpriteFile(path) => {
                    match self.assets.import_sprite_file(&path) {
                        Ok(id) => {
                            self.manager_state.selected_skin_id = id.clone();
                            self.manager_state.status_banner =
                                Some((format!("Imported custom skin '{id}' successfully!"), true));
                        }
                        Err(err) => {
                            self.manager_state.status_banner =
                                Some((format!("Import failed: {err}"), false));
                        }
                    }
                }
                ManagerAction::OpenSkinsFolder => {
                    if let Err(err) = platform::open_folder(&self.assets.custom_dir) {
                        self.manager_state.status_banner = Some((err, false));
                    }
                }
                ManagerAction::TriggerReload => {
                    let list = self.assets.reload_custom_skins();
                    let msg = format!(
                        "Reloaded {} custom skin(s) ({} error(s))",
                        list.len(),
                        self.assets.errors.len()
                    );
                    self.manager_state.hot_reload_log.push(msg.clone());
                    self.manager_state.status_banner = Some((msg, self.assets.errors.is_empty()));
                }
                ManagerAction::ToggleAutostart(enabled) => match platform::set_autostart(enabled) {
                    Ok(()) => {
                        self.persist_config();
                    }
                    Err(err) => {
                        self.manager_state.status_banner = Some((err, false));
                    }
                },
                ManagerAction::SaveConfig => {
                    self.persist_config();
                }
                ManagerAction::ResetPhysicsDefaults => {
                    self.config.physics = Default::default();
                    self.world.physics = self.config.physics.clone();
                    self.persist_config();
                }
                ManagerAction::ExportSkinToCustom(skin_id) => {
                    if let Some(skin) = self.assets.get_skin_exact(&skin_id).cloned() {
                        let mut manifest = skin.manifest;
                        if !skin.is_custom {
                            manifest.id = format!("{}_copy", manifest.id);
                            manifest.name = format!("{} Copy", manifest.name);
                        }
                        match self.assets.save_custom_skin(&manifest, &skin.sheet) {
                            Ok(dir) => {
                                self.manager_state.status_banner =
                                    Some((format!("Exported skin to {}", dir.display()), true));
                            }
                            Err(err) => {
                                self.manager_state.status_banner = Some((err, false));
                            }
                        }
                    }
                }
                ManagerAction::TogglePause => {
                    self.world.paused = !self.world.paused;
                }
                ManagerAction::TogglePetsVisible => {
                    self.pets_visible = !self.pets_visible;
                }
                ManagerAction::SetAlwaysOnTop(enabled) => {
                    self.config.system.always_on_top = enabled;
                    self.persist_config();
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

    fn sync_click_through(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let Ok(wh) = frame.window_handle() else {
            return;
        };
        let handle = wh.as_raw();
        let always_on_top = self.config.system.always_on_top;
        if self.last_always_on_top_cmd != Some(always_on_top) {
            let level = if always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
            self.last_always_on_top_cmd = Some(always_on_top);
        }
        self.click_through.apply_window_hints(handle, always_on_top);

        let rects: Vec<RectF> = if self.pets_visible {
            let mut r: Vec<RectF> = self
                .world
                .pets
                .iter()
                .map(|p| p.hitbox(self.world.physics.scale).expand(4.0))
                .collect();
            if let Some(menu_r) = self.overlay_interaction.context_menu_rect {
                r.push(menu_r.expand(2.0));
            }
            r
        } else {
            Vec::new()
        };

        let full_interactive = self.pets_visible && self.overlay_interaction.dragging_pet.is_some();
        let cursor = ctx.input(|i| i.pointer.hover_pos().map(|p| (p.x, p.y)));
        let vp_size = ctx.input(|i| i.viewport_rect().size());
        let ppp = ctx.pixels_per_point();

        if let Some(passthrough) = self.click_through.sync_input_regions(
            handle,
            &rects,
            ppp,
            (vp_size.x, vp_size.y),
            full_interactive,
            cursor,
        ) {
            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(passthrough));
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
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.001, 0.1);
        self.last_frame = now;

        if let Some(secs) = self.smoke_test_secs
            && self.started_at.elapsed() >= Duration::from_secs(secs)
        {
            log::info!(
                "Smoke test completed cleanly after {secs}s | pets={} | particles={} | backend={} | click_through_active={} | manager_open={}",
                self.world.pets.len(),
                self.world.particles.len(),
                self.backend.display_name(),
                self.click_through.click_through_active(),
                self.show_manager
            );
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Ctrl+Q cleanly quits from either viewport
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Q)) {
            self.should_quit = true;
        }

        self.handle_tray_actions();
        self.handle_hot_reload();
        if self.should_quit {
            self.persist_config();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        self.ensure_textures(&ctx);

        let vp_size = ctx.input(|i| i.viewport_rect().size());
        let local_bounds = self.current_local_bounds(Some((vp_size.x, vp_size.y)));
        self.last_window_bounds = Some(local_bounds.clone());

        let cursor = ctx.input(|i| i.pointer.hover_pos().map(|p| (p.x, p.y)));
        self.world.step(dt, &local_bounds, cursor);

        if self.pets_visible {
            let overlay_actions = overlay::render_overlay(
                ui,
                &mut self.world,
                &self.assets,
                &self.skin_textures,
                &self.accessory_textures,
                &mut self.overlay_interaction,
                self.config.system.always_on_top,
                dt,
            );
            self.handle_overlay_actions(overlay_actions);
        }
        self.sync_click_through(&ctx, frame);

        // Secondary dark-themed Customization Manager viewport
        if self.show_manager {
            let mgr_id = ViewportId::from_hash_of("pawsel_manager");
            let builder = ViewportBuilder::default()
                .with_title("Pawsel — Companion Manager & Studio")
                .with_inner_size([980.0, 680.0])
                .with_min_inner_size([760.0, 520.0])
                .with_decorations(true)
                .with_transparent(false);

            let mut pending_actions = Vec::new();
            let mut close_requested = false;

            ctx.show_viewport_immediate(mgr_id, builder, |mgr_ui, _class| {
                let vctx = mgr_ui.ctx().clone();
                if vctx.input(|i| i.viewport().close_requested()) {
                    close_requested = true;
                }
                if vctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Q)) {
                    self.should_quit = true;
                }
                pending_actions = manager::render_manager(
                    mgr_ui,
                    &mut self.manager_state,
                    &mut self.config,
                    &mut self.world,
                    &self.assets,
                    &self.skin_textures,
                    &self.accessory_textures,
                    &self.monitors,
                    self.backend,
                    self.tray.available,
                    self.pets_visible,
                    dt,
                );
            });

            if close_requested {
                if self.config.system.close_to_tray && self.tray.available {
                    self.show_manager = false;
                } else {
                    self.should_quit = true;
                }
            }
            self.handle_manager_actions(pending_actions);
            if self.should_quit {
                self.persist_config();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }

        // Efficient frame pacing: 30 FPS when calm, 60 FPS when dragging/interacting
        let interval_ms = if self.overlay_interaction.dragging_pet.is_some() || self.show_manager {
            16
        } else {
            33
        };
        ctx.request_repaint_after(Duration::from_millis(interval_ms));
    }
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

#[allow(dead_code)]
fn _unused_pet_id(_: PetId) {}
