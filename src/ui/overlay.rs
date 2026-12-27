use std::collections::HashMap;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, TextureHandle, Vec2,
};

use crate::assets::{AccessoryId, AnimationKind, AssetManager, SpeciesId};
use crate::sim::{LitterPhase, ParticleKind, PetId, PetState, PetWorld, RectF};
use crate::ui::sprite_render;
use crate::ui::theme;

#[derive(Debug, Clone)]
pub enum OverlayAction {
    Pet(PetId),
    Feed(PetId),
    Sleep(PetId),
    Play(PetId),
    ChaseCursor(PetId),
    UseLitter(PetId),
    PickUp(PetId),
    SetAccessory(PetId, AccessoryId),
    ToggleAlwaysOnTop,
    HidePets,
    Remove(PetId),
    OpenSettings,
    Quit,
}

#[derive(Default)]
pub struct OverlayInteraction {
    pub dragging_pet: Option<PetId>,
    pub drag_start_pos: Option<Pos2>,
    pub drag_moved: bool,
    pub last_drag_pos: Option<(f32, f32)>,
    pub drag_velocity: (f32, f32),
    pub context_menu_pet: Option<PetId>,
    pub context_menu_pos: Option<Pos2>,
    pub context_menu_rect: Option<RectF>,
    pub accessory_submenu_open: bool,
    pub context_submenu_rect: Option<RectF>,
    hover_pet_cooldown: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn render_overlay(
    root_ui: &mut egui::Ui,
    world: &mut PetWorld,
    assets: &AssetManager,
    skin_textures: &HashMap<String, (u64, TextureHandle)>,
    accessory_textures: &HashMap<AccessoryId, TextureHandle>,
    litter_prop_textures: &HashMap<SpeciesId, TextureHandle>,
    interaction: &mut OverlayInteraction,
    always_on_top: bool,
    dt: f32,
) -> Vec<OverlayAction> {
    let ctx = root_ui.ctx().clone();
    let mut actions = Vec::new();
    interaction.hover_pet_cooldown = (interaction.hover_pet_cooldown - dt).max(0.0);

    let panel_frame = egui::Frame::NONE.fill(Color32::TRANSPARENT);
    egui::CentralPanel::default()
        .frame(panel_frame)
        .show(root_ui, |ui| {
            let screen = ui.max_rect();
            let painter = ui.painter();

            // Draw active empty litter / pond / perch / beehive props (pet renders separately in its active skin)
            for prop in &world.props {
                let a = (prop.alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
                if a == 0 {
                    continue;
                }
                let mut prop_rect =
                    Rect::from_min_size(Pos2::new(prop.x, prop.y), Vec2::splat(prop.size));
                if prop.interacting_scene
                    && prop.hide_separate_pet
                    && let Some(owner) = world.get_pet(prop.pet_id)
                {
                    let (sway_x, sway_y) = if owner.state == PetState::UseLitter {
                        (
                            (owner.anim_time * 12.0).sin() * 1.5,
                            (owner.anim_time * 9.0).cos() * 0.6,
                        )
                    } else {
                        ((owner.anim_time * 2.2).sin() * 0.9, 0.0)
                    };
                    prop_rect = prop_rect.translate(Vec2::new(sway_x, sway_y));
                }
                if let Some(tex) = litter_prop_textures
                    .get(&prop.species)
                    .or_else(|| litter_prop_textures.get(&SpeciesId::Bunny))
                {
                    let tint = Color32::from_rgba_unmultiplied(255, 255, 255, a);
                    painter.image(
                        tex.id(),
                        prop_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        tint,
                    );
                }
            }

            // Draw pets with crisp nearest-neighbor scaling + procedural animations + accessory overlay
            for pet in &world.pets {
                let hidden_by_prop = world
                    .props
                    .iter()
                    .any(|pr| pr.pet_id == pet.id && pr.hide_separate_pet);
                if hidden_by_prop {
                    continue;
                }

                let size = pet.pixel_size(world.physics.scale);
                let mut draw_base_rect =
                    Rect::from_min_size(Pos2::new(pet.x, pet.y), Vec2::splat(size));
                let mut draw_squash = pet.squash;

                let seated_in_prop = (pet.state == PetState::UseLitter
                    && pet.litter_phase == LitterPhase::Interacting)
                    || (pet.state == PetState::Sleep && pet.sleep_at_home);

                // Soft ground shadow (only when grounded & not seated on prop / wall-climbing / flying)
                if pet.on_ground
                    && !seated_in_prop
                    && pet.wall_climb_side.is_none()
                    && !pet.species.is_flying_only()
                {
                    let shadow_rect = Rect::from_center_size(
                        Pos2::new(pet.x + size * 0.5, pet.y + size - 3.0),
                        Vec2::new(size * 0.52, (size * 0.12).max(4.0)),
                    );
                    painter.rect_filled(
                        shadow_rect,
                        CornerRadius::same(8),
                        Color32::from_rgba_unmultiplied(0, 0, 0, 75),
                    );
                }

                if pet.state == PetState::UseLitter && pet.litter_phase == LitterPhase::Interacting
                {
                    let dx = (pet.anim_time * 8.5).sin() * 1.5;
                    let dy = -((pet.anim_time * 11.0).sin().abs()) * 1.2;
                    draw_base_rect = draw_base_rect.translate(Vec2::new(dx, dy));
                    draw_squash = (pet.squash * (0.90 + (pet.anim_time * 8.5).sin() * 0.04))
                        .clamp(0.80, 1.05);
                }

                let skin = assets.get_skin(&pet.skin_id);
                let has_4_jump = skin.clip(AnimationKind::Jump).frames >= 4;
                let (anim, forced_frame) = match pet.state {
                    PetState::Fly if pet.species == SpeciesId::Bee => {
                        if pet.bee_dash {
                            (AnimationKind::Jump, None) // Dash/Swoop row 2
                        } else {
                            (AnimationKind::Walk, None) // Cruising Fly row 1
                        }
                    }
                    PetState::Fly if pet.species == SpeciesId::Parrot => {
                        (AnimationKind::Jump, None) // Continuous Fly wing-flap loop
                    }
                    PetState::UseLitter => match pet.litter_phase {
                        LitterPhase::Interacting => (AnimationKind::Idle, None),
                        LitterPhase::Approaching | LitterPhase::Leaving => {
                            if pet.species == SpeciesId::Parrot {
                                (AnimationKind::Jump, None)
                            } else {
                                (AnimationKind::Walk, None)
                            }
                        }
                    },
                    PetState::ChaseCursor => {
                        if matches!(pet.species, SpeciesId::Bee | SpeciesId::Parrot)
                            || (pet.species == SpeciesId::Duck && pet.chase_reach_active)
                            || pet.wall_climb_side.is_some()
                        {
                            (AnimationKind::Jump, None)
                        } else if !pet.on_ground && has_4_jump {
                            (
                                AnimationKind::Jump,
                                Some(sprite_render::jump_phase_frame(pet.vy, false, 0.0, false)),
                            )
                        } else {
                            (AnimationKind::Play, None)
                        }
                    }
                    PetState::GrabCursor => match pet.species {
                        SpeciesId::Bee | SpeciesId::Parrot => (AnimationKind::Jump, None),
                        SpeciesId::Frog => (AnimationKind::Idle, None),
                        _ => (AnimationKind::Play, None),
                    },
                    PetState::Jump if has_4_jump => (
                        AnimationKind::Jump,
                        Some(sprite_render::jump_phase_frame(
                            pet.vy,
                            pet.on_ground,
                            pet.state_timer,
                            true,
                        )),
                    ),
                    PetState::Play if !pet.on_ground && has_4_jump => (
                        AnimationKind::Jump,
                        Some(sprite_render::jump_phase_frame(pet.vy, false, 0.0, false)),
                    ),
                    PetState::Dragged | PetState::Fall if has_4_jump => {
                        (AnimationKind::Jump, Some(2))
                    }
                    _ => (pet.state.animation(), None),
                };

                sprite_render::draw_pet_with_accessory(
                    painter,
                    draw_base_rect,
                    assets,
                    skin_textures,
                    accessory_textures,
                    &pet.species,
                    &pet.skin_id,
                    pet.accessory,
                    anim,
                    pet.facing,
                    pet.anim_time,
                    draw_squash,
                    forced_frame,
                    false,
                );

                // Separate pixel-art mouse cursor overlay so GrabCursor always preserves the active skin
                if pet.state == PetState::GrabCursor {
                    sprite_render::draw_grabbed_pixel_cursor(
                        painter,
                        draw_base_rect,
                        &pet.species,
                        pet.facing,
                        pet.anim_time,
                    );
                }
            }

            // Draw particles
            for p in &world.particles {
                let alpha = (1.0 - (p.age / p.lifetime).clamp(0.0, 1.0)) * 255.0;
                let a = alpha as u8;
                let pos = Pos2::new(p.x, p.y);
                match &p.kind {
                    ParticleKind::Heart => {
                        sprite_render::draw_pixel_heart(
                            painter,
                            pos,
                            Color32::from_rgba_unmultiplied(244, 114, 182, a),
                        );
                    }
                    ParticleKind::Zzz => {
                        let progress = (p.age / p.lifetime).clamp(0.0, 1.0);
                        painter.text(
                            pos,
                            Align2::CENTER_CENTER,
                            "Zzz",
                            FontId::monospace(10.0 + progress * 4.0),
                            Color32::from_rgba_unmultiplied(148, 197, 255, a),
                        );
                    }
                    ParticleKind::Dust => {
                        painter.rect_filled(
                            Rect::from_center_size(pos, Vec2::splat(3.5)),
                            CornerRadius::ZERO,
                            Color32::from_rgba_unmultiplied(210, 214, 224, a),
                        );
                    }
                    ParticleKind::Crumb(rgb) => {
                        painter.rect_filled(
                            Rect::from_center_size(pos, Vec2::splat(4.0)),
                            CornerRadius::ZERO,
                            Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], a),
                        );
                    }
                    ParticleKind::Text(text) => {
                        painter.text(
                            Pos2::new(pos.x + 1.0, pos.y + 1.0),
                            Align2::CENTER_CENTER,
                            text,
                            FontId::monospace(12.0),
                            Color32::from_rgba_unmultiplied(12, 16, 24, a),
                        );
                        painter.text(
                            pos,
                            Align2::CENTER_CENTER,
                            text,
                            FontId::monospace(12.0),
                            Color32::from_rgba_unmultiplied(252, 232, 138, a),
                        );
                    }
                    ParticleKind::Ball => {
                        painter.circle_filled(
                            pos,
                            7.0,
                            Color32::from_rgba_unmultiplied(249, 115, 22, 245),
                        );
                        painter.circle_stroke(
                            pos,
                            7.0,
                            Stroke::new(1.5, Color32::from_rgba_unmultiplied(32, 24, 24, 230)),
                        );
                    }
                }
            }

            // Pointer interaction on pets
            let pointer_pos = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
            let primary_pressed = ctx.input(|i| i.pointer.primary_pressed());
            let primary_down = ctx.input(|i| i.pointer.primary_down());
            let primary_released = ctx.input(|i| i.pointer.primary_released());
            let secondary_pressed = ctx.input(|i| i.pointer.secondary_pressed());

            if primary_pressed && let Some(pos) = pointer_pos {
                let in_menu = interaction
                    .context_menu_rect
                    .is_some_and(|r| r.contains(pos.x, pos.y))
                    || interaction
                        .context_submenu_rect
                        .is_some_and(|r| r.contains(pos.x, pos.y));
                if !in_menu {
                    interaction.context_menu_pet = None;
                    interaction.context_menu_pos = None;
                    interaction.accessory_submenu_open = false;
                    interaction.context_submenu_rect = None;
                    if let Some(pid) = world.pick_pet_at(pos.x, pos.y) {
                        interaction.dragging_pet = Some(pid);
                        interaction.drag_start_pos = Some(pos);
                        interaction.drag_moved = false;
                        interaction.last_drag_pos = Some((pos.x, pos.y));
                        interaction.drag_velocity = (0.0, 0.0);
                    }
                }
            }

            if secondary_pressed && let Some(pos) = pointer_pos {
                interaction.accessory_submenu_open = false;
                interaction.context_submenu_rect = None;
                if let Some(pid) = world.pick_pet_at(pos.x, pos.y) {
                    interaction.context_menu_pet = Some(pid);
                    interaction.context_menu_pos = Some(pos);
                } else {
                    interaction.context_menu_pet = None;
                    interaction.context_menu_pos = None;
                }
            }

            if primary_down && let (Some(pid), Some(pos)) = (interaction.dragging_pet, pointer_pos)
            {
                if let Some(start) = interaction.drag_start_pos
                    && !interaction.drag_moved
                    && pos.distance(start) > 5.0
                {
                    interaction.drag_moved = true;
                    if world.physics.allow_grab_and_toss
                        && let Some(pet) = world.get_pet_mut(pid)
                    {
                        crate::sim::fsm::begin_drag(pet, pos.x, pos.y);
                    }
                }

                if interaction.drag_moved && world.physics.allow_grab_and_toss {
                    if let Some((lx, ly)) = interaction.last_drag_pos
                        && dt > 0.001
                    {
                        let vx = (pos.x - lx) / dt;
                        let vy = (pos.y - ly) / dt;
                        interaction.drag_velocity = (
                            interaction.drag_velocity.0 * 0.55 + vx * 0.45,
                            interaction.drag_velocity.1 * 0.55 + vy * 0.45,
                        );
                    }
                    interaction.last_drag_pos = Some((pos.x, pos.y));
                    let scale = world.physics.scale;
                    if let Some(pet) = world.get_pet_mut(pid) {
                        crate::sim::fsm::update_drag(pet, pos.x, pos.y);
                        let local_bounds = crate::sim::VirtualBounds::from_local_size(
                            screen.width(),
                            screen.height(),
                            0.0,
                        );
                        crate::sim::physics::clamp_pet_to_bounds(pet, &local_bounds, scale);
                    }
                }
            }

            if (primary_released || (!primary_down && interaction.dragging_pet.is_some()))
                && let Some(pid) = interaction.dragging_pet.take()
            {
                if interaction.drag_moved && world.physics.allow_grab_and_toss {
                    let (vx, vy) = interaction.drag_velocity;
                    if let Some(pet) = world.get_pet_mut(pid) {
                        crate::sim::fsm::end_drag(pet, vx, vy);
                    }
                } else {
                    actions.push(OverlayAction::Pet(pid));
                }
                interaction.drag_start_pos = None;
                interaction.drag_moved = false;
                interaction.last_drag_pos = None;
                interaction.drag_velocity = (0.0, 0.0);
            }

            // Gentle hover rubbing pets the animal
            if interaction.dragging_pet.is_none()
                && interaction.hover_pet_cooldown <= 0.0
                && let Some(pos) = pointer_pos
            {
                let delta = ctx.input(|i| i.pointer.delta());
                if delta.length() > 14.0
                    && let Some(pid) = world.pick_pet_at(pos.x, pos.y)
                {
                    actions.push(OverlayAction::Pet(pid));
                    interaction.hover_pet_cooldown = 1.6;
                }
            }

            // Right-click pixel-styled context menu
            if let (Some(pid), Some(anchor)) =
                (interaction.context_menu_pet, interaction.context_menu_pos)
            {
                let Some(pet) = world.get_pet(pid) else {
                    interaction.context_menu_pet = None;
                    interaction.context_menu_rect = None;
                    interaction.accessory_submenu_open = false;
                    interaction.context_submenu_rect = None;
                    return;
                };
                let pet_name = pet.name.clone();
                let food_label = pet.species.food_label();
                let current_accessory = pet.accessory;
                let menu_w = 196.0;
                let menu_h = 408.0;
                let clamped_x = anchor.x.clamp(
                    screen.left() + 8.0,
                    (screen.right() - menu_w - 8.0).max(screen.left() + 8.0),
                );
                let clamped_y = anchor.y.clamp(
                    screen.top() + 8.0,
                    (screen.bottom() - menu_h - 8.0).max(screen.top() + 8.0),
                );
                let menu_pos = Pos2::new(clamped_x, clamped_y);
                let menu_rect = Rect::from_min_size(menu_pos, Vec2::new(menu_w, menu_h));
                interaction.context_menu_rect = Some(RectF {
                    x: menu_rect.min.x,
                    y: menu_rect.min.y,
                    w: menu_rect.width(),
                    h: menu_rect.height(),
                });

                let mut acc_row_y = menu_pos.y + 120.0;
                let area_resp = egui::Area::new(egui::Id::unique("pawsel_pet_context_menu"))
                    .fixed_pos(menu_pos)
                    .order(egui::Order::Foreground)
                    .show(&ctx, |ui| {
                        egui::Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(20, 26, 38, 248))
                            .stroke(Stroke::new(1.5, theme::BORDER))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_min_width(menu_w - 18.0);
                                ui.label(
                                    egui::RichText::new(&pet_name)
                                        .strong()
                                        .color(theme::ACCENT_CYAN),
                                );
                                ui.separator();

                                let top_entries: Vec<(String, OverlayAction)> = vec![
                                    ("Pet".to_string(), OverlayAction::Pet(pid)),
                                    (format!("Feed ({food_label})"), OverlayAction::Feed(pid)),
                                    ("Sleep".to_string(), OverlayAction::Sleep(pid)),
                                    ("Pick Up / Toss".to_string(), OverlayAction::PickUp(pid)),
                                    ("Play".to_string(), OverlayAction::Play(pid)),
                                    (
                                        "Play: Chase Cursor".to_string(),
                                        OverlayAction::ChaseCursor(pid),
                                    ),
                                    (
                                        "Go to Litter / Hive".to_string(),
                                        OverlayAction::UseLitter(pid),
                                    ),
                                ];
                                for (label, act) in top_entries {
                                    let btn = egui::Button::new(
                                        egui::RichText::new(label).color(theme::TEXT_PRIMARY),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE)
                                    .min_size(Vec2::new(menu_w - 22.0, 24.0));
                                    if ui.add(btn).clicked() {
                                        actions.push(act);
                                        interaction.context_menu_pet = None;
                                        interaction.context_menu_pos = None;
                                        interaction.context_menu_rect = None;
                                        interaction.accessory_submenu_open = false;
                                        interaction.context_submenu_rect = None;
                                    }
                                }

                                // Accessory submenu trigger row
                                let acc_label =
                                    format!("Accessory ({}) >", current_accessory.display_name());
                                let acc_fill = if interaction.accessory_submenu_open {
                                    theme::ACCENT_GREEN_DIM
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let acc_btn = egui::Button::new(
                                    egui::RichText::new(acc_label).color(theme::ACCENT_CYAN),
                                )
                                .fill(acc_fill)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(menu_w - 22.0, 24.0));
                                let acc_btn_resp = ui.add(acc_btn);
                                acc_row_y = acc_btn_resp.rect.min.y;
                                if acc_btn_resp.clicked() {
                                    interaction.accessory_submenu_open =
                                        !interaction.accessory_submenu_open;
                                } else if acc_btn_resp.hovered() {
                                    interaction.accessory_submenu_open = true;
                                }

                                let top_label = if always_on_top {
                                    "Always on Top: ON"
                                } else {
                                    "Always on Top: OFF"
                                };
                                let bottom_entries: Vec<(String, OverlayAction)> = vec![
                                    (top_label.to_string(), OverlayAction::ToggleAlwaysOnTop),
                                    ("Hide Pet".to_string(), OverlayAction::HidePets),
                                    ("Settings".to_string(), OverlayAction::OpenSettings),
                                    ("Remove Pet".to_string(), OverlayAction::Remove(pid)),
                                    ("Quit Pawsel".to_string(), OverlayAction::Quit),
                                ];

                                for (label, act) in bottom_entries {
                                    let btn = egui::Button::new(
                                        egui::RichText::new(label).color(theme::TEXT_PRIMARY),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE)
                                    .min_size(Vec2::new(menu_w - 22.0, 24.0));
                                    if ui.add(btn).clicked() {
                                        actions.push(act);
                                        interaction.context_menu_pet = None;
                                        interaction.context_menu_pos = None;
                                        interaction.context_menu_rect = None;
                                        interaction.accessory_submenu_open = false;
                                        interaction.context_submenu_rect = None;
                                    }
                                }
                            });
                    });
                let actual_rect = area_resp.response.rect;
                interaction.context_menu_rect = Some(RectF {
                    x: actual_rect.min.x,
                    y: actual_rect.min.y,
                    w: actual_rect.width(),
                    h: actual_rect.height(),
                });

