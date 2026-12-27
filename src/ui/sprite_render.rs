use std::collections::HashMap;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Mesh, Pos2, Rect, TextureHandle, TextureId, Vec2,
    emath::Rot2,
};

use crate::assets::{
    AccessoryId, AnimationKind, AssetManager, SpeciesId, accessory_anchor_for_skin_id,
    mirror_anchor_x_64, should_hide_accessory,
};
use crate::sim::Facing;

#[derive(Debug, Clone, Copy)]
pub struct AnimPose {
    pub offset_x: f32,
    pub offset_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rotation_rad: f32,
    pub tint: Color32,
}

impl AnimPose {
    pub fn neutral(base_squash: f32) -> Self {
        Self {
            offset_x: 0.0,
            offset_y: 0.0,
            scale_x: (2.0 - base_squash).clamp(0.76, 1.28),
            scale_y: base_squash.clamp(0.72, 1.25),
            rotation_rad: 0.0,
            tint: Color32::WHITE,
        }
    }
}

pub fn compute_anim_pose(
    kind: AnimationKind,
    time_secs: f32,
    base_squash: f32,
    procedural: bool,
) -> AnimPose {
    let mut pose = AnimPose::neutral(base_squash);
    if !procedural {
        return pose;
    }

    match kind {
        AnimationKind::Idle => {
            // Smooth gentle breathing (2.5% Y) with feet planted
            let breath = (time_secs * 2.4).sin();
            pose.scale_x *= 1.0 - breath * 0.018;
            pose.scale_y *= 1.0 + breath * 0.025;
        }
        AnimationKind::Walk => {
            // Smooth horizontal walk: gentle ±5° waddle tilt and 1–2 px step bob, NO high jumps
            let step = (time_secs * 8.5).sin();
            let step_abs = step.abs();
            pose.offset_y = -step_abs * 0.024;
            pose.rotation_rad = step * 5.0_f32.to_radians();
            pose.scale_x *= 1.0 + step_abs * 0.018;
            pose.scale_y *= 1.0 - step_abs * 0.018;
        }
        AnimationKind::Jump => {
            // Airborne stretch (actual parabolic arc comes from physics pet.y)
            pose.scale_x *= 0.93;
            pose.scale_y *= 1.08;
            pose.rotation_rad = (time_secs * 5.0).sin() * 4.0_f32.to_radians();
        }
        AnimationKind::Eat => {
            // Rapid chewing motion
            let chew = (time_secs * 14.0).sin();
            let down = chew.max(0.0);
            pose.offset_y = down * 0.025;
            pose.scale_x *= 1.0 + down * 0.05;
            pose.scale_y *= 1.0 - down * 0.06;
            pose.rotation_rad = -down * 3.0_f32.to_radians();
        }
        AnimationKind::Sleep => {
            // Flattened on the floor, very slow breathing
            let breath = (time_secs * 1.4).sin();
            pose.offset_y = 0.05;
            pose.scale_x *= 1.10 + breath * 0.022;
            pose.scale_y *= 0.80 - breath * 0.022;
            pose.tint = Color32::from_rgb(214, 222, 248);
        }
        AnimationKind::Pet => {
            let bounce = (time_secs * 11.0).sin().abs();
            pose.offset_y = -bounce * 0.07;
            pose.scale_x *= 1.04 - bounce * 0.04;
            pose.scale_y *= 0.96 + bounce * 0.07;
            pose.rotation_rad = (time_secs * 12.0).sin() * 4.0_f32.to_radians();
            pose.tint = Color32::from_rgb(255, 240, 246);
        }
        AnimationKind::Play => {
            let jump = (time_secs * 10.0).sin().abs();
            pose.offset_y = -jump * 0.14;
            pose.scale_x *= 1.06 - jump * 0.10;
            pose.scale_y *= 0.92 + jump * 0.12;
            pose.rotation_rad = (time_secs * 9.0).sin() * 5.0_f32.to_radians();
        }
        AnimationKind::Drag => {
            let sway = (time_secs * 7.5).sin();
            pose.offset_x = sway * 0.03;
            pose.scale_x *= 0.93;
            pose.scale_y *= 1.08;
            pose.rotation_rad = sway * 7.0_f32.to_radians();
        }
    }

    pose
}

fn paint_textured_quad(
    painter: &egui::Painter,
    rect: Rect,
    uv: Rect,
    tex_id: TextureId,
    tint: Color32,
    rotation_rad: f32,
    pivot: Pos2,
) {
    if rotation_rad.abs() <= 0.0005 {
        painter.image(tex_id, rect, uv, tint);
        return;
    }
    let mut mesh = Mesh::with_texture(tex_id);
    mesh.add_rect_with_uv(rect, uv, tint);
    mesh.rotate(Rot2::from_angle(rotation_rad), pivot);
    painter.add(mesh);
}

