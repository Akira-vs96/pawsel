use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{
    self, Color32, CornerRadius, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextureHandle,
    Vec2,
};

use crate::assets::{AccessoryId, AnimationKind, AssetManager, FRAME_SIZE, SpeciesId};
use crate::config::{AppConfig, MonitorSelection};
use crate::platform::SessionBackend;
use crate::sim::{Facing, MonitorRect, PetId, PetWorld};
use crate::ui::pixel_editor::{DEFAULT_PALETTE, EditorTool, PixelEditorState};
use crate::ui::sprite_render;
use crate::ui::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ManagerTab {
    #[default]
    ChoosePet,
    Skins,
    PixelEditor,
    Physics,
    Settings,
}

#[derive(Debug, Clone)]
pub enum ManagerAction {
    SpawnPet {
        species: SpeciesId,
        skin_id: String,
        accessory: AccessoryId,
    },
    RemovePet(PetId),
    ApplySkin {
        pet_id: PetId,
        skin_id: String,
        accessory: AccessoryId,
    },
    SetAccessory {
        pet_id: PetId,
        accessory: AccessoryId,
    },
    SaveEditorSkin,
    ImportSpriteFile(PathBuf),
    OpenSkinsFolder,
    TriggerReload,
    ToggleAutostart(bool),
    SaveConfig,
    ResetPhysicsDefaults,
    ExportSkinToCustom(String),
    TogglePause,
    TogglePetsVisible,
    SetAlwaysOnTop(bool),
    UpdateMonitorBounds,
    QuitApp,
}

pub struct ManagerState {
    pub tab: ManagerTab,
    pub selected_species: SpeciesId,
    pub selected_skin_id: String,
    pub selected_accessory: AccessoryId,
    pub selected_pet_id: Option<PetId>,
    pub preview_anim: AnimationKind,
    pub preview_time: f32,
    pub import_path_input: String,
    pub status_banner: Option<(String, bool)>,
    pub hot_reload_log: Vec<String>,
    pub editor: PixelEditorState,
    editor_stroke_active: bool,
    theme_applied: bool,
}

impl Default for ManagerState {
    fn default() -> Self {
        Self {
            tab: ManagerTab::ChoosePet,
            selected_species: SpeciesId::Bunny,
            selected_skin_id: "classic_white".to_string(),
            selected_accessory: AccessoryId::None,
            selected_pet_id: None,
            preview_anim: AnimationKind::Idle,
            preview_time: 0.0,
            import_path_input: String::new(),
            status_banner: None,
            hot_reload_log: Vec::new(),
            editor: PixelEditorState::default(),
            editor_stroke_active: false,
            theme_applied: false,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_manager(
    root_ui: &mut egui::Ui,
    state: &mut ManagerState,
    config: &mut AppConfig,
    world: &mut PetWorld,
    assets: &AssetManager,
    skin_textures: &HashMap<String, (u64, TextureHandle)>,
    accessory_textures: &HashMap<AccessoryId, TextureHandle>,
    monitors: &[MonitorRect],
    backend: SessionBackend,
    tray_available: bool,
    pets_visible: bool,
    overlay_fps: f32,
    dt: f32,
) -> Vec<ManagerAction> {
    let ctx = root_ui.ctx().clone();
    let mut actions = Vec::new();
    state.preview_time += dt;
    if !state.theme_applied || ctx.global_style().visuals.window_fill != theme::BG_CANVAS {
        theme::apply_dark_theme(&ctx);
        state.theme_applied = true;
    }

    if state.selected_pet_id.is_none()
        || !world
            .pets
            .iter()
            .any(|p| Some(p.id) == state.selected_pet_id)
    {
        state.selected_pet_id = world.pets.first().map(|p| p.id);
    }

    // Left sidebar matching storyboard
    egui::Panel::left("pawsel_sidebar")
        .resizable(false)
        .exact_size(182.0)
        .frame(
            egui::Frame::NONE
                .fill(theme::BG_SIDEBAR)
                .inner_margin(egui::Margin::same(14))
                .stroke(Stroke::new(1.0, theme::BORDER)),
        )
        .show(root_ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Pawsel")
                        .size(22.0)
                        .strong()
                        .color(theme::TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .size(11.0)
                        .color(theme::ACCENT_CYAN),
                );
            });
            ui.label(
                RichText::new("Desktop Pet Companion")
                    .size(11.0)
                    .color(theme::TEXT_MUTED),
            );
            ui.add_space(16.0);

            let tabs = [
                (ManagerTab::ChoosePet, "Choose Pet"),
                (ManagerTab::Skins, "Skins & Outfits"),
                (ManagerTab::PixelEditor, "Pixel Editor"),
                (ManagerTab::Physics, "Physics & Behavior"),
                (ManagerTab::Settings, "System Settings"),
            ];

            for (tab, label) in tabs {
                let active = state.tab == tab;
                let fill = if active {
                    theme::ACCENT_GREEN_DIM
                } else {
                    Color32::TRANSPARENT
                };
                let stroke = if active {
                    Stroke::new(1.0, theme::ACCENT_GREEN)
                } else {
                    Stroke::NONE
                };
                let txt_color = if active {
                    theme::TEXT_PRIMARY
                } else {
                    theme::TEXT_MUTED
                };
                let btn = egui::Button::new(RichText::new(label).color(txt_color).size(13.5))
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(ui.available_width(), 36.0));
                if ui.add(btn).clicked() {
                    state.tab = tab;
                }
                ui.add_space(4.0);
            }

            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                let quit_btn = egui::Button::new(
                    RichText::new("Quit Pawsel")
                        .color(theme::ACCENT_RED)
                        .size(12.5),
                )
                .fill(theme::BG_CARD)
                .min_size(Vec2::new(ui.available_width(), 30.0));
                if ui.add(quit_btn).clicked() {
                    actions.push(ManagerAction::QuitApp);
                }
                ui.add_space(6.0);
                let pause_label = if world.paused {
                    "Resume Physics"
                } else {
                    "Pause Physics"
                };
                let pause_btn = egui::Button::new(RichText::new(pause_label).size(12.5))
                    .fill(theme::BG_CARD)
                    .min_size(Vec2::new(ui.available_width(), 30.0));
                if ui.add(pause_btn).clicked() {
                    actions.push(ManagerAction::TogglePause);
                }
                ui.add_space(6.0);
                let vis_label = if pets_visible { "Hide Pet" } else { "Show Pet" };
                let vis_btn = egui::Button::new(RichText::new(vis_label).size(12.5))
                    .fill(theme::BG_CARD)
                    .min_size(Vec2::new(ui.available_width(), 30.0));
                if ui.add(vis_btn).clicked() {
                    actions.push(ManagerAction::TogglePetsVisible);
                }
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Active Pets: {}", world.pets.len()))
                        .size(12.0)
                        .color(theme::ACCENT_CYAN),
                );
            });
        });

    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(theme::BG_CANVAS)
                .inner_margin(egui::Margin::same(20)),
        )
        .show(root_ui, |ui| {
            // Optional status banner
            if let Some((msg, ok)) = state.status_banner.clone() {
                let color = if ok {
                    theme::ACCENT_GREEN
                } else {
                    theme::ACCENT_RED
                };
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0, color))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(msg).color(color).size(12.5));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Dismiss").clicked() {
                                        state.status_banner = None;
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(10.0);
            }

            ScrollArea::vertical().show(ui, |ui| match state.tab {
                ManagerTab::ChoosePet => render_choose_pet(
                    ui,
                    state,
                    config,
                    world,
                    assets,
                    skin_textures,
                    accessory_textures,
                    pets_visible,
                    &mut actions,
                ),
                ManagerTab::Skins => render_skins(
                    ui,
                    state,
                    world,
                    assets,
                    skin_textures,
                    accessory_textures,
                    &mut actions,
                ),
                ManagerTab::PixelEditor => render_pixel_editor(ui, state, assets, &mut actions),
                ManagerTab::Physics => render_physics(ui, config, world, &mut actions),
                ManagerTab::Settings => render_settings(
                    ui,
                    state,
                    config,
                    assets,
                    monitors,
                    backend,
                    tray_available,
                    world.pets.len(),
                    overlay_fps,
                    &mut actions,
                ),
            });
        });

    actions
}

