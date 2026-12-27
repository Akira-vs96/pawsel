use crate::assets::{AccessoryId, AnimationKind, FRAME_SIZE, SpeciesId};
use crate::config::PhysicsConfig;

pub mod fsm;
pub mod physics;

pub const MAX_PARTICLES: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facing {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn expand(&self, pad: f32) -> Self {
        Self {
            x: self.x - pad,
            y: self.y - pad,
            w: (self.w + pad * 2.0).max(0.0),
            h: (self.h + pad * 2.0).max(0.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorRect {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub work_x: f32,
    pub work_y: f32,
    pub work_width: f32,
    pub work_height: f32,
    pub scale_factor: f32,
    pub is_primary: bool,
}

impl MonitorRect {
    pub fn full_rect(&self) -> RectF {
        RectF {
            x: self.x,
            y: self.y,
            w: self.width.max(1.0),
            h: self.height.max(1.0),
        }
    }

    pub fn work_rect(&self) -> RectF {
        RectF {
            x: self.work_x,
            y: self.work_y,
            w: self.work_width.max(1.0),
            h: self.work_height.max(1.0),
        }
    }

    pub fn floor_y(&self, snap_to_taskbar: bool) -> f32 {
        if snap_to_taskbar {
            self.work_y + self.work_height
        } else {
            self.y + self.height
        }
    }
}

#[derive(Debug, Clone)]
pub struct VirtualBounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub floor_y: f32,
}

impl VirtualBounds {
    pub fn from_monitors(monitors: &[MonitorRect], snap_to_taskbar: bool) -> Self {
        if monitors.is_empty() {
            return Self {
                x: 0.0,
                y: 0.0,
                width: 1280.0,
                height: 720.0,
                floor_y: 680.0,
            };
        }
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut floor_y = f32::NEG_INFINITY;
        for m in monitors {
            let r = if snap_to_taskbar {
                m.work_rect()
            } else {
                m.full_rect()
            };
            min_x = min_x.min(r.x);
            min_y = min_y.min(r.y);
            max_x = max_x.max(r.right());
            max_y = max_y.max(r.bottom());
            floor_y = floor_y.max(m.floor_y(snap_to_taskbar));
        }
        Self {
            x: min_x,
            y: min_y,
            width: (max_x - min_x).max(1.0),
            height: (max_y - min_y).max(1.0),
            floor_y: floor_y.min(max_y),
        }
    }

    pub fn from_local_size(width: f32, height: f32, taskbar_inset: f32) -> Self {
        let w = width.max(1.0);
        let h = height.max(1.0);
        let inset = taskbar_inset.clamp(0.0, h * 0.5);
        Self {
            x: 0.0,
            y: 0.0,
            width: w,
            height: h,
            floor_y: (h - inset).max(1.0),
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetState {
    Idle,
    Walk,
    Jump,
    Fly,
    Eat,
    Sleep,
    Petting,
    Play,
    ChaseCursor,
    GrabCursor,
    UseLitter,
    Dragged,
    Fall,
}

impl PetState {
    pub fn animation(self) -> AnimationKind {
        match self {
            PetState::Idle => AnimationKind::Idle,
            PetState::Walk | PetState::UseLitter => AnimationKind::Walk,
            PetState::Jump | PetState::Fly => AnimationKind::Jump,
            PetState::Eat => AnimationKind::Eat,
            PetState::Sleep => AnimationKind::Sleep,
            PetState::Petting => AnimationKind::Pet,
            PetState::Play | PetState::ChaseCursor | PetState::GrabCursor => AnimationKind::Play,
            PetState::Dragged | PetState::Fall => AnimationKind::Drag,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            PetState::Idle => "Idle",
            PetState::Walk => "Walking",
            PetState::Jump => "Jumping",
            PetState::Fly => "Flying",
            PetState::Eat => "Eating",
            PetState::Sleep => "Sleeping",
            PetState::Petting => "Happy!",
            PetState::Play => "Playing",
            PetState::ChaseCursor => "Chasing Cursor",
            PetState::GrabCursor => "Caught Cursor!",
            PetState::UseLitter => "Visiting Spot",
            PetState::Dragged => "Picked Up",
            PetState::Fall => "Falling",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LitterPhase {
    Approaching,
    Interacting,
    Leaving,
}

#[derive(Debug, Clone)]
pub struct ActiveProp {
    pub pet_id: PetId,
    pub species: SpeciesId,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub alpha: f32,
    pub fading_out: bool,
    pub is_sleep_prop: bool,
    pub hide_separate_pet: bool,
    pub interacting_scene: bool,
}

impl ActiveProp {
    pub fn rect(&self) -> RectF {
        RectF {
            x: self.x,
            y: self.y,
            w: self.size,
            h: self.size,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParticleKind {
    Heart,
    Zzz,
    Dust,
    Crumb([u8; 3]),
    Text(String),
    Ball,
}

#[derive(Debug, Clone)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age: f32,
    pub lifetime: f32,
    pub kind: ParticleKind,
}

#[derive(Debug, Clone)]
pub struct Pet {
    pub id: PetId,
    pub name: String,
    pub species: SpeciesId,
    pub skin_id: String,
    pub accessory: AccessoryId,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing: Facing,
    pub state: PetState,
    pub state_timer: f32,
    pub anim_time: f32,
    pub on_ground: bool,
    pub squash: f32,
    pub joy: f32,
    pub hunger: f32,
    pub idle_elapsed: f32,
    pub scale_override: Option<f32>,
    pub drag_offset_x: f32,
    pub drag_offset_y: f32,
    pub particle_cooldown: f32,
    pub greeting_cooldown: f32,
    pub look_cooldown: f32,
    pub has_baked_fx: bool,
    pub fly_target: Option<(f32, f32)>,
    pub bee_dash: bool,
    pub wall_climb_side: Option<Facing>,
    pub chase_reach_active: bool,
    pub grab_offset: (f32, f32),
    pub last_warped_pos: Option<(f32, f32)>,
    pub cursor_chase_cooldown: f32,
    pub litter_phase: LitterPhase,
    pub litter_cooldown: f32,
    pub sleep_at_home: bool,
}

impl Pet {
    pub fn new(
        id: PetId,
        name: String,
        species: SpeciesId,
        skin_id: String,
        accessory: AccessoryId,
        x: f32,
        y: f32,
    ) -> Self {
        Self {
            id,
            name,
            species,
            skin_id,
            accessory,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            facing: Facing::Right,
            state: PetState::Idle,
            state_timer: 2.0,
            anim_time: 0.0,
            on_ground: false,
            squash: 1.0,
            joy: 0.8,
            hunger: 0.2,
            idle_elapsed: 0.0,
            scale_override: None,
            drag_offset_x: 0.0,
            drag_offset_y: 0.0,
            particle_cooldown: 0.0,
            greeting_cooldown: 0.0,
            look_cooldown: 2.5,
            has_baked_fx: false,
            fly_target: None,
            bee_dash: false,
            wall_climb_side: None,
            chase_reach_active: false,
            grab_offset: (0.0, 0.0),
            last_warped_pos: None,
            cursor_chase_cooldown: 2.5,
            litter_phase: LitterPhase::Approaching,
            litter_cooldown: 32.0,
            sleep_at_home: false,
        }
    }

    pub fn pixel_size(&self, global_scale: f32) -> f32 {
        let s = self.scale_override.unwrap_or(global_scale).clamp(1.0, 4.0);
        FRAME_SIZE as f32 * s
    }

    pub fn sprite_rect(&self, global_scale: f32) -> RectF {
        let size = self.pixel_size(global_scale);
        RectF {
            x: self.x,
            y: self.y,
            w: size,
            h: size,
        }
    }

    pub fn hitbox(&self, global_scale: f32) -> RectF {
        let size = self.pixel_size(global_scale);
        let pad_x = size * 0.1;
        let pad_y = size * 0.08;
        RectF {
            x: self.x + pad_x,
            y: self.y + pad_y,
            w: (size - pad_x * 2.0).max(8.0),
            h: (size - pad_y).max(8.0),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }

    pub fn range_f32(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
    }
}

#[derive(Debug)]
pub struct PetWorld {
    pub pets: Vec<Pet>,
    pub particles: Vec<Particle>,
    pub props: Vec<ActiveProp>,
    pub physics: PhysicsConfig,
    pub paused: bool,
    pub next_id: u64,
    pub rng: Rng,
    last_cursor: Option<(f32, f32)>,
    pub cursor_speed: f32,
    pub desired_cursor_warp: Option<(f32, f32)>,
    emit_scratch: Vec<Particle>,
}

impl PetWorld {
    pub fn new(physics: PhysicsConfig, seed: u64) -> Self {
        Self {
            pets: Vec::new(),
            particles: Vec::with_capacity(MAX_PARTICLES),
            props: Vec::new(),
            physics,
            paused: false,
            next_id: 1,
            rng: Rng::new(seed),
            last_cursor: None,
            cursor_speed: 0.0,
            desired_cursor_warp: None,
            emit_scratch: Vec::with_capacity(16),
        }
    }

    pub fn spawn_pet(
        &mut self,
        name: String,
        species: SpeciesId,
        skin_id: String,
        accessory: AccessoryId,
        bounds: &VirtualBounds,
    ) -> PetId {
        let id = PetId(self.next_id);
        self.next_id += 1;
        let size = FRAME_SIZE as f32 * self.physics.scale.clamp(1.0, 4.0);
        let max_x = (bounds.right() - size).max(bounds.x);
        let x = if self.pets.is_empty() {
            (bounds.x + bounds.width * 0.5 - size * 0.5).clamp(bounds.x, max_x)
        } else {
            self.rng
                .range_f32(bounds.x + size * 0.25, max_x.max(bounds.x + size * 0.25))
                .clamp(bounds.x, max_x)
        };
        let is_bee = species.is_flying_only();
        let y = if is_bee {
            (bounds.y + bounds.height * 0.35).clamp(bounds.y, (bounds.floor_y - size).max(bounds.y))
        } else {
            (bounds.floor_y - size).max(bounds.y)
        };
        let mut pet = Pet::new(id, name, species, skin_id, accessory, x, y);
        pet.facing = if self.rng.next_f32() < 0.5 {
            Facing::Left
        } else {
            Facing::Right
        };
        if is_bee {
            pet.on_ground = false;
            pet.state = PetState::Fly;
            pet.fly_target = Some((
                self.rng.range_f32(bounds.x + size * 0.5, max_x),
                self.rng.range_f32(
                    bounds.y + size * 0.5,
                    (bounds.floor_y - size * 1.4).max(bounds.y + size * 0.5),
                ),
            ));
            pet.state_timer = self.rng.range_f32(3.5, 6.5);
        } else {
            pet.on_ground = true;
            pet.state = PetState::Walk;
            pet.vx = match pet.facing {
                Facing::Left => -self.physics.walk_speed * 0.85,
                Facing::Right => self.physics.walk_speed * 0.85,
            };
            pet.state_timer = self.rng.range_f32(3.0, 6.5);
        }
        pet.litter_cooldown = self.rng.range_f32(28.0, 52.0);
        self.pets.push(pet);
        id
    }

    pub fn remove_pet(&mut self, id: PetId) -> bool {
        let before = self.pets.len();
        self.pets.retain(|p| p.id != id);
        self.props.retain(|pr| pr.pet_id != id);
        self.pets.len() != before
    }

    pub fn get_pet(&self, id: PetId) -> Option<&Pet> {
        self.pets.iter().find(|p| p.id == id)
    }

    pub fn get_pet_mut(&mut self, id: PetId) -> Option<&mut Pet> {
        self.pets.iter_mut().find(|p| p.id == id)
    }

    pub fn pick_pet_at(&self, px: f32, py: f32) -> Option<PetId> {
        if let Some(pid) = self
            .pets
            .iter()
            .rev()
            .find(|p| {
                let hidden = self
                    .props
                    .iter()
                    .any(|pr| pr.pet_id == p.id && pr.hide_separate_pet);
                !hidden && p.hitbox(self.physics.scale).contains(px, py)
            })
            .map(|p| p.id)
        {
            return Some(pid);
        }
        self.props
            .iter()
            .rev()
            .find(|pr| pr.hide_separate_pet && pr.rect().contains(px, py))
            .map(|pr| pr.pet_id)
    }

    pub fn push_particle(&mut self, particle: Particle) {
        if self.particles.len() >= MAX_PARTICLES {
            self.particles.remove(0);
        }
        self.particles.push(particle);
    }

    pub fn force_release_all_grabs(&mut self) {
        self.desired_cursor_warp = None;
        for pet in &mut self.pets {
            if pet.state == PetState::GrabCursor {
                pet.last_warped_pos = None;
                pet.cursor_chase_cooldown = 10.0;
                pet.state = if pet.species.can_fly() {
                    PetState::Fly
                } else if pet.on_ground {
                    PetState::Idle
                } else {
                    PetState::Fall
                };
                pet.state_timer = 1.8;
            }
        }
    }

    pub fn step(&mut self, dt: f32, bounds: &VirtualBounds, cursor: Option<(f32, f32)>) {
        self.step_with_input(dt, bounds, cursor, false);
    }

    pub fn step_with_input(
        &mut self,
        dt: f32,
        bounds: &VirtualBounds,
        cursor: Option<(f32, f32)>,
        force_release_grab: bool,
    ) {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 0.05)
        } else {
            0.0
        };
        self.desired_cursor_warp = None;
        if dt <= 0.0 {
            return;
        }

        self.update_particles(dt, bounds);

        // Compute smoothed OS cursor speed
        let instant_speed = match (self.last_cursor, cursor) {
            (Some((lx, ly)), Some((cx, cy))) => {
                let dx = cx - lx;
                let dy = cy - ly;
                (dx * dx + dy * dy).sqrt() / dt.max(0.001)
            }
            _ => 0.0,
        };
        self.cursor_speed = self.cursor_speed * 0.5 + instant_speed * 0.5;
        self.last_cursor = cursor;

        if self.paused {
            for pet in &mut self.pets {
                pet.anim_time += dt * 0.25;
            }
            return;
        }

        let count = self.pets.len();
        let cursor_speed = self.cursor_speed;
        let mut desired_cursor_warp: Option<(f32, f32)> = None;
        self.emit_scratch.clear();
        {
            let PetWorld {
                pets,
                props,
                physics,
                rng,
                emit_scratch,
                ..
            } = self;
            let mut any_pet_grabbing = pets.iter().any(|p| p.state == PetState::GrabCursor);
            for pet in pets.iter_mut() {
                fsm::step_pet_fsm(
                    pet,
                    dt,
                    bounds,
                    physics,
                    cursor,
                    cursor_speed,
                    force_release_grab,
                    &mut any_pet_grabbing,
                    props,
                    rng,
                    emit_scratch,
                );
                physics::step_pet_physics(pet, dt, bounds, physics);
                if pet.state == PetState::GrabCursor && desired_cursor_warp.is_none() {
                    let size = pet.pixel_size(physics.scale);
                    let (ax, ay) = fsm::cursor_grab_anchor(&pet.species, pet.facing);
                    let gx = (pet.x + size * ax)
                        .clamp(bounds.x + 8.0, (bounds.right() - 8.0).max(bounds.x + 8.0));
                    let gy = (pet.y + size * ay)
                        .clamp(bounds.y + 8.0, (bounds.bottom() - 8.0).max(bounds.y + 8.0));
                    pet.last_warped_pos = Some((gx, gy));
                    desired_cursor_warp = Some((gx, gy));
                }
            }

            // Fade props smoothly in/out
            for prop in props.iter_mut() {
                if prop.fading_out {
                    prop.alpha = (prop.alpha - dt * 1.8).max(0.0);
                } else {
                    prop.alpha = (prop.alpha + dt * 2.8).min(1.0);
                }
            }
            props.retain(|pr| !pr.fading_out || pr.alpha > 0.01);

            // Multi-pet friendly greetings when two pets pass near each other
            if count >= 2 {
                fsm::check_multi_pet_greetings(pets, physics, emit_scratch);
            }
        }

        let mut emitted = std::mem::take(&mut self.emit_scratch);
        for p in emitted.drain(..) {
            self.push_particle(p);
        }
        self.emit_scratch = emitted;
        self.desired_cursor_warp = desired_cursor_warp;
    }

    fn update_particles(&mut self, dt: f32, bounds: &VirtualBounds) {
        let gravity = self.physics.gravity;
        let drag_soft = 0.96_f32.powf(dt * 60.0);
        let drag_dust = 0.90_f32.powf(dt * 60.0);
        for p in &mut self.particles {
            p.age += dt;
            match &p.kind {
                ParticleKind::Crumb(_) => {
                    p.vy += gravity * 0.45 * dt;
                }
                ParticleKind::Dust => {
                    p.vx *= drag_dust;
                    p.vy -= 14.0 * dt;
                }
                ParticleKind::Ball => {
                    p.vy += gravity * 0.85 * dt;
                    if p.y > bounds.floor_y - 6.0 {
                        p.y = bounds.floor_y - 6.0;
                        p.vy = -p.vy.abs() * 0.65;
                        p.vx *= 0.82;
                    }
                    if p.x < bounds.x + 6.0 {
                        p.x = bounds.x + 6.0;
                        p.vx = p.vx.abs() * 0.7;
                    } else if p.x > bounds.right() - 6.0 {
                        p.x = bounds.right() - 6.0;
                        p.vx = -p.vx.abs() * 0.7;
                    }
                }
                ParticleKind::Heart | ParticleKind::Zzz | ParticleKind::Text(_) => {
                    p.vx *= drag_soft;
                }
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
        }
        self.particles.retain(|p| p.age < p.lifetime);
    }
}
