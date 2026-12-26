use std::collections::{BTreeMap, VecDeque};

use image::{Rgba, RgbaImage};

use crate::assets::{
    AnimationClip, AnimationKind, FRAME_SIZE, LoadedSkin, SCHEMA_VERSION, SkinManifest, SpeciesId,
    sanitize_id,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorTool {
    Pencil,
    Eraser,
    Fill,
    Eyedropper,
}

pub const DEFAULT_PALETTE: [[u8; 4]; 16] = [
    [34, 34, 48, 255],    // outline
    [248, 250, 252, 255], // white
    [206, 216, 232, 255], // soft gray
    [52, 56, 72, 255],    // charcoal
    [255, 192, 214, 255], // pink
    [244, 114, 182, 255], // bright pink
    [239, 68, 68, 255],   // red
    [248, 140, 42, 255],  // orange
    [252, 218, 68, 255],  // yellow
    [96, 198, 92, 255],   // green
    [34, 197, 94, 255],   // emerald
    [56, 189, 248, 255],  // cyan
    [59, 130, 246, 255],  // blue
    [139, 92, 246, 255],  // purple
    [196, 128, 62, 255],  // brown
    [236, 182, 112, 255], // caramel
];

pub struct PixelEditorState {
    pub skin_name: String,
    pub species: SpeciesId,
    pub active_anim: AnimationKind,
    pub active_frame: usize,
    pub tool: EditorTool,
    pub mirror_x: bool,
    pub show_grid: bool,
    pub color: [u8; 4],
    pub frames: BTreeMap<AnimationKind, Vec<RgbaImage>>,
    undo_stack: Vec<BTreeMap<AnimationKind, Vec<RgbaImage>>>,
    redo_stack: Vec<BTreeMap<AnimationKind, Vec<RgbaImage>>>,
    pub status_message: Option<(String, bool)>,
    pub dirty: bool,
}

impl Default for PixelEditorState {
    fn default() -> Self {
        let mut frames = BTreeMap::new();
        for kind in AnimationKind::ALL {
            let count = kind.default_frame_count() as usize;
            frames.insert(kind, vec![RgbaImage::new(FRAME_SIZE, FRAME_SIZE); count]);
        }
        Self {
            skin_name: "My Custom Pet".to_string(),
            species: SpeciesId::Bunny,
            active_anim: AnimationKind::Idle,
            active_frame: 0,
            tool: EditorTool::Pencil,
            mirror_x: false,
            show_grid: true,
            color: DEFAULT_PALETTE[4],
            frames,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            status_message: None,
            dirty: false,
        }
    }
}

impl PixelEditorState {
    pub fn load_from_skin(&mut self, skin: &LoadedSkin) {
        self.frames.clear();
        for kind in AnimationKind::ALL {
            let count = kind.default_frame_count() as usize;
            let mut list = Vec::with_capacity(count);
            for f in 0..count {
                let raw = skin.extract_frame(kind, f as u32);
                if raw.width() == FRAME_SIZE && raw.height() == FRAME_SIZE {
                    list.push(raw);
                } else {
                    list.push(image::imageops::resize(
                        &raw,
                        FRAME_SIZE,
                        FRAME_SIZE,
                        image::imageops::FilterType::Nearest,
                    ));
                }
            }
            self.frames.insert(kind, list);
        }
        self.skin_name = format!("{} Custom", skin.manifest.name);
        self.species = skin.species.clone();
        self.active_anim = AnimationKind::Idle;
        self.active_frame = 0;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.dirty = false;
        self.status_message = Some((format!("Loaded '{}' into editor", skin.manifest.name), true));
    }

    pub fn current_frame_image(&self) -> &RgbaImage {
        let list = self
            .frames
            .get(&self.active_anim)
            .expect("All animations initialized");
        let idx = self.active_frame.min(list.len().saturating_sub(1));
        &list[idx]
    }

    pub fn current_frame_count(&self) -> usize {
        self.frames
            .get(&self.active_anim)
            .map(|v| v.len())
            .unwrap_or(1)
    }

    pub fn push_undo(&mut self) {
        if self.undo_stack.len() >= 24 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.frames.clone());
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.frames.clone());
            self.frames = prev;
            self.dirty = true;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.frames.clone());
            self.frames = next;
            self.dirty = true;
            true
        } else {
            false
        }
    }

    pub fn clear_current_frame(&mut self) {
        self.push_undo();
        if let Some(list) = self.frames.get_mut(&self.active_anim)
            && let Some(img) = list.get_mut(self.active_frame)
        {
            *img = RgbaImage::new(FRAME_SIZE, FRAME_SIZE);
            self.dirty = true;
        }
    }

    pub fn apply_tool(&mut self, x: u32, y: u32, push_undo_snapshot: bool) {
        if x >= FRAME_SIZE || y >= FRAME_SIZE {
            return;
        }
        if self.tool == EditorTool::Eyedropper {
            let p = *self.current_frame_image().get_pixel(x, y);
            if p[3] > 0 {
                self.color = p.0;
            }
            return;
        }
        if push_undo_snapshot {
            self.push_undo();
        }
        let col = match self.tool {
            EditorTool::Eraser => Rgba([0, 0, 0, 0]),
            EditorTool::Pencil | EditorTool::Fill | EditorTool::Eyedropper => Rgba(self.color),
        };
        let mirror = self.mirror_x;
        if let Some(list) = self.frames.get_mut(&self.active_anim)
            && let Some(img) = list.get_mut(self.active_frame)
        {
            match self.tool {
                EditorTool::Pencil | EditorTool::Eraser => {
                    img.put_pixel(x, y, col);
                    if mirror {
                        let mx = FRAME_SIZE - 1 - x;
                        img.put_pixel(mx, y, col);
                    }
                    self.dirty = true;
                }
                EditorTool::Fill => {
                    flood_fill(img, x, y, col);
                    self.dirty = true;
                }
                EditorTool::Eyedropper => {}
            }
        }
    }

    pub fn build_sprite_sheet(&self) -> (SkinManifest, RgbaImage) {
        let cols = 4u32;
        let rows = AnimationKind::ALL.len() as u32;
        let mut sheet = RgbaImage::new(cols * FRAME_SIZE, rows * FRAME_SIZE);
        let mut animations = BTreeMap::new();

        for kind in AnimationKind::ALL {
            let list = self.frames.get(&kind).cloned().unwrap_or_default();
            let count = list.len().clamp(1, 4) as u32;
            let row = kind.row_index();
            animations.insert(
                kind.key().to_string(),
                AnimationClip {
                    row,
                    frames: count,
                    fps: kind.default_fps(),
                },
            );
            for (f, img) in list.iter().take(4).enumerate() {
                let ox = f as u32 * FRAME_SIZE;
                let oy = row * FRAME_SIZE;
                for y in 0..FRAME_SIZE.min(img.height()) {
                    for x in 0..FRAME_SIZE.min(img.width()) {
                        sheet.put_pixel(ox + x, oy + y, *img.get_pixel(x, y));
                    }
                }
            }
        }

        let name = if self.skin_name.trim().is_empty() {
            "Custom Pet".to_string()
        } else {
            self.skin_name.trim().to_string()
        };
        let manifest = SkinManifest {
            schema_version: SCHEMA_VERSION,
            id: sanitize_id(&name),
            name,
            species: self.species.slug(),
            author: "User (Pixel Editor)".to_string(),
            sprite_sheet: "sprite_sheet.png".to_string(),
            frame_width: FRAME_SIZE,
            frame_height: FRAME_SIZE,
            animations,
        };
        (manifest, sheet)
    }
}

pub fn flood_fill(img: &mut RgbaImage, start_x: u32, start_y: u32, replacement: Rgba<u8>) {
    let target = *img.get_pixel(start_x, start_y);
    if target == replacement {
        return;
    }
    let w = img.width();
    let h = img.height();
    let mut queue = VecDeque::new();
    queue.push_back((start_x, start_y));
    img.put_pixel(start_x, start_y, replacement);

    while let Some((x, y)) = queue.pop_front() {
        let neighbors = [
            (x.checked_sub(1), Some(y)),
            (x.checked_add(1).filter(|&nx| nx < w), Some(y)),
            (Some(x), y.checked_sub(1)),
            (Some(x), y.checked_add(1).filter(|&ny| ny < h)),
        ];
        for (nx, ny) in neighbors {
            if let (Some(nx), Some(ny)) = (nx, ny)
                && *img.get_pixel(nx, ny) == target
            {
                img.put_pixel(nx, ny, replacement);
                queue.push_back((nx, ny));
            }
        }
    }
}