#[allow(clippy::too_many_arguments)]
fn render_choose_pet(
    ui: &mut egui::Ui,
    state: &mut ManagerState,
    config: &mut AppConfig,
    world: &mut PetWorld,
    assets: &AssetManager,
    skin_textures: &HashMap<String, (u64, TextureHandle)>,
    accessory_textures: &HashMap<AccessoryId, TextureHandle>,
    pets_visible: bool,
    actions: &mut Vec<ManagerAction>,
) {
    ui.heading(RichText::new("Select Pet Species").size(20.0).strong());
    ui.label(
        RichText::new("Pick a pixel companion to spawn on your desktop. Built-in species work offline with zero external files.")
            .color(theme::TEXT_MUTED),
    );
    ui.add_space(14.0);

    egui::Grid::new("species_grid")
        .num_columns(4)
        .spacing(Vec2::new(12.0, 12.0))
        .show(ui, |ui| {
            let mut col = 0;
            for species in SpeciesId::BUILTIN {
                let selected = state.selected_species == species;
                let skin = assets.get_skin(species.default_skin_id());
                let frame_fill = if selected {
                    theme::ACCENT_GREEN_DIM
                } else {
                    theme::BG_CARD
                };
                let frame_stroke = if selected {
                    Stroke::new(2.0, theme::ACCENT_GREEN)
                } else {
                    Stroke::new(1.0, theme::BORDER)
                };

                let resp = egui::Frame::NONE
                    .fill(frame_fill)
                    .stroke(frame_stroke)
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(148.0, 134.0));
                        ui.vertical_centered(|ui| {
                            draw_skin_preview(
                                ui,
                                assets,
                                skin_textures,
                                &species,
                                &skin.manifest.id,
                                AccessoryId::None,
                                accessory_textures,
                                AnimationKind::Idle,
                                if selected { state.preview_time } else { 0.0 },
                                72.0,
                                false,
                            );
                            ui.add_space(6.0);
                            ui.label(RichText::new(species.display_name()).strong().size(13.0));
                            ui.label(
                                RichText::new(format!("Food: {}", species.food_label()))
                                    .size(11.0)
                                    .color(theme::TEXT_MUTED),
                            );
                        });
                    });

                let clicked = ui
                    .interact(
                        resp.response.rect,
                        ui.scope_id().with(species.slug()),
                        Sense::click(),
                    )
                    .clicked();
                if clicked {
                    state.selected_species = species.clone();
                    state.selected_skin_id = species.default_skin_id().to_string();
                }

                col += 1;
                if col % 4 == 0 {
                    ui.end_row();
                }
            }

            // + Add Custom Pet card
            let resp = egui::Frame::NONE
                .fill(theme::BG_PANEL)
                .stroke(Stroke::new(1.5, theme::ACCENT_CYAN))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_min_size(Vec2::new(148.0, 134.0));
                    ui.vertical_centered(|ui| {
                        ui.add_space(28.0);
                        ui.label(RichText::new("+").size(32.0).color(theme::ACCENT_CYAN));
                        ui.label(RichText::new("Add Custom Pet").strong());
                        ui.label(
                            RichText::new("Draw or import PNG/JSON")
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                    });
                });
            if ui
                .interact(
                    resp.response.rect,
                    ui.scope_id().with("add_custom_pet"),
                    Sense::click(),
                )
                .clicked()
            {
                state.tab = ManagerTab::PixelEditor;
            }
        });

    ui.add_space(18.0);

    // Controls bar matching mockup Screen 1
    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    if ui
                        .checkbox(
                            &mut config.system.multi_pet_mode,
                            "Spawn Multiple Pets on Desktop",
                        )
                        .changed()
                    {
                        actions.push(ManagerAction::SaveConfig);
                    }
                    if ui
                        .checkbox(&mut config.system.always_on_top, "Pet Always on Top")
                        .changed()
                    {
                        actions.push(ManagerAction::SetAlwaysOnTop(config.system.always_on_top));
                    }
                    let mut vis = pets_visible;
                    if ui.checkbox(&mut vis, "Show Pet on Desktop").changed() {
                        actions.push(ManagerAction::TogglePetsVisible);
                    }
                    ui.add_space(6.0);
                    let px = (FRAME_SIZE as f32 * config.physics.scale).round() as i32;
                    ui.horizontal(|ui| {
                        ui.label("Size Scale:");
                        if ui
                            .add(
                                egui::Slider::new(&mut config.physics.scale, 1.0..=4.0)
                                    .step_by(0.5)
                                    .suffix("x"),
                            )
                            .changed()
                        {
                            config.sanitize();
                            world.physics.scale = config.physics.scale;
                            actions.push(ManagerAction::SaveConfig);
                        }
                        ui.label(
                            RichText::new(format!("({px}x{px} px true scale)"))
                                .size(11.5)
                                .color(theme::TEXT_MUTED),
                        );
                    });
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let spawn_btn = egui::Button::new(
                        RichText::new("SPAWN PET")
                            .strong()
                            .size(14.0)
                            .color(Color32::from_rgb(10, 20, 14)),
                    )
                    .fill(theme::ACCENT_GREEN)
                    .min_size(Vec2::new(150.0, 44.0));
                    if ui.add(spawn_btn).clicked() {
                        actions.push(ManagerAction::SpawnPet {
                            species: state.selected_species.clone(),
                            skin_id: state.selected_skin_id.clone(),
                            accessory: state.selected_accessory,
                        });
                    }
                });
            });
        });

    ui.add_space(16.0);
    ui.label(
        RichText::new(format!("Active Desktop Pets ({})", world.pets.len()))
            .strong()
            .size(15.0),
    );
    ui.add_space(6.0);

    for pet in &world.pets {
        egui::Frame::NONE
            .fill(theme::BG_CARD)
            .stroke(Stroke::new(1.0, theme::BORDER))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    draw_skin_preview(
                        ui,
                        assets,
                        skin_textures,
                        &pet.species,
                        &pet.skin_id,
                        pet.accessory,
                        accessory_textures,
                        pet.state.animation(),
                        pet.anim_time,
                        36.0,
                        false,
                    );
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&pet.name).strong());
                        ui.label(
                            RichText::new(format!(
                                "{} • {} • {}",
                                pet.species.display_name(),
                                assets.get_skin(&pet.skin_id).manifest.name,
                                pet.state.display_name()
                            ))
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Remove").clicked() {
                            actions.push(ManagerAction::RemovePet(pet.id));
                        }
                        if ui.small_button("Customize").clicked() {
                            state.selected_pet_id = Some(pet.id);
                            state.selected_species = pet.species.clone();
                            state.selected_skin_id = pet.skin_id.clone();
                            state.selected_accessory = pet.accessory;
                            state.tab = ManagerTab::Skins;
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }
}

