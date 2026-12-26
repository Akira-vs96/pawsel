use crate::config::PhysicsConfig;

use super::{Facing, Particle, ParticleKind, Pet, PetState, Rng};

pub fn trigger_pet(pet: &mut Pet, scale: f32, out: &mut Vec<Particle>) {
    pet.state = PetState::Petting;
    pet.state_timer = 2.6;
    pet.vx = 0.0;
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
    pet.state = PetState::Eat;
    pet.state_timer = 3.2;
    pet.vx = 0.0;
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
    pet.state = PetState::Sleep;
    pet.state_timer = 10.0;
    pet.vx = 0.0;
    pet.idle_elapsed = 0.0;
    pet.particle_cooldown = 0.2;
}

pub fn trigger_jump(
    pet: &mut Pet,
    physics: &PhysicsConfig,
    rng: &mut Rng,
    out: &mut Vec<Particle>,
) {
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
    pet.state = PetState::Play;
    pet.state_timer = 4.2;
    pet.idle_elapsed = 0.0;
    let size = pet.pixel_size(physics.scale);
    if pet.on_ground {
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

pub fn begin_drag(pet: &mut Pet, cursor_x: f32, cursor_y: f32) {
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
    pet.state = PetState::Fall;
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

pub fn step_pet_fsm(
    pet: &mut Pet,
    dt: f32,
    physics: &PhysicsConfig,
    cursor: Option<(f32, f32)>,
    rng: &mut Rng,
    out: &mut Vec<Particle>,
) {
    pet.anim_time += dt;
    pet.state_timer -= dt;
    pet.particle_cooldown = (pet.particle_cooldown - dt).max(0.0);
    pet.greeting_cooldown = (pet.greeting_cooldown - dt).max(0.0);
    pet.hunger = (pet.hunger + dt * 0.015 * physics.hunger_frequency).min(1.0);
    pet.squash += (1.0 - pet.squash) * (dt * 12.0).min(1.0);

    let size = pet.pixel_size(physics.scale);

    match pet.state {
        PetState::Dragged => {
            pet.vx = 0.0;
            pet.vy = 0.0;
        }
        PetState::Fall => {
            if pet.on_ground {
                pet.state = PetState::Idle;
                pet.state_timer = rng.range_f32(1.2, 2.8);
                pet.vx = 0.0;
            }
        }
        PetState::Idle => {
            pet.vx = 0.0;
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
                trigger_sleep(pet);
                return;
            }
            if pet.state_timer <= 0.0 {
                choose_next_autonomous_state(pet, physics, rng, out);
            }
        }
        PetState::Walk => {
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
                choose_next_autonomous_state(pet, physics, rng, out);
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
                    kind: ParticleKind::Crumb([242, 168, 72]),
                });
            }
            if pet.state_timer <= 0.0 {
                pet.state = PetState::Idle;
                pet.state_timer = rng.range_f32(1.5, 3.0);
            }
        }
        PetState::Sleep => {
            pet.vx = 0.0;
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
            if pet.state_timer <= 0.0 {
                pet.state = PetState::Idle;
                pet.state_timer = rng.range_f32(1.8, 3.5);
                pet.idle_elapsed = 0.0;
            }
        }
        PetState::Petting => {
            pet.vx = 0.0;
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
                pet.state = PetState::Idle;
                pet.state_timer = rng.range_f32(1.5, 3.0);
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
            if pet.on_ground && rng.next_f32() < dt * 1.4 {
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
                pet.state = PetState::Idle;
                pet.state_timer = rng.range_f32(1.4, 2.8);
            }
        }
    }
}

fn choose_next_autonomous_state(
    pet: &mut Pet,
    physics: &PhysicsConfig,
    rng: &mut Rng,
    out: &mut Vec<Particle>,
) {
    let roll = rng.next_f32();
    let hunger_threshold = 0.16 * physics.hunger_frequency;
    let play_threshold = hunger_threshold + 0.12 * physics.playfulness;
    let jump_threshold = play_threshold + 0.08 * physics.playfulness;

    if roll < hunger_threshold && pet.hunger > 0.15 {
        trigger_feed(pet, physics.scale, out);
    } else if roll < play_threshold {
        trigger_play(pet, physics, out);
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
