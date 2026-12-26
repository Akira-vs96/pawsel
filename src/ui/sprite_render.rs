use std::collections::HashMap;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, StrokeKind, TextureHandle,
    Vec2,
};

use crate::assets::{AccessoryId, AnimationKind, AssetManager, SpeciesId, accessory_anchor};
use crate::sim::Facing;

#[derive(Debug, Clone, Copy)]
pub struct AnimPose {
    pub offset_x: f32,
    pub offset_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub tint: Color32,
}

impl AnimPose {
    pub fn neutral(base_squash: f32) -> Self {
        Self {
            offset_x: 0.0,
            offset_y: 0.0,
            scale_x: (2.0 - base_squash).clamp(0.8, 1.25),
            scale_y: base_squash.clamp(0.75, 1.2),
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
            let breath = (time_secs * 2.8).sin();
            pose.scale_x *= 1.0 - breath * 0.025;
            pose.scale_y *= 1.0 + breath * 0.03;
        }
        AnimationKind::Walk => {
            let phase = (time_secs * 9.0).sin();
            let hop = phase.abs();
            pose.offset_y = -hop * 0.11;
            pose.scale_x *= 1.05 - hop * 0.08;
            pose.scale_y *= 0.95 + hop * 0.10;
        }
        AnimationKind::Eat => {
            let chew = (time_secs * 8.5).sin();
            let down = chew.max(0.0);
            pose.offset_y = down * 0.03;
            pose.scale_x *= 1.0 + down * 0.05;
            pose.scale_y *= 1.0 - down * 0.06;
        }
        AnimationKind::Sleep => {
            let breath = (time_secs * 1.9).sin();
            pose.offset_y = 0.06;
            pose.scale_x *= 1.06 + breath * 0.03;
            pose.scale_y *= 0.84 - breath * 0.03;
            pose.tint = Color32::from_rgb(218, 224, 248);
        }
        AnimationKind::Pet => {
            let bounce = (time_secs * 11.0).sin().abs();
            pose.offset_y = -bounce * 0.09;
            pose.scale_x *= 1.04 - bounce * 0.04;
            pose.scale_y *= 0.96 + bounce * 0.07;
            pose.tint = Color32::from_rgb(255, 240, 246);
        }
        AnimationKind::Play => {
            let jump = (time_secs * 10.0).sin().abs();
            pose.offset_y = -jump * 0.16;
            pose.scale_x *= 1.06 - jump * 0.11;
            pose.scale_y *= 0.92 + jump * 0.14;
        }
        AnimationKind::Drag => {
            let sway = (time_secs * 10.0).sin();
            pose.offset_x = sway * 0.04;
            pose.scale_x *= 0.93;
            pose.scale_y *= 1.08;
        }
    }

    pose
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
    draw_preview_fx: bool,
) {
    let skin = assets.get_skin(skin_id);
    let pose = compute_anim_pose(anim, time_secs, base_squash, skin.procedural_anim);

    let size_w = base_rect.width() * pose.scale_x;
    let size_h = base_rect.height() * pose.scale_y;
    let draw_x = base_rect.center().x - size_w * 0.5 + pose.offset_x * base_rect.width();
    let draw_y = base_rect.bottom() - size_h + pose.offset_y * base_rect.height();
    let draw_rect = Rect::from_min_size(Pos2::new(draw_x, draw_y), Vec2::new(size_w, size_h));

    let (mut uv0, mut uv1, _) = skin.frame_uv(anim, time_secs);
    if facing == Facing::Right {
        std::mem::swap(&mut uv0[0], &mut uv1[0]);
    }
    let uv = Rect::from_min_max(Pos2::new(uv0[0], uv0[1]), Pos2::new(uv1[0], uv1[1]));

    if let Some((_, tex)) = skin_textures.get(&skin.manifest.id) {
        painter.image(tex.id(), draw_rect, uv, pose.tint);
    }

    // Accessory overlay layer
    if accessory != AccessoryId::None
        && let Some(acc_tex) = accessory_textures.get(&accessory)
    {
        if skin.procedural_anim {
            let anchor = accessory_anchor(species, accessory);
            let rel_x = if facing == Facing::Right {
                1.0 - anchor.rel_x
            } else {
                anchor.rel_x
            };
            let acc_size = draw_rect.width().min(draw_rect.height()) * anchor.rel_size;
            let cx = draw_rect.left() + draw_rect.width() * rel_x;
            let cy = draw_rect.top() + draw_rect.height() * anchor.rel_y;
            let acc_rect = Rect::from_center_size(Pos2::new(cx, cy), Vec2::splat(acc_size));
            let (au0, au1) = if facing == Facing::Right {
                (1.0, 0.0)
            } else {
                (0.0, 1.0)
            };
            painter.image(
                acc_tex.id(),
                acc_rect,
                Rect::from_min_max(Pos2::new(au0, 0.0), Pos2::new(au1, 1.0)),
                pose.tint,
            );
        } else if anim != AnimationKind::Sleep {
            // Retro V1 32x32 sheets already align closely with full-frame overlay coordinates
            let (au0, au1) = if facing == Facing::Right {
                (1.0, 0.0)
            } else {
                (0.0, 1.0)
            };
            painter.image(
                acc_tex.id(),
                draw_rect,
                Rect::from_min_max(Pos2::new(au0, 0.0), Pos2::new(au1, 1.0)),
                Color32::WHITE,
            );
        }
    }

    // Food prop when eating with the new single-frame Classic Pixel art
    if skin.procedural_anim && anim == AnimationKind::Eat {
        let dir = if facing == Facing::Right { 1.0 } else { -1.0 };
        let nib = ((time_secs * 8.0).sin().max(0.0)) * (draw_rect.height() * 0.04);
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

    // Preview-only floating emotions inside Skins & Outfits studio
    if draw_preview_fx {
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
                painter.rect_stroke(r, CornerRadius::ZERO, Stroke::NONE, StrokeKind::Outside);
            }
        }
    }
}

fn draw_food_prop(painter: &egui::Painter, pos: Pos2, species: &SpeciesId, s: f32) {
    let (main, accent) = match species {
        SpeciesId::Bunny | SpeciesId::Custom(_) => (
            Color32::from_rgb(248, 140, 42),
            Color32::from_rgb(68, 178, 78),
        ),
        SpeciesId::Cat => (
            Color32::from_rgb(96, 182, 238),
            Color32::from_rgb(235, 245, 255),
        ),
        SpeciesId::Dog => (
            Color32::from_rgb(245, 240, 226),
            Color32::from_rgb(206, 196, 176),
        ),
        SpeciesId::RedFox => (
            Color32::from_rgb(220, 48, 92),
            Color32::from_rgb(68, 178, 84),
        ),
        SpeciesId::Frog => (
            Color32::from_rgb(72, 72, 92),
            Color32::from_rgb(186, 224, 252),
        ),
        SpeciesId::Duck => (
            Color32::from_rgb(218, 172, 108),
            Color32::from_rgb(246, 224, 178),
        ),
    };
    let px = (2.5 * s).clamp(2.0, 5.0);
    painter.rect_filled(
        Rect::from_center_size(pos, Vec2::new(px * 4.0, px * 2.0)),
        CornerRadius::same(1),
        main,
    );
    painter.rect_filled(
        Rect::from_center_size(
            Pos2::new(pos.x + px * 2.0, pos.y - px * 0.6),
            Vec2::new(px * 1.6, px * 1.6),
        ),
        CornerRadius::same(1),
        accent,
    );
}
