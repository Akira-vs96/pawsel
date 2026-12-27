use crate::config::PhysicsConfig;

use super::{Facing, LitterPhase, Pet, PetState, SpeciesId, VirtualBounds};

fn pet_ignores_gravity(pet: &Pet) -> bool {
    pet.state == PetState::Dragged
        || pet.species.is_flying_only()
        || pet.state == PetState::Fly
        || (pet.state == PetState::GrabCursor && pet.species.can_fly())
        || pet.wall_climb_side.is_some()
        || (pet.state == PetState::ChaseCursor
            && (pet.species.can_fly()
                || (pet.species == SpeciesId::Duck && pet.chase_reach_active)))
        || (pet.state == PetState::UseLitter
            && (pet.species.can_fly() || pet.litter_phase == LitterPhase::Interacting))
        || (pet.state == PetState::Sleep && pet.species.can_fly())
}

pub fn step_pet_physics(pet: &mut Pet, dt: f32, bounds: &VirtualBounds, physics: &PhysicsConfig) {
    let dt = if dt.is_finite() {
        dt.clamp(0.0, 0.05)
    } else {
        0.0
    };

    if !pet.x.is_finite() {
        pet.x = bounds.x;
    }
    if !pet.y.is_finite() {
        pet.y = bounds.floor_y;
    }
    if !pet.vx.is_finite() {
        pet.vx = 0.0;
    }
    if !pet.vy.is_finite() {
        pet.vy = 0.0;
    }

    let size = pet.pixel_size(physics.scale);
    let floor_y = (bounds.floor_y - size).max(bounds.y);
    let no_gravity = pet_ignores_gravity(pet);

    if pet.state != PetState::Dragged {
        if !no_gravity && !pet.on_ground {
            pet.vy += physics.gravity * dt;
            pet.vy = pet.vy.clamp(-1400.0, 1800.0);
        }

        pet.x += pet.vx * dt;
        pet.y += pet.vy * dt;

        // Horizontal bounce on screen edges
        let min_x = bounds.x;
        let max_x = (bounds.right() - size).max(bounds.x);
        if pet.x <= min_x {
            pet.x = min_x;
            if matches!(pet.state, PetState::Walk | PetState::Play | PetState::Jump) {
                pet.facing = Facing::Right;
                pet.vx = pet.vx.abs();
            } else if !no_gravity {
                pet.vx = pet.vx.abs() * 0.4;
            }
        } else if pet.x >= max_x {
            pet.x = max_x;
            if matches!(pet.state, PetState::Walk | PetState::Play | PetState::Jump) {
                pet.facing = Facing::Left;
                pet.vx = -pet.vx.abs();
            } else if !no_gravity {
                pet.vx = -pet.vx.abs() * 0.4;
            }
        }

        // Floor landing & soft bounce (flying-only Bee stays airborne unless resting)
        if !no_gravity {
            if pet.y >= floor_y {
                pet.y = floor_y;
                if pet.vy > 220.0 {
                    pet.vy = -pet.vy * 0.28;
                    pet.vx *= 0.72;
                    pet.squash = 0.76;
                    pet.on_ground = false;
                } else {
                    if !pet.on_ground {
                        pet.squash = 0.84;
                    }
                    pet.vy = 0.0;
                    pet.on_ground = true;
                }
            } else if pet.y < floor_y - 0.5 {
                pet.on_ground = false;
            }
        } else if pet.species.is_flying_only() {
            pet.on_ground = false;
        }
    }

    // Strict 4-sided screen clamping (never let a pet escape off-screen)
    clamp_pet_to_bounds(pet, bounds, physics.scale);
}

pub fn clamp_pet_to_bounds(pet: &mut Pet, bounds: &VirtualBounds, global_scale: f32) {
    let size = pet.pixel_size(global_scale);
    let max_x = (bounds.right() - size).max(bounds.x);
    let max_y = (bounds.bottom() - size).max(bounds.y);
    let min_x = bounds.x;
    let min_y = bounds.y;

    if !pet.x.is_finite() {
        pet.x = min_x;
    }
    if !pet.y.is_finite() {
        pet.y = max_y;
    }

    pet.x = pet.x.clamp(min_x, max_x);
    pet.y = pet.y.clamp(min_y, max_y);
}
