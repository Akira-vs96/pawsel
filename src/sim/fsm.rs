use crate::assets::SpeciesId;
use crate::config::PhysicsConfig;

use super::{
    ActiveProp, Facing, LitterPhase, Particle, ParticleKind, Pet, PetId, PetState, Rng,
    VirtualBounds,
};

fn release_pet_prop(pet_id: PetId, props: &mut [ActiveProp]) {
    for prop in props.iter_mut() {
        if prop.pet_id == pet_id {
            prop.fading_out = true;
            prop.hide_separate_pet = false;
            prop.interacting_scene = false;
        }
    }
}

/// Displacement beyond which the pet immediately releases the OS cursor (anti-trap).
pub const GRAB_RESISTANCE_THRESHOLD_PX: f32 = 36.0;

/// Normalized `(rel_x, rel_y)` grab anchor at the pet's paws / beak / tongue,
/// mirrored horizontally when facing right.
pub fn cursor_grab_anchor(species: &SpeciesId, facing: Facing) -> (f32, f32) {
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

fn pick_grab_runaway_target(
    pet: &Pet,
    bounds: &VirtualBounds,
    size: f32,
    rng: &mut Rng,
) -> (f32, f32) {
    let left_x = bounds.x + 28.0;
    let right_x = (bounds.right() - size - 28.0).max(left_x);
    if pet.species.can_fly() {
        let go_right = pet.x + size * 0.5 < bounds.x + bounds.width * 0.5;
        let tx = if go_right {
            rng.range_f32((bounds.x + bounds.width * 0.65).min(right_x), right_x)
        } else {
            rng.range_f32(left_x, (bounds.x + bounds.width * 0.35).max(left_x))
        };
        let min_y = bounds.y + 28.0;
        let max_y = (bounds.floor_y - size - 48.0).max(min_y);
        let ty = rng.range_f32(min_y, max_y);
        (tx, ty)
    } else {
        let floor_y = (bounds.floor_y - size).max(bounds.y);
        let tx = if (pet.x - left_x).abs() >= (right_x - pet.x).abs() {
            left_x
        } else {
            right_x
        };
        (tx, floor_y)
    }
}

fn clear_special_flags(pet: &mut Pet) {
    pet.wall_climb_side = None;
    pet.chase_reach_active = false;
    pet.bee_dash = false;
    pet.sleep_at_home = false;
    pet.last_warped_pos = None;
}

/// Target `(pet.x, pet.y)` seating position inside/on top of each species' empty prop sprite.
pub fn litter_spot_target(species: &SpeciesId, prop: &ActiveProp, size: f32) -> (f32, f32) {
    match species {
        SpeciesId::Cat => (
            prop.x + prop.size * 0.46 - size * 0.5,
            prop.y + prop.size * 0.78 - size,
        ),
        SpeciesId::Bunny | SpeciesId::Custom(_) => (
            prop.x + prop.size * 0.50 - size * 0.5,
            prop.y + prop.size * 0.80 - size,
        ),
        SpeciesId::Dog => (
            prop.x + prop.size * 0.24 - size * 0.35,
            prop.y + prop.size * 0.92 - size,
        ),
        SpeciesId::RedFox => (
            prop.x + prop.size * 0.42 - size * 0.5,
            prop.y + prop.size * 0.88 - size,
        ),
        SpeciesId::Frog => (
            prop.x + prop.size * 0.44 - size * 0.5,
            prop.y + prop.size * 0.76 - size,
        ),
        SpeciesId::Duck => (
            prop.x + prop.size * 0.42 - size * 0.5,
            prop.y + prop.size * 0.82 - size,
        ),
        SpeciesId::Parrot => (
            prop.x + prop.size * 0.50 - size * 0.5,
            prop.y + prop.size * 0.39 - size,
        ),
        SpeciesId::Bee => (
            prop.x + prop.size * 0.62 - size * 0.5,
            prop.y + prop.size * 0.60 - size * 0.5,
        ),
    }
}

pub fn trigger_pet(pet: &mut Pet, scale: f32, out: &mut Vec<Particle>) {
    clear_special_flags(pet);
    pet.state = PetState::Petting;
    pet.state_timer = 2.6;
    pet.vx = 0.0;
    pet.vy = 0.0;
    pet.joy = (pet.joy + 0.18).min(1.0);
    pet.idle_elapsed = 0.0;
    pet.squash = 0.86;
    let size = pet.pixel_size(scale);
    if !pet.has_baked_fx {
        out.push(Particle {
            x: pet.x + size * 0.5,
            y: pet.y + size * 0.15,
            vx: 0.0,
            vy: -36.0,
            age: 0.0,
            lifetime: 1.25,
            kind: ParticleKind::Heart,
        });
    }
    out.push(Particle {
        x: pet.x + size * 0.5,
        y: pet.y - 4.0,
        vx: 6.0,
        vy: -24.0,
        age: 0.0,
        lifetime: 1.2,
        kind: ParticleKind::Text("+Joy!".to_string()),
    });
}

pub fn trigger_feed(pet: &mut Pet, scale: f32, out: &mut Vec<Particle>) {
    clear_special_flags(pet);
    pet.state = PetState::Eat;
    pet.state_timer = 3.2;
    pet.vx = 0.0;
    pet.vy = 0.0;
    pet.hunger = 0.0;
    pet.joy = (pet.joy + 0.12).min(1.0);
    pet.idle_elapsed = 0.0;
    let size = pet.pixel_size(scale);
    out.push(Particle {
        x: pet.x + size * 0.5,
        y: pet.y,
        vx: 0.0,
        vy: -22.0,
        age: 0.0,
        lifetime: 1.3,
        kind: ParticleKind::Text(pet.species.eat_text().to_string()),
    });
}

pub fn trigger_sleep(pet: &mut Pet) {
    clear_special_flags(pet);
    pet.state = PetState::Sleep;
    pet.state_timer = 10.0;
    pet.vx = 0.0;
    pet.vy = 0.0;
    pet.idle_elapsed = 0.0;
    pet.particle_cooldown = 0.2;
}

pub fn trigger_sleep_with_bounds(
    pet: &mut Pet,
    bounds: &VirtualBounds,
    scale: f32,
    rng: &mut Rng,
    props: &mut Vec<ActiveProp>,
) {
    release_pet_prop(pet.id, props);
    trigger_sleep(pet);
    let size = pet.pixel_size(scale);
    let prop_size = (size * 1.45).clamp(72.0, 148.0);
    if pet.species == SpeciesId::Bee {
        let on_right = rng.next_f32() < 0.7;
        let px = if on_right {
            (bounds.right() - prop_size - 10.0).max(bounds.x)
        } else {
            bounds.x + 10.0
        };
        let py = bounds.y + 4.0;
        let prop = ActiveProp {
            pet_id: pet.id,
            species: pet.species.clone(),
            x: px,
            y: py,
            size: prop_size,
            alpha: 0.0,
            fading_out: false,
            is_sleep_prop: true,
            hide_separate_pet: false,
            interacting_scene: false,
        };
        pet.fly_target = Some(litter_spot_target(&pet.species, &prop, size));
        props.push(prop);
        pet.sleep_at_home = false;
        pet.state_timer = 14.0;
    } else if pet.species == SpeciesId::Parrot {
        let max_x = (bounds.right() - prop_size - 16.0).max(bounds.x + 16.0);
        let px = rng.range_f32(bounds.x + 24.0, max_x).clamp(bounds.x, max_x);
        let py = (bounds.y + bounds.height * rng.range_f32(0.28, 0.46)).clamp(
            bounds.y + 12.0,
            (bounds.floor_y - prop_size - 24.0).max(bounds.y + 12.0),
        );
        let prop = ActiveProp {
            pet_id: pet.id,
            species: pet.species.clone(),
            x: px,
            y: py,
            size: prop_size,
            alpha: 0.0,
            fading_out: false,
            is_sleep_prop: true,
            hide_separate_pet: false,
            interacting_scene: false,
        };
        pet.fly_target = Some(litter_spot_target(&pet.species, &prop, size));
        props.push(prop);
        pet.sleep_at_home = false;
        pet.state_timer = 14.0;
    }
}

pub fn trigger_jump(
    pet: &mut Pet,
    physics: &PhysicsConfig,
    rng: &mut Rng,
    out: &mut Vec<Particle>,
) {
    clear_special_flags(pet);
    if pet.species.is_flying_only() {
        pet.state = PetState::Fly;
        pet.bee_dash = true;
        pet.state_timer = 1.6;
        let dir = if pet.facing == Facing::Left {
            -1.0
        } else {
            1.0
        };
        pet.vx = dir * physics.walk_speed * 2.4;
        pet.vy = rng.range_f32(-60.0, 40.0);
        return;
    }
    pet.state = PetState::Jump;
    pet.state_timer = 1.6;
    pet.idle_elapsed = 0.0;
    let dir = match pet.facing {
        Facing::Left => -1.0,
        Facing::Right => 1.0,
    };
    let size = pet.pixel_size(physics.scale);
    pet.vx = dir * physics.walk_speed * 0.95;
    pet.vy = -physics.jump_height * rng.range_f32(0.88, 1.05);
    pet.on_ground = false;
    pet.squash = 1.22; // takeoff stretch
    for side in [-1.0_f32, 1.0] {
        out.push(Particle {
            x: pet.x + size * (0.5 + side * 0.18),
            y: pet.y + size - 3.0,
            vx: side * rng.range_f32(14.0, 28.0),
            vy: rng.range_f32(-18.0, -6.0),
            age: 0.0,
            lifetime: 0.42,
            kind: ParticleKind::Dust,
        });
    }
}

pub fn trigger_play(pet: &mut Pet, physics: &PhysicsConfig, out: &mut Vec<Particle>) {
    clear_special_flags(pet);
    pet.state = PetState::Play;
    pet.state_timer = 4.2;
    pet.idle_elapsed = 0.0;
    let size = pet.pixel_size(physics.scale);
    if pet.on_ground && !pet.species.is_flying_only() {
        pet.vy = -physics.jump_height * 0.85;
        pet.on_ground = false;
        pet.squash = 1.18;
    }
    let dir = match pet.facing {
        Facing::Left => -1.0,
        Facing::Right => 1.0,
    };
    out.push(Particle {
        x: pet.x + size * 0.5 + dir * size * 0.5,
        y: pet.y + size * 0.5,
        vx: dir * 130.0,
        vy: -160.0,
        age: 0.0,
        lifetime: 3.8,
        kind: ParticleKind::Ball,
    });
}

pub fn trigger_chase_cursor(pet: &mut Pet, rng: &mut Rng) {
    clear_special_flags(pet);
    pet.state = PetState::ChaseCursor;
    pet.state_timer = rng.range_f32(6.5, 8.5);
    pet.idle_elapsed = 0.0;
    pet.cursor_chase_cooldown = 0.0;
    pet.bee_dash = pet.species.is_flying_only();
}

pub fn trigger_use_litter(
    pet: &mut Pet,
    bounds: &VirtualBounds,
    scale: f32,
    rng: &mut Rng,
    props: &mut Vec<ActiveProp>,
) {
    release_pet_prop(pet.id, props);
    clear_special_flags(pet);

    let size = pet.pixel_size(scale);
    let prop_size = (size * 1.4).clamp(72.0, 148.0);
    let (px, py) = if pet.species == SpeciesId::Bee {
        let on_right = rng.next_f32() < 0.7;
        let x = if on_right {
            (bounds.right() - prop_size - 10.0).max(bounds.x)
        } else {
            bounds.x + 10.0
        };
        (x, bounds.y + 4.0)
    } else if pet.species == SpeciesId::Parrot {
        let max_x = (bounds.right() - prop_size - 16.0).max(bounds.x + 16.0);
        let x = rng.range_f32(bounds.x + 24.0, max_x).clamp(bounds.x, max_x);
        let y = (bounds.y + bounds.height * rng.range_f32(0.28, 0.48)).clamp(
            bounds.y + 12.0,
            (bounds.floor_y - prop_size - 24.0).max(bounds.y + 12.0),
        );
        (x, y)
    } else {
        let max_x = (bounds.right() - prop_size - 24.0).max(bounds.x + 24.0);
        let offset = if pet.x + size * 0.5 < bounds.x + bounds.width * 0.5 {
            rng.range_f32(size * 1.4, size * 3.0)
        } else {
            -rng.range_f32(size * 2.2, size * 3.8)
        };
        let x = (pet.x + offset).clamp(bounds.x + 24.0, max_x);
        let y = (bounds.floor_y - prop_size).max(bounds.y);
        (x, y)
    };

    let prop = ActiveProp {
        pet_id: pet.id,
        species: pet.species.clone(),
        x: px,
        y: py,
        size: prop_size,
        alpha: 0.0,
        fading_out: false,
        is_sleep_prop: false,
        hide_separate_pet: false,
        interacting_scene: false,
    };
    let spot = litter_spot_target(&pet.species, &prop, size);
    props.push(prop);

    pet.state = PetState::UseLitter;
    pet.litter_phase = LitterPhase::Approaching;
    pet.state_timer = 6.0;
    pet.idle_elapsed = 0.0;
    pet.litter_cooldown = rng.range_f32(35.0, 65.0);
    pet.fly_target = Some(if pet.species.can_fly() {
        spot
    } else {
        (spot.0, (bounds.floor_y - size).max(bounds.y))
    });
}

pub fn begin_drag(pet: &mut Pet, cursor_x: f32, cursor_y: f32) {
    clear_special_flags(pet);
    pet.state = PetState::Dragged;
    pet.vx = 0.0;
    pet.vy = 0.0;
    pet.on_ground = false;
    pet.idle_elapsed = 0.0;
    pet.drag_offset_x = cursor_x - pet.x;
    pet.drag_offset_y = cursor_y - pet.y;
}

pub fn update_drag(pet: &mut Pet, cursor_x: f32, cursor_y: f32) {
    pet.x = cursor_x - pet.drag_offset_x;
    pet.y = cursor_y - pet.drag_offset_y;
}

pub fn end_drag(pet: &mut Pet, vx: f32, vy: f32) {
    pet.state = if pet.species.is_flying_only() {
        PetState::Fly
    } else {
        PetState::Fall
    };
    pet.on_ground = false;
    pet.vx = if vx.is_finite() {
        vx.clamp(-900.0, 900.0)
    } else {
        0.0
    };
    pet.vy = if vy.is_finite() {
        vy.clamp(-900.0, 900.0)
    } else {
        0.0
    };
}

fn pick_fly_target(bounds: &VirtualBounds, size: f32, rng: &mut Rng) -> (f32, f32) {
    let min_x = bounds.x + size * 0.25;
    let max_x = (bounds.right() - size * 1.25).max(min_x);
    let min_y = bounds.y + size * 0.25;
    let max_y = (bounds.floor_y - size * 1.5).max(min_y);
    (rng.range_f32(min_x, max_x), rng.range_f32(min_y, max_y))
}

fn steer_flying_toward(pet: &mut Pet, tx: f32, ty: f32, speed: f32, dt: f32) -> f32 {
    let dx = tx - pet.x;
    let dy = ty - pet.y;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist > 2.0 {
        let nx = dx / dist;
        let ny = dy / dist;
        let blend = (dt * 6.0).min(1.0);
        pet.vx += (nx * speed - pet.vx) * blend;
        pet.vy += (ny * speed - pet.vy) * blend;
        if dx < -4.0 {
            pet.facing = Facing::Left;
        } else if dx > 4.0 {
            pet.facing = Facing::Right;
        }
    } else {
        pet.vx *= 0.8;
        pet.vy *= 0.8;
    }
    dist
}

#[allow(clippy::too_many_arguments)]
pub fn step_pet_fsm(
    pet: &mut Pet,
    dt: f32,
    bounds: &VirtualBounds,
    physics: &PhysicsConfig,
    cursor: Option<(f32, f32)>,
    cursor_speed: f32,
    force_release_grab: bool,
    any_pet_grabbing: &mut bool,
    props: &mut Vec<ActiveProp>,
    rng: &mut Rng,
    out: &mut Vec<Particle>,
) {
    pet.anim_time += dt;
    pet.state_timer -= dt;
    pet.particle_cooldown = (pet.particle_cooldown - dt).max(0.0);
    pet.greeting_cooldown = (pet.greeting_cooldown - dt).max(0.0);
    pet.cursor_chase_cooldown = (pet.cursor_chase_cooldown - dt).max(0.0);
    pet.litter_cooldown = (pet.litter_cooldown - dt).max(0.0);
    pet.hunger = (pet.hunger + dt * 0.015 * physics.hunger_frequency).min(1.0);
    pet.squash += (1.0 - pet.squash) * (dt * 12.0).min(1.0);

    let size = pet.pixel_size(physics.scale);
    let floor_pet_y = (bounds.floor_y - size).max(bounds.y);

    // Ensure non-sleep/non-litter states release any owned prop
    if !matches!(pet.state, PetState::UseLitter | PetState::Sleep) {
        release_pet_prop(pet.id, props);
    }

    match pet.state {
        PetState::Dragged => {
            pet.vx = 0.0;
            pet.vy = 0.0;
        }
        PetState::Fall => {
            if pet.species.is_flying_only() {
                pet.state = PetState::Fly;
                pet.state_timer = rng.range_f32(2.5, 5.0);
                pet.fly_target = Some(pick_fly_target(bounds, size, rng));
            } else if pet.on_ground {
                pet.state = PetState::Idle;
                pet.state_timer = rng.range_f32(1.2, 2.8);
                pet.vx = 0.0;
            }
        }
        PetState::Idle => {
            pet.vx = 0.0;
            if pet.species.is_flying_only() {
                pet.vy = (pet.anim_time * 3.8).sin() * 14.0;
            }
            pet.idle_elapsed += dt;
            pet.look_cooldown -= dt;
            if pet.look_cooldown <= 0.0 {
                pet.look_cooldown = rng.range_f32(1.8, 3.8);
                if rng.next_f32() < 0.6 {
                    pet.facing = match pet.facing {
                        Facing::Left => Facing::Right,
                        Facing::Right => Facing::Left,
                    };
                }
            }
            if pet.idle_elapsed >= physics.idle_snooze_timer {
                trigger_sleep_with_bounds(pet, bounds, physics.scale, rng, props);
                return;
            }
            if pet.state_timer <= 0.0 {
                choose_next_autonomous_state(pet, bounds, physics, props, rng, out);
            }
        }
        PetState::Walk => {
            if pet.species.is_flying_only() {
                pet.state = PetState::Fly;
                pet.fly_target = Some(pick_fly_target(bounds, size, rng));
                pet.state_timer = rng.range_f32(3.0, 6.0);
                return;
            }
            pet.idle_elapsed = 0.0;
            let dir = match pet.facing {
                Facing::Left => -1.0,
                Facing::Right => 1.0,
            };
            pet.vx = dir * physics.walk_speed;
            if pet.on_ground && pet.particle_cooldown <= 0.0 {
                pet.particle_cooldown = rng.range_f32(0.28, 0.42);
                out.push(Particle {
                    x: pet.x + size * (0.5 - dir * 0.22),
                    y: pet.y + size - 3.0,
                    vx: -dir * rng.range_f32(10.0, 22.0),
                    vy: rng.range_f32(-14.0, -4.0),
                    age: 0.0,
                    lifetime: 0.38,
                    kind: ParticleKind::Dust,
                });
            }
            if pet.state_timer <= 0.0 {
                choose_next_autonomous_state(pet, bounds, physics, props, rng, out);
            }
        }
        PetState::Fly => {
            pet.idle_elapsed = 0.0;
            let (tx, ty) = pet
                .fly_target
                .unwrap_or_else(|| pick_fly_target(bounds, size, rng));
            pet.fly_target = Some((tx, ty));
            let base_speed = if pet.species == SpeciesId::Bee {
                if pet.bee_dash {
                    physics.walk_speed * 2.7
                } else {
                    physics.walk_speed * 1.45
                }
            } else {
                physics.walk_speed * 1.75
            };
            let dist = steer_flying_toward(pet, tx, ty, base_speed, dt);
            // Gentle wing hover bob
            pet.vy += (pet.anim_time
                * (if pet.species == SpeciesId::Bee {
                    9.0
                } else {
                    5.0
                }))
            .sin()
                * 18.0
                * dt;

            if dist < 24.0 || pet.state_timer <= 0.0 {
                pet.bee_dash = false;
                if pet.species == SpeciesId::Parrot && rng.next_f32() < 0.52 {
                    // Land smoothly back on taskbar / floor
                    pet.fly_target = None;
                    pet.state = PetState::Fall;
                    pet.state_timer = 1.5;
                } else if pet.state_timer <= 0.0 {
                    pet.fly_target = None;
                    choose_next_autonomous_state(pet, bounds, physics, props, rng, out);
                } else {
                    pet.fly_target = Some(pick_fly_target(bounds, size, rng));
                    pet.bee_dash = pet.species == SpeciesId::Bee && rng.next_f32() < 0.3;
                }
            }
        }
        PetState::Jump => {
            pet.idle_elapsed = 0.0;
            if (pet.on_ground && pet.state_timer < 1.50) || pet.state_timer <= 0.0 {
                pet.squash = 0.76; // landing squash
                for side in [-1.0_f32, 0.0, 1.0] {
                    out.push(Particle {
                        x: pet.x + size * (0.5 + side * 0.2),
                        y: pet.y + size - 3.0,
                        vx: side * rng.range_f32(16.0, 30.0),
                        vy: rng.range_f32(-22.0, -8.0),
                        age: 0.0,
                        lifetime: 0.45,
                        kind: ParticleKind::Dust,
                    });
                }
                pet.vx = 0.0;
                pet.state = PetState::Idle;
                pet.state_timer = rng.range_f32(1.0, 2.2);
            }
        }
        PetState::Eat => {
            pet.vx = 0.0;
            if pet.species.is_flying_only() {
                pet.vy = (pet.anim_time * 4.2).sin() * 10.0;
            }
            if pet.particle_cooldown <= 0.0 {
                pet.particle_cooldown = 0.35;
                let dir = match pet.facing {
                    Facing::Left => -1.0,
                    Facing::Right => 1.0,
                };
                out.push(Particle {
                    x: pet.x + size * (0.5 + dir * 0.25),
                    y: pet.y + size * 0.65,
                    vx: rng.range_f32(-28.0, 28.0),
                    vy: rng.range_f32(-75.0, -35.0),
                    age: 0.0,
                    lifetime: 0.65,
                    kind: ParticleKind::Crumb(if pet.species == SpeciesId::Bee {
                        [248, 212, 72]
                    } else {
                        [242, 168, 72]
                    }),
                });
            }
            if pet.state_timer <= 0.0 {
                if pet.species.is_flying_only() {
                    pet.state = PetState::Fly;
                    pet.fly_target = Some(pick_fly_target(bounds, size, rng));
                    pet.state_timer = rng.range_f32(3.0, 5.5);
                } else {
                    pet.state = PetState::Idle;
                    pet.state_timer = rng.range_f32(1.5, 3.0);
                }
            }
        }
        PetState::Sleep => {
            let mut has_sleep_prop = false;
            if pet.species.can_fly()
                && let Some(prop) = props
                    .iter_mut()
                    .find(|p| p.pet_id == pet.id && p.is_sleep_prop)
            {
                has_sleep_prop = true;
                if !pet.sleep_at_home {
                    let (tx, ty) = litter_spot_target(&pet.species, prop, size);
                    let dist = steer_flying_toward(pet, tx, ty, physics.walk_speed * 1.9, dt);
                    if dist < 22.0 {
                        pet.sleep_at_home = true;
                        pet.vx = 0.0;
                        pet.vy = 0.0;
                        pet.x = tx;
                        pet.y = ty;
                        // Only Bee hides inside the beehive; Parrot stays visible sleeping on its perch
                        prop.hide_separate_pet = pet.species == SpeciesId::Bee;
                        prop.interacting_scene = true;
                        pet.state_timer = pet.state_timer.max(6.0);
                    }
                } else {
                    let (tx, ty) = litter_spot_target(&pet.species, prop, size);
                    pet.x = tx;
                    pet.y = ty;
                    pet.vx = 0.0;
                    pet.vy = 0.0;
                    if pet.particle_cooldown <= 0.0 {
                        pet.particle_cooldown = 1.25;
                        out.push(Particle {
                            x: prop.x + prop.size * 0.68,
                            y: prop.y + prop.size * 0.22,
                            vx: rng.range_f32(4.0, 12.0),
                            vy: -22.0,
                            age: 0.0,
                            lifetime: 1.8,
                            kind: ParticleKind::Zzz,
                        });
                    }
                }
            }

            if !has_sleep_prop {
                pet.vx = 0.0;
                if pet.species.is_flying_only() {
                    pet.vy = 0.0;
                }
                if !pet.has_baked_fx && pet.particle_cooldown <= 0.0 {
                    pet.particle_cooldown = 1.2;
                    out.push(Particle {
                        x: pet.x + size * 0.72,
                        y: pet.y + size * 0.22,
                        vx: rng.range_f32(4.0, 12.0),
                        vy: -22.0,
                        age: 0.0,
                        lifetime: 1.8,
                        kind: ParticleKind::Zzz,
                    });
                }
            }

            if pet.state_timer <= 0.0 {
                release_pet_prop(pet.id, props);
                pet.sleep_at_home = false;
                pet.idle_elapsed = 0.0;
                if pet.species.can_fly() {
                    pet.state = PetState::Fly;
                    pet.fly_target = Some(pick_fly_target(bounds, size, rng));
                    pet.state_timer = rng.range_f32(3.0, 6.0);
                } else {
                    pet.state = PetState::Idle;
                    pet.state_timer = rng.range_f32(1.8, 3.5);
                }
            }
        }
        PetState::Petting => {
            pet.vx = 0.0;
            if pet.species.is_flying_only() {
                pet.vy = (pet.anim_time * 5.0).sin() * 10.0;
            }
            if !pet.has_baked_fx && pet.particle_cooldown <= 0.0 {
                pet.particle_cooldown = 0.5;
                out.push(Particle {
                    x: pet.x + size * rng.range_f32(0.25, 0.75),
                    y: pet.y + size * 0.12,
                    vx: rng.range_f32(-14.0, 14.0),
                    vy: rng.range_f32(-42.0, -24.0),
                    age: 0.0,
                    lifetime: 1.05,
                    kind: ParticleKind::Heart,
                });
            }
            if pet.state_timer <= 0.0 {
                if pet.species.is_flying_only() {
                    pet.state = PetState::Fly;
                    pet.fly_target = Some(pick_fly_target(bounds, size, rng));
                    pet.state_timer = rng.range_f32(3.0, 5.5);
                } else {
                    pet.state = PetState::Idle;
                    pet.state_timer = rng.range_f32(1.5, 3.0);
                }
            }
        }
        PetState::Play => {
            let target_dir = if let Some((cx, _cy)) = cursor {
                if cx > pet.x + size * 0.6 {
                    1.0
                } else if cx < pet.x + size * 0.4 {
                    -1.0
                } else {
                    0.0
                }
            } else if pet.facing == Facing::Right {
                1.0
            } else {
                -1.0
            };

            if target_dir < 0.0 {
                pet.facing = Facing::Left;
            } else if target_dir > 0.0 {
                pet.facing = Facing::Right;
            }
            pet.vx = target_dir * physics.walk_speed * 1.45;
            if pet.species.is_flying_only() {
                if let Some((_cx, cy)) = cursor {
                    let dy = (cy - size * 0.5) - pet.y;
                    pet.vy = dy.clamp(-140.0, 140.0);
                }
            } else if pet.on_ground && rng.next_f32() < dt * 1.4 {
                pet.vy = -physics.jump_height * 0.72;
                pet.on_ground = false;
                pet.squash = 1.18;
                out.push(Particle {
                    x: pet.x + size * 0.5,
                    y: pet.y + size - 3.0,
                    vx: -target_dir * 18.0,
                    vy: -12.0,
                    age: 0.0,
                    lifetime: 0.38,
                    kind: ParticleKind::Dust,
                });
            }
            if pet.state_timer <= 0.0 {
                if pet.species.is_flying_only() {
                    pet.state = PetState::Fly;
                    pet.fly_target = Some(pick_fly_target(bounds, size, rng));
                    pet.state_timer = rng.range_f32(3.0, 5.5);
                } else {
                    pet.state = PetState::Idle;
                    pet.state_timer = rng.range_f32(1.4, 2.8);
                }
            }
        }
        PetState::ChaseCursor => {
            step_chase_cursor(pet, dt, bounds, physics, cursor, any_pet_grabbing, rng, out);
        }
        PetState::GrabCursor => {
            let _ = cursor_speed;
            pet.idle_elapsed = 0.0;
            let Some((cx, cy)) = cursor else {
                *any_pet_grabbing = false;
                exit_grab_cursor(pet, bounds, size, rng);
                return;
            };
            if !physics.chase_and_grab_cursor || pet.state_timer <= 0.0 || force_release_grab {
                *any_pet_grabbing = false;
                exit_grab_cursor(pet, bounds, size, rng);
                return;
            }
            // Anti-trap: release immediately if the user pulls the mouse away from last warped position
            if let Some((wx, wy)) = pet.last_warped_pos {
                let dist = ((cx - wx).powi(2) + (cy - wy).powi(2)).sqrt();
                if dist > GRAB_RESISTANCE_THRESHOLD_PX {
                    let recoil_dir = if pet.facing == Facing::Right {
                        -1.0
                    } else {
                        1.0
                    };
                    pet.squash = 0.82;
                    pet.vx = recoil_dir * physics.walk_speed * 0.9;
                    if !pet.species.can_fly() && pet.on_ground {
                        pet.vy = -physics.jump_height * 0.35;
                        pet.on_ground = false;
                    }
                    out.push(Particle {
                        x: pet.x + size * 0.5,
                        y: pet.y - 4.0,
                        vx: recoil_dir * 16.0,
                        vy: -28.0,
                        age: 0.0,
                        lifetime: 0.95,
                        kind: ParticleKind::Text("Hey!".to_string()),
                    });
                    out.push(Particle {
                        x: pet.x + size * 0.5,
                        y: pet.y + size * 0.8,
                        vx: -recoil_dir * 20.0,
                        vy: -12.0,
                        age: 0.0,
                        lifetime: 0.45,
                        kind: ParticleKind::Dust,
                    });
                    *any_pet_grabbing = false;
                    exit_grab_cursor(pet, bounds, size, rng);
                    pet.cursor_chase_cooldown = 12.0;
                    return;
                }
            }

            // Drag the real OS cursor away toward a target corner / opposite side of the floor
            let (mut tx, mut ty) = pet
                .fly_target
                .unwrap_or_else(|| pick_grab_runaway_target(pet, bounds, size, rng));
            if pet.species.can_fly() {
                let dist = steer_flying_toward(pet, tx, ty, physics.walk_speed * 2.0, dt);
                if dist < 28.0 {
                    let next = pick_grab_runaway_target(pet, bounds, size, rng);
                    tx = next.0;
                    ty = next.1;
                }
                pet.fly_target = Some((tx, ty));
            } else {
                let dx = tx - pet.x;
                if dx.abs() < 24.0 {
                    let next = pick_grab_runaway_target(pet, bounds, size, rng);
                    tx = next.0;
                    ty = next.1;
                }
                pet.fly_target = Some((tx, ty));
                let dir = if tx < pet.x { -1.0 } else { 1.0 };
                pet.facing = if dir < 0.0 {
                    Facing::Left
                } else {
                    Facing::Right
                };
                pet.vx = dir * physics.walk_speed * 1.55;
                if pet.on_ground
                    && matches!(pet.species, SpeciesId::Bunny | SpeciesId::Frog)
                    && rng.next_f32() < dt * 1.8
                {
                    pet.vy = -physics.jump_height * 0.55;
                    pet.on_ground = false;
                }
                if pet.on_ground && pet.particle_cooldown <= 0.0 {
                    pet.particle_cooldown = rng.range_f32(0.18, 0.30);
                    out.push(Particle {
                        x: pet.x + size * (0.5 - dir * 0.28),
                        y: pet.y + size - 3.0,
                        vx: -dir * rng.range_f32(16.0, 32.0),
                        vy: rng.range_f32(-18.0, -6.0),
                        age: 0.0,
                        lifetime: 0.4,
                        kind: ParticleKind::Dust,
                    });
                }
            }
        }
        PetState::UseLitter => {
            step_use_litter(pet, dt, bounds, physics, floor_pet_y, props, rng, out);
        }
    }
}

fn exit_grab_cursor(pet: &mut Pet, bounds: &VirtualBounds, size: f32, rng: &mut Rng) {
    clear_special_flags(pet);
    pet.cursor_chase_cooldown = 9.0;
    if pet.species.can_fly() {
        pet.state = PetState::Fly;
        pet.fly_target = Some(pick_fly_target(bounds, size, rng));
        pet.state_timer = rng.range_f32(2.5, 4.5);
    } else if pet.on_ground {
        pet.state = PetState::Idle;
        pet.state_timer = rng.range_f32(1.4, 2.6);
    } else {
        pet.state = PetState::Fall;
        pet.state_timer = 1.5;
    }
}

#[allow(clippy::too_many_arguments)]
fn step_chase_cursor(
    pet: &mut Pet,
    dt: f32,
    bounds: &VirtualBounds,
    physics: &PhysicsConfig,
    cursor: Option<(f32, f32)>,
    any_pet_grabbing: &mut bool,
    rng: &mut Rng,
    out: &mut Vec<Particle>,
) {
    pet.idle_elapsed = 0.0;
    let Some((cx, cy)) = cursor else {
        exit_grab_cursor(pet, bounds, pet.pixel_size(physics.scale), rng);
        return;
    };
    if pet.state_timer <= 0.0 || !physics.chase_and_grab_cursor {
        exit_grab_cursor(pet, bounds, pet.pixel_size(physics.scale), rng);
        return;
    }

    let size = pet.pixel_size(physics.scale);
    let pet_cx = pet.x + size * 0.5;
    let pet_cy = pet.y + size * 0.5;
    let dx = cx - pet_cx;
    let dy = cy - pet_cy;
    let dist = (dx * dx + dy * dy).sqrt();
    let max_x = (bounds.right() - size).max(bounds.x);
    let high_cursor = cy < bounds.floor_y - size * 1.45;

    // Catch cursor check (Frog gets extended tongue reach!); only one pet holds the OS cursor at a time.
    let catch_radius = if pet.species == SpeciesId::Frog {
        size * 0.90
    } else {
        size * 0.62
    };
    if !*any_pet_grabbing && dist <= catch_radius {
        clear_special_flags(pet);
        pet.state = PetState::GrabCursor;
        pet.state_timer = rng.range_f32(2.5, 3.5);
        pet.vx = 0.0;
        pet.vy = 0.0;
        let target = pick_grab_runaway_target(pet, bounds, size, rng);
        pet.fly_target = Some(target);
        pet.facing = if target.0 < pet.x {
            Facing::Left
        } else {
            Facing::Right
        };
        let (ax, ay) = cursor_grab_anchor(&pet.species, pet.facing);
        pet.x = (cx - size * ax).clamp(bounds.x, max_x);
        if pet.species.can_fly() || !pet.on_ground {
            let max_y = (bounds.bottom() - size).max(bounds.y);
            pet.y = (cy - size * ay).clamp(bounds.y, max_y);
        }
        *any_pet_grabbing = true;
        out.push(Particle {
            x: cx,
            y: cy - 16.0,
            vx: 0.0,
            vy: -24.0,
            age: 0.0,
            lifetime: 1.1,
            kind: ParticleKind::Text("Gotcha!".to_string()),
        });
        return;
    }

    if dx < -6.0 {
        pet.facing = Facing::Left;
    } else if dx > 6.0 {
        pet.facing = Facing::Right;
    }

    match pet.species {
        SpeciesId::Bunny => {
            // NEVER climbs walls: runs underneath cursor and leaps high
            pet.wall_climb_side = None;
            let speed = physics.walk_speed * 1.85;
            pet.vx = dx.signum() * speed.min(dx.abs() * 4.0);
            if pet.on_ground && dx.abs() < size * 1.45 && dy < -size * 0.35 {
                pet.vy = -physics.jump_height * 1.38;
                pet.on_ground = false;
                pet.chase_reach_active = true;
                pet.squash = 1.24;
            } else {
                pet.chase_reach_active = !pet.on_ground;
            }
        }
        SpeciesId::Dog => {
            // NEVER climbs walls: runs under cursor, rears up on hind legs and hops
            pet.wall_climb_side = None;
            let speed = physics.walk_speed * 1.75;
            if dx.abs() > size * 0.35 {
                pet.vx = dx.signum() * speed;
            } else {
                pet.vx *= 0.6;
            }
            if dx.abs() < size * 1.25 && dy < -size * 0.2 {
                pet.chase_reach_active = true;
                if pet.on_ground && rng.next_f32() < dt * 2.2 {
                    pet.vy = -physics.jump_height * 1.08;
                    pet.on_ground = false;
                }
            } else {
                pet.chase_reach_active = false;
            }
        }
        SpeciesId::RedFox => {
            // NEVER climbs walls: fast hunting dash and pouncing leap
            pet.wall_climb_side = None;
            let speed = physics.walk_speed * 2.15;
            pet.vx = dx.signum() * speed;
            if pet.on_ground && dx.abs() < size * 2.1 {
                pet.vy = -physics.jump_height * 1.22;
                pet.on_ground = false;
                pet.chase_reach_active = true;
                pet.squash = 1.20;
            } else {
                pet.chase_reach_active = !pet.on_ground || dx.abs() < size * 1.1;
            }
        }
        SpeciesId::Cat => {
            // Runs, jumps, and CAN climb left/right walls to reach a high cursor
            let near_left = pet.x <= bounds.x + 14.0;
            let near_right = pet.x >= max_x - 14.0;
            let cursor_near_wall =
                cx < bounds.x + bounds.width * 0.28 || cx > bounds.right() - bounds.width * 0.28;
            if high_cursor
                && ((near_left && cx < pet_cx)
                    || (near_right && cx > pet_cx)
                    || (cursor_near_wall && (near_left || near_right)))
            {
                let side = if near_left {
                    Facing::Left
                } else {
                    Facing::Right
                };
                pet.wall_climb_side = Some(side);
                pet.chase_reach_active = true;
                pet.vx = 0.0;
                let climb_speed = physics.walk_speed * 1.6;
                pet.vy = dy.signum() * climb_speed.min(dy.abs() * 4.0);
                // Leap off the wall toward the cursor when roughly level
                if dy.abs() < size * 0.45 && dx.abs() > size * 0.9 {
                    pet.wall_climb_side = None;
                    pet.vx = dx.signum() * physics.walk_speed * 2.2;
                    pet.vy = -physics.jump_height * 0.55;
                    pet.on_ground = false;
                }
            } else {
                pet.wall_climb_side = None;
                pet.vx = dx.signum() * physics.walk_speed * 1.9;
                if pet.on_ground && dx.abs() < size * 1.6 && dy < -size * 0.4 {
                    pet.vy = -physics.jump_height * 1.18;
                    pet.on_ground = false;
                    pet.chase_reach_active = true;
                } else {
                    pet.chase_reach_active = !pet.on_ground;
                }
            }
        }
        SpeciesId::Frog => {
            // Hops and CAN cling/climb left/right walls to reach cursor with tongue
            let near_left = pet.x <= bounds.x + 14.0;
            let near_right = pet.x >= max_x - 14.0;
            if high_cursor && (near_left || near_right) {
                let side = if near_left {
                    Facing::Left
                } else {
                    Facing::Right
                };
                pet.wall_climb_side = Some(side);
                pet.chase_reach_active = true;
                pet.vx = 0.0;
                let climb_speed = physics.walk_speed * 1.4;
                pet.vy = dy.signum() * climb_speed.min(dy.abs() * 4.0);
            } else {
                pet.wall_climb_side = None;
                pet.chase_reach_active = !pet.on_ground;
                if pet.on_ground {
                    pet.vx = dx.signum() * physics.walk_speed * 1.5;
                    pet.vy = -physics.jump_height * 1.05;
                    pet.on_ground = false;
                }
            }
        }
        SpeciesId::Duck => {
            // NEVER climbs walls: flaps wings and flies up directly when cursor is high
            pet.wall_climb_side = None;
            if cy < bounds.floor_y - size * 1.15 {
                pet.chase_reach_active = true;
                steer_flying_toward(
                    pet,
                    cx - size * 0.5,
                    cy - size * 0.5,
                    physics.walk_speed * 2.0,
                    dt,
                );
            } else {
                pet.chase_reach_active = false;
                pet.vx = dx.signum() * physics.walk_speed * 1.5;
            }
        }
        SpeciesId::Parrot | SpeciesId::Bee | SpeciesId::Custom(_) => {
            // Freely fly directly toward cursor anywhere on screen
            pet.wall_climb_side = None;
            pet.chase_reach_active = dist < size * 4.0 || pet.species.can_fly();
            pet.bee_dash = pet.species == SpeciesId::Bee;
            let speed = if pet.species == SpeciesId::Bee {
                physics.walk_speed * 2.5
            } else {
                physics.walk_speed * 2.2
            };
            steer_flying_toward(pet, cx - size * 0.5, cy - size * 0.5, speed, dt);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step_use_litter(
    pet: &mut Pet,
    dt: f32,
    bounds: &VirtualBounds,
    physics: &PhysicsConfig,
    floor_pet_y: f32,
    props: &mut [ActiveProp],
    rng: &mut Rng,
    out: &mut Vec<Particle>,
) {
    let size = pet.pixel_size(physics.scale);
    let Some(prop) = props
        .iter_mut()
        .find(|p| p.pet_id == pet.id && !p.is_sleep_prop)
    else {
        clear_special_flags(pet);
        pet.state = if pet.species.is_flying_only() {
            PetState::Fly
        } else {
            PetState::Idle
        };
        pet.state_timer = rng.range_f32(1.5, 2.8);
        return;
    };

    let spot = litter_spot_target(&pet.species, prop, size);
    match pet.litter_phase {
        LitterPhase::Approaching => {
            let (tx, ty) = if pet.species.can_fly() {
                spot
            } else {
                (spot.0, floor_pet_y)
            };
            let arrived = if pet.species.can_fly() {
                steer_flying_toward(pet, tx, ty, physics.walk_speed * 1.9, dt) < 22.0
            } else {
                let dx = tx - pet.x;
                if dx.abs() <= 18.0 {
                    pet.vx = 0.0;
                    true
                } else {
                    pet.facing = if dx < 0.0 {
                        Facing::Left
                    } else {
                        Facing::Right
                    };
                    pet.vx = dx.signum() * physics.walk_speed * 1.3;
                    false
                }
            };
            if arrived || pet.state_timer <= 0.0 {
                pet.vx = 0.0;
                pet.vy = 0.0;
                pet.x = spot.0;
                pet.y = spot.1;
                if pet.species == SpeciesId::Dog {
                    pet.facing = Facing::Right;
                }
                prop.interacting_scene = true;
                // Only Bee hides inside the beehive; all other species render in their active skin layered with the empty prop
                prop.hide_separate_pet = pet.species == SpeciesId::Bee;
                pet.litter_phase = LitterPhase::Interacting;
                pet.state_timer = 3.6;
                pet.particle_cooldown = 0.2;
            }
        }
        LitterPhase::Interacting => {
            pet.x = spot.0;
            pet.y = spot.1;
            pet.vx = 0.0;
            pet.vy = 0.0;
            if pet.particle_cooldown <= 0.0 {
                pet.particle_cooldown = 0.45;
                let color = match pet.species {
                    SpeciesId::Bunny => [238, 202, 108],  // hay flecks
                    SpeciesId::Cat => [222, 202, 162],    // sand flecks
                    SpeciesId::Dog => [132, 204, 108],    // grass sparkles
                    SpeciesId::RedFox => [124, 192, 98],  // leaf flecks
                    SpeciesId::Frog => [126, 206, 242],   // water droplets
                    SpeciesId::Duck => [146, 214, 248],   // pond splashes
                    SpeciesId::Parrot => [162, 224, 118], // feather/leaf
                    SpeciesId::Bee => [252, 214, 72],     // honey sparkles
                    SpeciesId::Custom(_) => [210, 214, 224],
                };
                out.push(Particle {
                    x: prop.x + prop.size * rng.range_f32(0.28, 0.72),
                    y: prop.y + prop.size * rng.range_f32(0.28, 0.62),
                    vx: rng.range_f32(-22.0, 22.0),
                    vy: rng.range_f32(-48.0, -18.0),
                    age: 0.0,
                    lifetime: 0.65,
                    kind: ParticleKind::Crumb(color),
                });
            }
            if pet.state_timer <= 0.0 {
                prop.interacting_scene = false;
                prop.hide_separate_pet = false;
                prop.fading_out = true;
                if !pet.species.can_fly() && pet.y < floor_pet_y {
                    pet.on_ground = false;
                }
                pet.litter_phase = LitterPhase::Leaving;
                pet.state_timer = 1.6;
                pet.facing = if pet.x < bounds.x + bounds.width * 0.5 {
                    Facing::Right
                } else {
                    Facing::Left
                };
            }
        }
        LitterPhase::Leaving => {
            if pet.species.can_fly() {
                pet.state = PetState::Fly;
                pet.fly_target = Some(pick_fly_target(bounds, size, rng));
                pet.state_timer = rng.range_f32(2.8, 5.2);
            } else {
                let dir = if pet.facing == Facing::Right {
                    1.0
                } else {
                    -1.0
                };
                pet.vx = dir * physics.walk_speed;
                if pet.state_timer <= 0.0 {
                    pet.state = PetState::Walk;
                    pet.state_timer = rng.range_f32(2.4, 5.0);
                }
            }
        }
    }
}

fn choose_next_autonomous_state(
    pet: &mut Pet,
    bounds: &VirtualBounds,
    physics: &PhysicsConfig,
    props: &mut Vec<ActiveProp>,
    rng: &mut Rng,
    out: &mut Vec<Particle>,
) {
    let roll = rng.next_f32();
    let size = pet.pixel_size(physics.scale);
    let hunger_threshold = 0.16 * physics.hunger_frequency;
    let play_threshold = hunger_threshold + 0.12 * physics.playfulness;
    let jump_threshold = play_threshold + 0.08 * physics.playfulness;

    // Periodic litter / perch / hive visit
    if pet.litter_cooldown <= 0.0 && roll < 0.25 {
        trigger_use_litter(pet, bounds, physics.scale, rng, props);
        return;
    }

    if pet.species.is_flying_only() {
        if roll < hunger_threshold && pet.hunger > 0.15 {
            trigger_feed(pet, physics.scale, out);
        } else if roll < play_threshold
            && physics.chase_and_grab_cursor
            && pet.cursor_chase_cooldown <= 0.0
        {
            trigger_chase_cursor(pet, rng);
        } else if roll < 0.85 {
            pet.state = PetState::Fly;
            pet.bee_dash = rng.next_f32() < 0.30;
            pet.fly_target = Some(pick_fly_target(bounds, size, rng));
            pet.state_timer = rng.range_f32(2.6, 5.5);
        } else {
            pet.state = PetState::Idle;
            pet.state_timer = rng.range_f32(1.4, 2.8);
            pet.look_cooldown = rng.range_f32(1.0, 2.2);
        }
        return;
    }

    if pet.species == SpeciesId::Parrot && roll > 0.72 {
        pet.state = PetState::Fly;
        pet.fly_target = Some(pick_fly_target(bounds, size, rng));
        pet.state_timer = rng.range_f32(2.8, 5.4);
        return;
    }

    if roll < hunger_threshold && pet.hunger > 0.15 {
        trigger_feed(pet, physics.scale, out);
    } else if roll < play_threshold {
        if physics.chase_and_grab_cursor
            && pet.cursor_chase_cooldown <= 0.0
            && rng.next_f32() < 0.45
        {
            trigger_chase_cursor(pet, rng);
        } else {
            trigger_play(pet, physics, out);
        }
    } else if roll < jump_threshold && pet.on_ground {
        trigger_jump(pet, physics, rng, out);
    } else if roll < jump_threshold + 0.54 {
        pet.state = PetState::Walk;
        pet.facing = if rng.next_f32() < 0.5 {
            Facing::Left
        } else {
            Facing::Right
        };
        pet.state_timer = rng.range_f32(2.6, 6.5);
    } else {
        pet.state = PetState::Idle;
        pet.state_timer = rng.range_f32(1.6, 3.8);
        pet.look_cooldown = rng.range_f32(1.2, 2.5);
    }
}

pub fn check_multi_pet_greetings(
    pets: &mut [Pet],
    physics: &PhysicsConfig,
    out: &mut Vec<Particle>,
) {
    let size = 32.0 * physics.scale.clamp(1.0, 4.0);
    let greet_dist = size * 0.9;
    let len = pets.len();
    for i in 0..len {
        for j in (i + 1)..len {
            let dx = pets[i].x - pets[j].x;
            let dy = pets[i].y - pets[j].y;
            if dx * dx + dy * dy <= greet_dist * greet_dist
                && pets[i].greeting_cooldown <= 0.0
                && pets[j].greeting_cooldown <= 0.0
                && matches!(pets[i].state, PetState::Walk | PetState::Idle)
                && matches!(pets[j].state, PetState::Walk | PetState::Idle)
            {
                pets[i].greeting_cooldown = 10.0;
                pets[j].greeting_cooldown = 10.0;
                out.push(Particle {
                    x: (pets[i].x + pets[j].x) * 0.5 + size * 0.5,
                    y: pets[i].y.min(pets[j].y) - 2.0,
                    vx: 0.0,
                    vy: -26.0,
                    age: 0.0,
                    lifetime: 1.0,
                    kind: ParticleKind::Heart,
                });
            }
        }
    }
}