fn render_skins(
    ui: &mut egui::Ui,
    state: &mut ManagerState,
    world: &PetWorld,
    assets: &AssetManager,
    skin_textures: &HashMap<String, (u64, TextureHandle)>,
    accessory_textures: &HashMap<AccessoryId, TextureHandle>,
    actions: &mut Vec<ManagerAction>,
) {
    ui.heading(
        RichText::new("Skins, Outfits & Accessories")
            .size(20.0)
            .strong(),
    );
    ui.add_space(10.0);

    ui.horizontal_top(|ui| {
        // Left preview card + actions (always visible without scrolling)
        egui::Frame::NONE
            .fill(theme::BG_PANEL)
            .stroke(Stroke::new(1.0, theme::BORDER))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.set_min_width(210.0);
                ui.set_max_width(220.0);
                ui.vertical_centered(|ui| {
                    let skin = assets.get_skin(&state.selected_skin_id);
                    ui.label(
                        RichText::new(state.selected_species.display_name().to_uppercase())
                            .strong()
                            .color(theme::ACCENT_CYAN),
                    );
                    ui.add_space(6.0);
                    egui::Frame::NONE
                        .fill(theme::BG_CARD)
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            draw_skin_preview(
                                ui,
                                assets,
                                skin_textures,
                                &state.selected_species,
                                &skin.manifest.id,
                                state.selected_accessory,
                                accessory_textures,
                                state.preview_anim,
                                state.preview_time,
                                128.0,
                                true,
                            );
                        });
                    ui.add_space(6.0);
                    ui.label(RichText::new(&skin.manifest.name).strong());
                    let acc_color = if state.selected_accessory == AccessoryId::None {
                        theme::TEXT_MUTED
                    } else {
                        theme::ACCENT_CYAN
                    };
                    ui.label(
                        RichText::new(format!(
                            "Accessory: {}",
                            state.selected_accessory.display_name()
                        ))
                        .size(11.5)
                        .color(acc_color),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Animation States")
                            .size(11.5)
                            .color(theme::TEXT_MUTED),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for kind in [
                            AnimationKind::Idle,
                            AnimationKind::Walk,
                            AnimationKind::Jump,
                            AnimationKind::Play,
                            AnimationKind::Eat,
                            AnimationKind::Sleep,
                            AnimationKind::Pet,
                        ] {
                            let active = state.preview_anim == kind;
                            if ui.selectable_label(active, kind.display_name()).clicked() {
                                state.preview_anim = kind;
                            }
                        }
                    });
                    ui.add_space(10.0);
                    let apply_btn = egui::Button::new(
                        RichText::new("Apply Skin")
                            .strong()
                            .color(Color32::from_rgb(10, 20, 14)),
                    )
                    .fill(theme::ACCENT_GREEN)
                    .min_size(Vec2::new(184.0, 32.0));
                    if ui.add(apply_btn).clicked()
                        && let Some(pid) = state.selected_pet_id
                    {
                        actions.push(ManagerAction::ApplySkin {
                            pet_id: pid,
                            skin_id: state.selected_skin_id.clone(),
                            accessory: state.selected_accessory,
                        });
                    }
                    ui.add_space(6.0);
                    if ui
                        .add(
                            egui::Button::new("Edit in Pixel Editor")
                                .min_size(Vec2::new(184.0, 26.0)),
                        )
                        .clicked()
                    {
                        let skin = assets.get_skin(&state.selected_skin_id);
                        state.editor.load_from_skin(skin);
                        state.tab = ManagerTab::PixelEditor;
                    }
                    ui.add_space(4.0);
                    if ui
                        .add(
                            egui::Button::new("Export to Assets/Custom")
                                .min_size(Vec2::new(184.0, 26.0)),
                        )
                        .clicked()
                    {
                        actions.push(ManagerAction::ExportSkinToCustom(
                            state.selected_skin_id.clone(),
                        ));
                    }
                });
            });

        ui.add_space(14.0);

        // Right column: Target Pet + Species + Accessories (immediately visible) + Skins
        ui.vertical(|ui| {
            // Target pet selector
            if !world.pets.is_empty() {
                ui.horizontal(|ui| {
                    ui.label("Target Pet:");
                    egui::ComboBox::from_id_salt("skin_target_pet")
                        .selected_text(
                            world
                                .pets
                                .iter()
                                .find(|p| Some(p.id) == state.selected_pet_id)
                                .map(|p| p.name.as_str())
                                .unwrap_or("Select Pet"),
                        )
                        .show_ui(ui, |ui| {
                            for pet in &world.pets {
                                if ui
                                    .selectable_label(
                                        state.selected_pet_id == Some(pet.id),
                                        &pet.name,
                                    )
                                    .clicked()
                                {
                                    state.selected_pet_id = Some(pet.id);
                                    state.selected_species = pet.species.clone();
                                    state.selected_skin_id = pet.skin_id.clone();
                                    state.selected_accessory = pet.accessory;
                                }
                            }
                        });
                });
                ui.add_space(6.0);
            }

            ui.label(RichText::new("Species").strong());
            ui.horizontal_wrapped(|ui| {
                for sp in SpeciesId::BUILTIN {
                    let active = state.selected_species == sp;
                    if ui.selectable_label(active, sp.display_name()).clicked() {
                        state.selected_species = sp.clone();
                        state.selected_skin_id = sp.default_skin_id().to_string();
                    }
                }
            });
            ui.add_space(10.0);

            // Prominent Accessories section right above Skins (no scrolling needed)
            egui::Frame::NONE
                .fill(theme::BG_PANEL)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Accessories").strong());
                        ui.label(
                            RichText::new("Click to equip instantly")
                                .size(11.0)
                                .color(theme::TEXT_MUTED),
                        );
                    });
                    ui.add_space(6.0);
                    let inner_avail = (ui.available_width() - 22.0).max(240.0);
                    let acc_cols: usize = if inner_avail >= 360.0 { 4 } else { 3 };
                    let acc_tile_w = ((inner_avail - (acc_cols as f32 - 1.0) * 6.0)
                        / acc_cols as f32)
                        .clamp(76.0, 124.0);
                    egui::Grid::new("accessories_grid")
                        .num_columns(acc_cols)
                        .spacing(Vec2::new(6.0, 6.0))
                        .show(ui, |ui| {
                            for (idx, acc) in AccessoryId::ALL.iter().enumerate() {
                                let selected = state.selected_accessory == *acc;
                                let resp = egui::Frame::NONE
                                    .fill(if selected {
                                        theme::ACCENT_GREEN_DIM
                                    } else {
                                        theme::BG_CARD
                                    })
                                    .stroke(Stroke::new(
                                        if selected { 2.0 } else { 1.0 },
                                        if selected {
                                            theme::ACCENT_GREEN
                                        } else {
                                            theme::BORDER
                                        },
                                    ))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(egui::Margin::symmetric(6, 5))
                                    .show(ui, |ui| {
                                        ui.set_min_size(Vec2::new(acc_tile_w - 12.0, 56.0));
                                        ui.set_max_width(acc_tile_w - 12.0);
                                        ui.vertical_centered(|ui| {
                                            let (r, _) = ui.allocate_exact_size(
                                                Vec2::splat(30.0),
                                                Sense::hover(),
                                            );
                                            if *acc == AccessoryId::None {
                                                ui.painter().text(
                                                    r.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    "—",
                                                    egui::FontId::proportional(18.0),
                                                    theme::TEXT_MUTED,
                                                );
                                            } else if let Some(tex) = accessory_textures.get(acc) {
                                                ui.painter().image(
                                                    tex.id(),
                                                    r,
                                                    Rect::from_min_max(
                                                        Pos2::ZERO,
                                                        Pos2::new(1.0, 1.0),
                                                    ),
                                                    Color32::WHITE,
                                                );
                                            }
                                            ui.label(
                                                RichText::new(acc.display_name()).size(11.0).color(
                                                    if selected {
                                                        theme::TEXT_PRIMARY
                                                    } else {
                                                        theme::TEXT_MUTED
                                                    },
                                                ),
                                            );
                                        });
                                    });
                                if ui
                                    .interact(
                                        resp.response.rect,
                                        ui.scope_id().with(format!("acc_{acc:?}")),
                                        Sense::click(),
                                    )
                                    .clicked()
                                {
                                    state.selected_accessory = *acc;
                                    if let Some(pid) = state.selected_pet_id {
                                        actions.push(ManagerAction::SetAccessory {
                                            pet_id: pid,
                                            accessory: *acc,
                                        });
                                    }
                                }
                                if (idx + 1) % acc_cols == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                });

            ui.add_space(12.0);
            ui.label(RichText::new("Available Skins").strong());
            ui.add_space(6.0);

            let mut skins = assets.skins_for_species(&state.selected_species);
            if skins.is_empty() {
                skins = assets.all_skins().collect();
            }

            let skins_avail = ui.available_width().max(260.0);
            let skin_cols: usize = 3;
            let skin_tile_w = ((skins_avail - (skin_cols as f32 - 1.0) * 10.0) / skin_cols as f32)
                .clamp(108.0, 168.0);
            egui::Grid::new("skins_grid")
                .num_columns(skin_cols)
                .spacing(Vec2::new(10.0, 10.0))
                .show(ui, |ui| {
                    for (idx, skin) in skins.iter().enumerate() {
                        let selected = state.selected_skin_id == skin.manifest.id;
                        let resp = egui::Frame::NONE
                            .fill(if selected {
                                theme::ACCENT_GREEN_DIM
                            } else {
                                theme::BG_CARD
                            })
                            .stroke(Stroke::new(
                                if selected { 2.0 } else { 1.0 },
                                if selected {
                                    theme::ACCENT_GREEN
                                } else {
                                    theme::BORDER
                                },
                            ))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_min_size(Vec2::new(skin_tile_w - 16.0, 96.0));
                                ui.set_max_width(skin_tile_w - 16.0);
                                ui.vertical_centered(|ui| {
                                    draw_skin_preview(
                                        ui,
                                        assets,
                                        skin_textures,
                                        &state.selected_species,
                                        &skin.manifest.id,
                                        AccessoryId::None,
                                        accessory_textures,
                                        AnimationKind::Idle,
                                        0.0,
                                        52.0,
                                        false,
                                    );
                                    ui.label(RichText::new(&skin.manifest.name).size(11.5));
                                    let (badge, badge_col) = if skin.is_custom {
                                        ("Custom", theme::ACCENT_CYAN)
                                    } else if skin.is_retro {
                                        ("Retro V1", theme::ACCENT_AMBER)
                                    } else {
                                        ("Classic Pixel", theme::ACCENT_GREEN)
                                    };
                                    ui.label(RichText::new(badge).size(9.5).color(badge_col));
                                });
                            });
                        if ui
                            .interact(
                                resp.response.rect,
                                ui.scope_id().with(&skin.manifest.id),
                                Sense::click(),
                            )
                            .clicked()
                        {
                            state.selected_skin_id = skin.manifest.id.clone();
                        }
                        if (idx + 1) % 3 == 0 {
                            ui.end_row();
                        }
                    }
                });
        });
    });
}