/// Maps Jump / airborne physics state to the 4-frame Jump animation:
/// 0 = crouch/anticipation, 1 = rising upward, 2 = apex / descending, 3 = landing crouch.
pub fn jump_phase_frame(vy: f32, on_ground: bool, state_timer: f32, is_jump_state: bool) -> u32 {
    if is_jump_state && state_timer > 1.52 {
        0
    } else if !on_ground && vy < -50.0 {
        1
    } else if !on_ground && vy < 140.0 {
        2
    } else {
        3
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_pet_with_accessory(
    painter: &egui::Painter,
    base_rect: Rect,
    assets: &AssetManager,
    skin_textures: &HashMap<String, (u64, TextureHandle)>,
    accessory_textures: &HashMap<AccessoryId, TextureHandle>,
    species: &SpeciesId,
    skin_id: &str,
    accessory: AccessoryId,
    anim: AnimationKind,
    facing: Facing,
    time_secs: f32,
    base_squash: f32,
    forced_frame: Option<u32>,
    draw_preview_fx: bool,
) {
    let skin = assets.get_skin(skin_id);
    let procedural = skin.uses_procedural_anim(anim);
    let is_multiframe = !skin.procedural_anim && !skin.is_retro && !skin.is_custom;
    let pose = compute_anim_pose(anim, time_secs, base_squash, procedural);

    let size_w = base_rect.width() * pose.scale_x;
    let size_h = base_rect.height() * pose.scale_y;
    let draw_x = base_rect.center().x - size_w * 0.5 + pose.offset_x * base_rect.width();
    let draw_y = base_rect.bottom() - size_h + pose.offset_y * base_rect.height();
    let draw_rect = Rect::from_min_size(Pos2::new(draw_x, draw_y), Vec2::new(size_w, size_h));
    let pivot = Pos2::new(draw_rect.center().x, draw_rect.bottom());

    let (mut uv0, mut uv1, _) = match forced_frame {
        Some(idx) => skin.frame_uv_at(anim, idx),
        None => skin.frame_uv(anim, time_secs),
    };
    if facing == Facing::Right {
        std::mem::swap(&mut uv0[0], &mut uv1[0]);
    }
    let uv = Rect::from_min_max(Pos2::new(uv0[0], uv0[1]), Pos2::new(uv1[0], uv1[1]));

    if let Some((_, tex)) = skin_textures.get(&skin.manifest.id) {
        paint_textured_quad(
            painter,
            draw_rect,
            uv,
            tex.id(),
            pose.tint,
            pose.rotation_rad,
            pivot,
        );
    }

    // Accessory overlay layer — unified 64x64 landmark anchor math with proper mirroring
    if !should_hide_accessory(accessory, anim, skin.is_retro)
        && let Some(acc_tex) = accessory_textures.get(&accessory)
    {
        let anchor = accessory_anchor_for_skin_id(
            species,
            &skin.manifest.id,
            accessory,
            anim,
            is_multiframe,
        );
        let rel_x = mirror_anchor_x_64(anchor.rel_x * 64.0, facing == Facing::Right) / 64.0;
        let acc_size = draw_rect.width().min(draw_rect.height()) * anchor.rel_size;
        let cx = draw_rect.left() + draw_rect.width() * rel_x;
        let cy = draw_rect.top() + draw_rect.height() * anchor.rel_y;
        let acc_rect = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(acc_size));
        // backpack.png has its shoulder strap on the RIGHT edge, so flip horizontally when
        // facing LEFT so the strap wraps forward over the pet's shoulder.
        let flip_u = if accessory == AccessoryId::Backpack {
            facing != Facing::Right
        } else {
            facing == Facing::Right
        };
        let (au0, au1) = if flip_u { (1.0, 0.0) } else { (0.0, 1.0) };
        paint_textured_quad(
            painter,
            acc_rect,
            Rect::from_min_max(Pos2::new(au0, 0.0), Pos2::new(au1, 1.0)),
            acc_tex.id(),
            pose.tint,
            pose.rotation_rad,
            pivot,
        );
    }

    // Food prop when eating with single-frame sprites
    if procedural && anim == AnimationKind::Eat {
        let dir = if facing == Facing::Right { 1.0 } else { -1.0 };
        let nib = ((time_secs * 14.0).sin().max(0.0)) * (draw_rect.height() * 0.035);
        let food_pos = Pos2::new(
            draw_rect.center().x + dir * draw_rect.width() * 0.36,
            draw_rect.bottom() - draw_rect.height() * 0.24 + nib,
        );
        draw_food_prop(
            painter,
            food_pos,
            species,
            (draw_rect.width() / 64.0).max(0.6),
        );
    }

    // Preview-only floating emotions inside Skins & Outfits studio (skip when baked into sprite sheet)
    if draw_preview_fx && !skin.has_baked_fx {
        let bob = (time_secs * 3.0).sin() * 4.0;
        if anim == AnimationKind::Pet {
            draw_pixel_heart(
                painter,
                Pos2::new(
                    base_rect.center().x + base_rect.width() * 0.26,
                    base_rect.top() + 12.0 + bob,
                ),
                Color32::from_rgb(244, 114, 182),
            );
            draw_pixel_heart(
                painter,
                Pos2::new(
                    base_rect.center().x - base_rect.width() * 0.24,
                    base_rect.top() + 22.0 - bob * 0.7,
                ),
                Color32::from_rgb(251, 146, 198),
            );
        } else if anim == AnimationKind::Sleep {
            painter.text(
                Pos2::new(base_rect.right() - 16.0, base_rect.top() + 18.0 + bob),
                Align2::CENTER_CENTER,
                "Zzz",
                FontId::monospace(14.0),
                Color32::from_rgb(148, 197, 255),
            );
        }
    }
}

pub fn pixel_cursor_anchor(species: &SpeciesId, facing: Facing) -> (f32, f32) {
    let (rel_x_left, rel_y) = match species {
        SpeciesId::Parrot | SpeciesId::Duck => (0.06, 0.46),
        SpeciesId::Frog => (0.04, 0.46),
        SpeciesId::Bee => (0.20, 0.70),
        SpeciesId::Bunny
        | SpeciesId::Cat
        | SpeciesId::Dog
        | SpeciesId::RedFox
        | SpeciesId::Custom(_) => (0.16, 0.72),
    };
    let rel_x = if facing == Facing::Right {
        1.0 - rel_x_left
    } else {
        rel_x_left
    };
    (rel_x, rel_y)
}

/// Draws a small crisp pixel-art mouse cursor held at the pet's paws / beak / tongue,
/// mirrored horizontally with the pet's facing so it always preserves the pet's active skin.
pub fn draw_grabbed_pixel_cursor(
    painter: &egui::Painter,
    base_rect: Rect,
    species: &SpeciesId,
    facing: Facing,
    time_secs: f32,
) {
    let (ax, ay) = pixel_cursor_anchor(species, facing);
    let wobble_x = (time_secs * 14.0).sin() * 1.4;
    let wobble_y = (time_secs * 11.0).cos() * 1.0;
    let tip = Pos2::new(
        base_rect.left() + base_rect.width() * ax + wobble_x,
        base_rect.top() + base_rect.height() * ay + wobble_y,
    );

    if *species == SpeciesId::Frog {
        let mouth_rel_x = if facing == Facing::Right { 0.72 } else { 0.28 };
        let mouth = Pos2::new(
            base_rect.left() + base_rect.width() * mouth_rel_x,
            base_rect.top() + base_rect.height() * 0.50,
        );
        let stroke_w = (base_rect.width() * 0.055).clamp(2.5, 5.5);
        painter.line_segment(
            [mouth, tip],
            egui::Stroke::new(stroke_w + 1.5, Color32::from_rgb(138, 42, 76)),
        );
        painter.line_segment(
            [mouth, tip],
            egui::Stroke::new(stroke_w, Color32::from_rgb(244, 114, 152)),
        );
    }

    const CURSOR_BMP: [&str; 14] = [
        "#.........",
        "##........",
        "#W#.......",
        "#WW#......",
        "#WWW#.....",
        "#WWWW#....",
        "#WWWWW#...",
        "#WWWWWW#..",
        "#WWWWWS#..",
        "#WW####...",
        "#W#W#.....",
        "##.#W#....",
        "...#S#....",
        "....##....",
    ];

    let p = (base_rect.width() / 44.0).clamp(1.3, 3.2);
    let flip = facing == Facing::Right;
    let cols = CURSOR_BMP[0].len() as f32;
    let outline = Color32::from_rgb(20, 22, 32);
    let fill = Color32::from_rgb(248, 250, 255);
    let shade = Color32::from_rgb(198, 206, 220);

    let ox = if flip { tip.x - cols * p } else { tip.x };
    let oy = tip.y;

    for (row, line) in CURSOR_BMP.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            let color = match ch {
                '#' => outline,
                'W' => fill,
                'S' => shade,
                _ => continue,
            };
            let draw_col = if flip { line.len() - 1 - col } else { col };
            let r = Rect::from_min_size(
                Pos2::new(ox + draw_col as f32 * p, oy + row as f32 * p),
                Vec2::splat(p),
            );
            painter.rect_filled(r, CornerRadius::ZERO, color);
        }
    }
}