                if interaction.accessory_submenu_open {
                    let sub_w = 172.0;
                    let sub_h = 224.0;
                    let sub_x = if actual_rect.max.x + sub_w + 8.0 <= screen.right() {
                        actual_rect.max.x - 2.0
                    } else {
                        (actual_rect.min.x - sub_w + 2.0).max(screen.left() + 8.0)
                    };
                    let sub_y = acc_row_y.clamp(
                        screen.top() + 8.0,
                        (screen.bottom() - sub_h - 8.0).max(screen.top() + 8.0),
                    );
                    let sub_pos = Pos2::new(sub_x, sub_y);
                    let sub_area_resp =
                        egui::Area::new(egui::Id::unique("pawsel_pet_accessory_submenu"))
                            .fixed_pos(sub_pos)
                            .order(egui::Order::Foreground)
                            .show(&ctx, |ui| {
                                egui::Frame::NONE
                                    .fill(Color32::from_rgba_unmultiplied(20, 26, 38, 250))
                                    .stroke(Stroke::new(1.5, theme::ACCENT_CYAN))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(egui::Margin::same(6))
                                    .show(ui, |ui| {
                                        ui.set_min_width(sub_w - 14.0);
                                        ui.set_max_width(sub_w - 14.0);
                                        for acc in AccessoryId::ALL {
                                            let active = current_accessory == acc;
                                            let fill = if active {
                                                theme::ACCENT_GREEN_DIM
                                            } else {
                                                Color32::TRANSPARENT
                                            };
                                            let row_resp = egui::Frame::NONE
                                                .fill(fill)
                                                .corner_radius(CornerRadius::same(6))
                                                .inner_margin(egui::Margin::symmetric(6, 3))
                                                .show(ui, |ui| {
                                                    ui.set_width(sub_w - 26.0);
                                                    ui.set_min_height(22.0);
                                                    ui.horizontal(|ui| {
                                                        let (ir, _) = ui.allocate_exact_size(
                                                            Vec2::splat(18.0),
                                                            egui::Sense::hover(),
                                                        );
                                                        if acc == AccessoryId::None {
                                                            ui.painter().text(
                                                                ir.center(),
                                                                Align2::CENTER_CENTER,
                                                                "—",
                                                                FontId::proportional(14.0),
                                                                theme::TEXT_MUTED,
                                                            );
                                                        } else if let Some(tex) =
                                                            accessory_textures.get(&acc)
                                                        {
                                                            ui.painter().image(
                                                                tex.id(),
                                                                ir,
                                                                Rect::from_min_max(
                                                                    Pos2::ZERO,
                                                                    Pos2::new(1.0, 1.0),
                                                                ),
                                                                Color32::WHITE,
                                                            );
                                                        }
                                                        let txt_col = if active {
                                                            theme::ACCENT_GREEN
                                                        } else {
                                                            theme::TEXT_PRIMARY
                                                        };
                                                        let suffix = if active { " *" } else { "" };
                                                        ui.label(
                                                            egui::RichText::new(format!(
                                                                "{}{suffix}",
                                                                acc.display_name()
                                                            ))
                                                            .size(12.0)
                                                            .color(txt_col),
                                                        );
                                                    });
                                                });
                                            if ui
                                                .interact(
                                                    row_resp.response.rect,
                                                    ui.scope_id().with(format!("ctx_acc_{acc:?}")),
                                                    egui::Sense::click(),
                                                )
                                                .clicked()
                                            {
                                                actions.push(OverlayAction::SetAccessory(pid, acc));
                                                interaction.context_menu_pet = None;
                                                interaction.context_menu_pos = None;
                                                interaction.context_menu_rect = None;
                                                interaction.accessory_submenu_open = false;
                                                interaction.context_submenu_rect = None;
                                            }
                                        }
                                    });
                            });
                    let sr = sub_area_resp.response.rect;
                    interaction.context_submenu_rect = Some(RectF {
                        x: sr.min.x,
                        y: sr.min.y,
                        w: sr.width(),
                        h: sr.height(),
                    });
                } else {
                    interaction.context_submenu_rect = None;
                }
            } else {
                interaction.context_menu_rect = None;
                interaction.accessory_submenu_open = false;
                interaction.context_submenu_rect = None;
            }
        });

    actions
}