fn render_pixel_editor(
    ui: &mut egui::Ui,
    state: &mut ManagerState,
    assets: &AssetManager,
    actions: &mut Vec<ManagerAction>,
) {
    ui.heading(
        RichText::new("Custom Pixel Editor & Importer (32×32)")
            .size(20.0)
            .strong(),
    );
    ui.label(
        RichText::new("Draw sprites directly, switch animation frames, or import PNG/JSON sprite sheets with live Hot-Reload.")
            .color(theme::TEXT_MUTED),
    );
    ui.add_space(10.0);

    ui.horizontal(|ui| {
        ui.label("Skin Name:");
        ui.add(egui::TextEdit::singleline(&mut state.editor.skin_name).desired_width(170.0));
        ui.label("Species:");
        egui::ComboBox::from_id_salt("editor_species")
            .selected_text(state.editor.species.display_name())
            .show_ui(ui, |ui| {
                for sp in SpeciesId::BUILTIN {
                    if ui
                        .selectable_label(state.editor.species == sp, sp.display_name())
                        .clicked()
                    {
                        state.editor.species = sp;
                    }
                }
            });
        if ui.button("Load Selected Skin").clicked() {
            let skin = assets.get_skin(&state.selected_skin_id);
            state.editor.load_from_skin(skin);
        }
    });

    ui.add_space(10.0);

    ui.horizontal_top(|ui| {
        // 32x32 pixel grid canvas
        let cell = 11.0;
        let canvas_size = cell * FRAME_SIZE as f32;
        let (rect, response) =
            ui.allocate_exact_size(Vec2::splat(canvas_size), Sense::click_and_drag());
        let painter = ui.painter_at(rect);

        // Checkerboard background + pixels
        let frame_img = state.editor.current_frame_image();
        for y in 0..FRAME_SIZE {
            for x in 0..FRAME_SIZE {
                let pr = Rect::from_min_size(
                    Pos2::new(rect.min.x + x as f32 * cell, rect.min.y + y as f32 * cell),
                    Vec2::splat(cell),
                );
                let bg = if (x + y) % 2 == 0 {
                    Color32::from_rgb(36, 42, 56)
                } else {
                    Color32::from_rgb(28, 33, 45)
                };
                painter.rect_filled(pr, CornerRadius::ZERO, bg);
                let px = *frame_img.get_pixel(x, y);
                if px[3] > 0 {
                    painter.rect_filled(
                        pr,
                        CornerRadius::ZERO,
                        Color32::from_rgba_unmultiplied(px[0], px[1], px[2], px[3]),
                    );
                }
            }
        }
        if state.editor.show_grid {
            let grid_stroke = Stroke::new(0.5, Color32::from_rgba_unmultiplied(255, 255, 255, 20));
            for i in 0..=FRAME_SIZE {
                let off = i as f32 * cell;
                painter.line_segment(
                    [
                        Pos2::new(rect.min.x + off, rect.min.y),
                        Pos2::new(rect.min.x + off, rect.max.y),
                    ],
                    grid_stroke,
                );
                painter.line_segment(
                    [
                        Pos2::new(rect.min.x, rect.min.y + off),
                        Pos2::new(rect.max.x, rect.min.y + off),
                    ],
                    grid_stroke,
                );
            }
        }
        painter.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.5, theme::BORDER),
            egui::StrokeKind::Outside,
        );

        // Pointer drawing
        if response.is_pointer_button_down_on()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let gx = ((pos.x - rect.min.x) / cell).floor() as i32;
            let gy = ((pos.y - rect.min.y) / cell).floor() as i32;
            if (0..FRAME_SIZE as i32).contains(&gx) && (0..FRAME_SIZE as i32).contains(&gy) {
                let first_hit = !state.editor_stroke_active;
                state.editor_stroke_active = true;
                state.editor.apply_tool(gx as u32, gy as u32, first_hit);
            }
        } else {
            state.editor_stroke_active = false;
        }

        ui.add_space(16.0);

        // Right toolbar: tools, palette, animation timeline
        ui.vertical(|ui| {
            ui.label(RichText::new("Tools").strong());
            ui.horizontal_wrapped(|ui| {
                for (tool, label) in [
                    (EditorTool::Pencil, "Pencil"),
                    (EditorTool::Eraser, "Eraser"),
                    (EditorTool::Fill, "Fill"),
                    (EditorTool::Eyedropper, "Picker"),
                ] {
                    if ui
                        .selectable_label(state.editor.tool == tool, label)
                        .clicked()
                    {
                        state.editor.tool = tool;
                    }
                }
            });
            ui.checkbox(&mut state.editor.mirror_x, "Mirror X");
            ui.checkbox(&mut state.editor.show_grid, "Show Grid");
            ui.horizontal(|ui| {
                if ui.button("Undo").clicked() {
                    state.editor.undo();
                }
                if ui.button("Redo").clicked() {
                    state.editor.redo();
                }
                if ui.button("Clear Frame").clicked() {
                    state.editor.clear_current_frame();
                }
            });

            ui.add_space(10.0);
            ui.label(RichText::new("Color Palette").strong());
            egui::Grid::new("editor_palette")
                .num_columns(8)
                .spacing(Vec2::splat(4.0))
                .show(ui, |ui| {
                    for (idx, col) in DEFAULT_PALETTE.iter().enumerate() {
                        let c32 = Color32::from_rgb(col[0], col[1], col[2]);
                        let selected = state.editor.color == *col;
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                        ui.painter().rect_filled(r, CornerRadius::same(4), c32);
                        if selected {
                            ui.painter().rect_stroke(
                                r,
                                CornerRadius::same(4),
                                Stroke::new(2.0, Color32::WHITE),
                                egui::StrokeKind::Outside,
                            );
                        }
                        if resp.clicked() {
                            state.editor.color = *col;
                        }
                        if (idx + 1) % 8 == 0 {
                            ui.end_row();
                        }
                    }
                });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Custom:");
                ui.color_edit_button_srgba_unmultiplied(&mut state.editor.color);
            });

            ui.add_space(12.0);
            ui.label(RichText::new("Animation Timeline").strong());
            ui.horizontal_wrapped(|ui| {
                for kind in AnimationKind::ALL {
                    let active = state.editor.active_anim == kind;
                    if ui.selectable_label(active, kind.display_name()).clicked() {
                        state.editor.active_anim = kind;
                        state.editor.active_frame = 0;
                    }
                }
            });
            ui.add_space(4.0);
            let fcount = state.editor.current_frame_count();
            ui.horizontal(|ui| {
                ui.label("Frame:");
                for i in 0..fcount {
                    if ui
                        .selectable_label(state.editor.active_frame == i, format!("{}", i + 1))
                        .clicked()
                    {
                        state.editor.active_frame = i;
                    }
                }
            });

            ui.add_space(12.0);
            if let Some((msg, ok)) = &state.editor.status_message {
                ui.label(RichText::new(msg).size(11.5).color(if *ok {
                    theme::ACCENT_GREEN
                } else {
                    theme::ACCENT_RED
                }));
            }
        });
    });

    ui.add_space(14.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Open Skins Folder (Assets/Custom)").clicked() {
            actions.push(ManagerAction::OpenSkinsFolder);
        }
        if ui.button("Import Sprite Sheet (.png / .json)").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Sprite Sheet or Manifest", &["png", "json"])
                .pick_file()
        {
            actions.push(ManagerAction::ImportSpriteFile(path));
        }
        let save_btn = egui::Button::new(
            RichText::new("Save & Hot-Reload")
                .strong()
                .color(Color32::from_rgb(10, 20, 14)),
        )
        .fill(theme::ACCENT_GREEN)
        .min_size(Vec2::new(165.0, 32.0));
        if ui.add(save_btn).clicked() {
            actions.push(ManagerAction::SaveEditorSkin);
        }
    });

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Or paste file path:")
                .size(11.5)
                .color(theme::TEXT_MUTED),
        );
        ui.add(egui::TextEdit::singleline(&mut state.import_path_input).desired_width(280.0));
        if ui.button("Import Path").clicked() && !state.import_path_input.trim().is_empty() {
            actions.push(ManagerAction::ImportSpriteFile(PathBuf::from(
                state.import_path_input.trim(),
            )));
        }
    });
}