pub fn draw_pixel_heart(painter: &egui::Painter, center: Pos2, color: Color32) {
    let p = 2.0;
    let pattern: [&str; 5] = [".#.#.", "#####", "#####", ".###.", "..#.."];
    let ox = center.x - 2.5 * p;
    let oy = center.y - 2.5 * p;
    for (row, line) in pattern.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            if ch == '#' {
                let r = Rect::from_min_size(
                    Pos2::new(ox + col as f32 * p, oy + row as f32 * p),
                    Vec2::splat(p),
                );
                painter.rect_filled(r, CornerRadius::ZERO, color);
            }
        }
    }
}

fn draw_food_prop(painter: &egui::Painter, pos: Pos2, species: &SpeciesId, s: f32) {
    let p = (2.4 * s).clamp(2.0, 5.0);
    let draw_px = |dx: f32, dy: f32, w: f32, h: f32, col: Color32| {
        painter.rect_filled(
            Rect::from_center_size(
                Pos2::new(pos.x + dx * p, pos.y + dy * p),
                Vec2::new(w * p, h * p),
            ),
            CornerRadius::ZERO,
            col,
        );
    };
    match species {
        SpeciesId::Bunny | SpeciesId::Custom(_) => {
            // Carrot with leafy top
            let orange = Color32::from_rgb(248, 140, 42);
            let shade = Color32::from_rgb(214, 102, 24);
            let leaf = Color32::from_rgb(68, 182, 78);
            draw_px(-1.0, 0.0, 3.2, 1.8, orange);
            draw_px(0.8, 0.1, 1.8, 1.2, shade);
            draw_px(-2.4, -0.5, 1.3, 1.2, leaf);
            draw_px(-2.0, -1.3, 1.1, 1.0, leaf);
        }
        SpeciesId::Cat => {
            // Pixel fish with tail fin
            let blue = Color32::from_rgb(86, 178, 238);
            let light = Color32::from_rgb(208, 236, 255);
            let eye = Color32::from_rgb(24, 34, 52);
            draw_px(-0.2, 0.0, 3.6, 2.0, blue);
            draw_px(-0.2, 0.5, 2.4, 0.8, light);
            draw_px(2.1, -0.6, 1.2, 1.0, blue);
            draw_px(2.1, 0.6, 1.2, 1.0, blue);
            draw_px(-1.1, -0.3, 0.6, 0.6, eye);
        }
        SpeciesId::Dog => {
            // Classic bone
            let bone = Color32::from_rgb(246, 240, 224);
            let shade = Color32::from_rgb(204, 194, 174);
            draw_px(0.0, 0.0, 3.4, 1.1, bone);
            draw_px(-1.9, -0.5, 1.2, 1.1, bone);
            draw_px(-1.9, 0.5, 1.2, 1.1, shade);
            draw_px(1.9, -0.5, 1.2, 1.1, bone);
            draw_px(1.9, 0.5, 1.2, 1.1, shade);
        }
        SpeciesId::RedFox => {
            // Juicy berry with leaf
            let berry = Color32::from_rgb(224, 52, 92);
            let hi = Color32::from_rgb(252, 148, 178);
            let leaf = Color32::from_rgb(68, 182, 84);
            draw_px(0.0, 0.2, 2.6, 2.4, berry);
            draw_px(-0.6, -0.3, 0.8, 0.8, hi);
            draw_px(0.4, -1.2, 1.4, 0.9, leaf);
        }
        SpeciesId::Frog => {
            // Tiny winged bug
            let body = Color32::from_rgb(68, 72, 96);
            let wing = Color32::from_rgb(192, 228, 255);
            draw_px(0.0, 0.2, 2.0, 1.3, body);
            draw_px(-0.6, -0.8, 1.2, 1.1, wing);
            draw_px(0.6, -0.8, 1.2, 1.1, wing);
        }
        SpeciesId::Duck => {
            // Golden bread loaf
            let crust = Color32::from_rgb(198, 138, 68);
            let crumb = Color32::from_rgb(246, 222, 168);
            draw_px(0.0, 0.0, 3.4, 2.4, crust);
            draw_px(0.0, 0.2, 2.4, 1.5, crumb);
        }
        SpeciesId::Parrot => {
            // Sunflower seed / nut
            let shell = Color32::from_rgb(176, 122, 68);
            let kernel = Color32::from_rgb(244, 214, 146);
            draw_px(0.0, 0.0, 2.4, 2.8, shell);
            draw_px(0.0, 0.0, 1.2, 1.8, kernel);
        }
        SpeciesId::Bee => {
            // Pink blossom with green stem
            let petal = Color32::from_rgb(244, 118, 162);
            let center = Color32::from_rgb(254, 216, 86);
            let stem = Color32::from_rgb(76, 178, 86);
            draw_px(0.0, 1.2, 0.8, 2.2, stem);
            draw_px(0.0, -0.4, 2.8, 2.2, petal);
            draw_px(0.0, -0.4, 1.0, 1.0, center);
        }
    }
}