fn render_physics(
    ui: &mut egui::Ui,
    config: &mut AppConfig,
    world: &mut PetWorld,
    actions: &mut Vec<ManagerAction>,
) {
    ui.heading(
        RichText::new("Physics & Behavior Settings")
            .size(20.0)
            .strong(),
    );
    ui.label(
        RichText::new("Tune gravity, movement speed, scale, and autonomous behavior in real time.")
            .color(theme::TEXT_MUTED),
    );
    ui.add_space(14.0);

    let mut changed = false;
    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            changed |= ui
                .add(
                    egui::Slider::new(&mut config.physics.walk_speed, 10.0..=300.0)
                        .text("Movement Speed (px/s)"),
                )
                .changed();
            changed |= ui
                .add(
                    egui::Slider::new(&mut config.physics.gravity, 100.0..=2600.0)
                        .text("Gravity Strength (px/s²)"),
                )
                .changed();
            changed |= ui
                .add(
                    egui::Slider::new(&mut config.physics.jump_height, 80.0..=600.0)
                        .text("Jump Height"),
                )
                .changed();
            changed |= ui
                .add(
                    egui::Slider::new(&mut config.physics.hunger_frequency, 0.05..=1.0)
                        .text("Hunger Frequency"),
                )
                .changed();
            changed |= ui
                .add(
                    egui::Slider::new(&mut config.physics.playfulness, 0.05..=1.0)
                        .text("Playfulness / Interaction Rate"),
                )
                .changed();
            changed |= ui
                .add(
                    egui::Slider::new(&mut config.physics.idle_snooze_timer, 5.0..=90.0)
                        .text("Idle Snooze Timer (s)"),
                )
                .changed();
            changed |= ui
                .add(
                    egui::Slider::new(&mut config.physics.scale, 1.0..=4.0)
                        .step_by(0.5)
                        .suffix("x")
                        .text("Sprite Scale (1x–4x)"),
                )
                .changed();

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            let taskbar_changed = ui
                .checkbox(
                    &mut config.physics.snap_to_taskbar,
                    "Snap to Taskbar (walk on bottom work area)",
                )
                .changed();
            changed |= taskbar_changed;
            if taskbar_changed {
                actions.push(ManagerAction::UpdateMonitorBounds);
            }
            changed |= ui
                .checkbox(
                    &mut config.physics.walk_on_window_ledges,
                    "Walk on Window Title Bars (experimental)",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut config.physics.allow_grab_and_toss,
                    "Allow Grab & Toss (drag with mouse)",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut config.physics.screen_edge_clamping,
                    "Screen Edge Collision Clamping (always recommended)",
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut config.physics.dpi_auto_detect,
                    "DPI Scaling Autodetect",
                )
                .changed();

            ui.add_space(12.0);
            if ui.button("Reset Physics Defaults").clicked() {
                actions.push(ManagerAction::ResetPhysicsDefaults);
            }
        });

    if changed {
        config.sanitize();
        world.physics = config.physics.clone();
        actions.push(ManagerAction::SaveConfig);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_settings(
    ui: &mut egui::Ui,
    state: &ManagerState,
    config: &mut AppConfig,
    assets: &AssetManager,
    monitors: &[MonitorRect],
    backend: SessionBackend,
    tray_available: bool,
    active_pets: usize,
    overlay_fps: f32,
    actions: &mut Vec<ManagerAction>,
) {
    ui.heading(
        RichText::new("System Settings & Diagnostics")
            .size(20.0)
            .strong(),
    );
    ui.add_space(12.0);

    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            let mut auto = config.system.autostart;
            if ui
                .checkbox(&mut auto, "Start Pawsel automatically on login")
                .changed()
            {
                config.system.autostart = auto;
                actions.push(ManagerAction::ToggleAutostart(auto));
            }
            if ui
                .checkbox(
                    &mut config.system.close_to_tray,
                    "Minimize to System Tray on close",
                )
                .changed()
            {
                actions.push(ManagerAction::SaveConfig);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Target Monitor:");
                let current_label = match &config.system.monitor_selection {
                    MonitorSelection::Primary => "Primary Monitor".to_string(),
                    MonitorSelection::All => "All Monitors".to_string(),
                    MonitorSelection::Named(n) => n.clone(),
                };
                egui::ComboBox::from_id_salt("monitor_select")
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(
                                config.system.monitor_selection == MonitorSelection::Primary,
                                "Primary Monitor",
                            )
                            .clicked()
                        {
                            config.system.monitor_selection = MonitorSelection::Primary;
                            actions.push(ManagerAction::UpdateMonitorBounds);
                            actions.push(ManagerAction::SaveConfig);
                        }
                        if ui
                            .selectable_label(
                                config.system.monitor_selection == MonitorSelection::All,
                                "All Monitors",
                            )
                            .clicked()
                        {
                            config.system.monitor_selection = MonitorSelection::All;
                            actions.push(ManagerAction::UpdateMonitorBounds);
                            actions.push(ManagerAction::SaveConfig);
                        }
                        for m in monitors {
                            let target = MonitorSelection::Named(m.name.clone());
                            if ui
                                .selectable_label(
                                    config.system.monitor_selection == target,
                                    format!("{} ({:.0}x{:.0})", m.name, m.width, m.height),
                                )
                                .clicked()
                            {
                                config.system.monitor_selection = target;
                                actions.push(ManagerAction::UpdateMonitorBounds);
                                actions.push(ManagerAction::SaveConfig);
                            }
                        }
                    });
            });
        });

    ui.add_space(12.0);
    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.label(RichText::new("Display & Platform Diagnostics").strong());
            ui.add_space(4.0);
            ui.label(format!("Session Backend: {}", backend.display_name()));
            ui.label(
                RichText::new(backend.notes())
                    .size(11.5)
                    .color(theme::TEXT_MUTED),
            );
            ui.label(format!(
                "Precise Click-Through: {}",
                if backend.supports_precise_click_through() {
                    "Enabled"
                } else {
                    "Limited (compositor restriction)"
                }
            ));
            ui.label(format!(
                "System Tray: {}",
                if tray_available {
                    "Active"
                } else {
                    "Unavailable (fallback mode)"
                }
            ));
            ui.label(format!(
                "Overlay Performance: ~{overlay_fps:.1} FPS  •  Active Pets: {active_pets}"
            ));
            ui.label(format!("Custom Skins Dir: {}", assets.custom_dir.display()));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Open Skins Folder").clicked() {
                    actions.push(ManagerAction::OpenSkinsFolder);
                }
                if ui.button("Reload Custom Skins Now").clicked() {
                    actions.push(ManagerAction::TriggerReload);
                }
            });
        });

    if !assets.errors.is_empty() {
        ui.add_space(12.0);
        egui::Frame::NONE
            .fill(theme::BG_PANEL)
            .stroke(Stroke::new(1.0, theme::ACCENT_RED))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("Custom Skin Validation Errors (fell back safely to default):")
                        .strong()
                        .color(theme::ACCENT_RED),
                );
                for err in &assets.errors {
                    ui.label(RichText::new(err.to_string()).size(11.5));
                }
            });
    }

    if !state.hot_reload_log.is_empty() {
        ui.add_space(12.0);
        ui.label(RichText::new("Recent Hot-Reload Events").strong());
        for line in state.hot_reload_log.iter().rev().take(6) {
            ui.label(RichText::new(line).size(11.5).color(theme::TEXT_MUTED));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_skin_preview(
    ui: &mut egui::Ui,
    assets: &AssetManager,
    skin_textures: &HashMap<String, (u64, TextureHandle)>,
    species: &SpeciesId,
    skin_id: &str,
    accessory: AccessoryId,
    accessory_textures: &HashMap<AccessoryId, TextureHandle>,
    anim: AnimationKind,
    time_secs: f32,
    size: f32,
    draw_preview_fx: bool,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    sprite_render::draw_pet_with_accessory(
        ui.painter(),
        rect,
        assets,
        skin_textures,
        accessory_textures,
        species,
        skin_id,
        accessory,
        anim,
        Facing::Left,
        time_secs,
        1.0,
        None,
        draw_preview_fx,
    );
}
