use std::path::Path;
use std::time::Duration;
#[cfg(target_os = "linux")]
use std::time::Instant;

use raw_window_handle::RawWindowHandle;

use crate::sim::{MonitorRect, RectF};

/// Minimum interval between X11 SHAPE input-region updates (~12.5 Hz).
pub const SHAPE_MIN_INTERVAL: Duration = Duration::from_millis(80);
/// Minimum hitbox displacement (in physical pixels) before re-uploading X11 SHAPE.
pub const SHAPE_MOVE_THRESHOLD_PX: i32 = 5;

/// Pure throttling predicate for X11 SHAPE input regions (unit-testable).
#[allow(clippy::too_many_arguments)]
pub fn should_update_input_shape(
    initialized: bool,
    last_full: bool,
    full: bool,
    last_vp: (i32, i32),
    vp: (i32, i32),
    last_rects: &[(i32, i32, i32, i32)],
    new_rects: &[(i32, i32, i32, i32)],
    elapsed: Duration,
) -> bool {
    if !initialized || last_full != full || last_vp != vp || last_rects.len() != new_rects.len() {
        return true;
    }
    if elapsed < SHAPE_MIN_INTERVAL {
        return false;
    }
    last_rects.iter().zip(new_rects.iter()).any(|(a, b)| {
        (a.0 - b.0).abs() >= SHAPE_MOVE_THRESHOLD_PX
            || (a.1 - b.1).abs() >= SHAPE_MOVE_THRESHOLD_PX
            || (a.2 - b.2).abs() >= SHAPE_MOVE_THRESHOLD_PX
            || (a.3 - b.3).abs() >= SHAPE_MOVE_THRESHOLD_PX
    })
}

#[cfg(target_os = "linux")]
pub mod linux;
pub mod single_instance;
pub mod tray;
#[cfg(target_os = "windows")]
pub mod windows;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionBackend {
    Windows,
    X11,
    XWayland,
    WaylandNative,
    Other,
}

impl SessionBackend {
    pub fn display_name(self) -> &'static str {
        match self {
            SessionBackend::Windows => "Windows (Win32)",
            SessionBackend::X11 => "Linux (X11)",
            SessionBackend::XWayland => "Linux (XWayland on Wayland)",
            SessionBackend::WaylandNative => "Linux (Wayland Native)",
            SessionBackend::Other => "Other OS",
        }
    }

    pub fn supports_precise_click_through(self) -> bool {
        matches!(
            self,
            SessionBackend::Windows | SessionBackend::X11 | SessionBackend::XWayland
        )
    }

    pub fn notes(self) -> &'static str {
        match self {
            SessionBackend::Windows => {
                "Full support: transparent always-on-top overlay, dynamic click-through, taskbar bounds, and multi-monitor positioning."
            }
            SessionBackend::X11 => {
                "Full support: EWMH always-on-top, XFixes native input-shape click-through, RandR multi-monitor bounds, and taskbar detection."
            }
            SessionBackend::XWayland => {
                "Running via XWayland for reliable always-on-top, positioning, and XFixes click-through on Wayland compositors."
            }
            SessionBackend::WaylandNative => {
                "Wayland compositors restrict global window positioning and always-on-top hints. Use XWayland (default when DISPLAY is set) for best overlay behavior."
            }
            SessionBackend::Other => "Basic windowed fallback mode.",
        }
    }
}

pub fn detect_session_backend(force_wayland: bool) -> SessionBackend {
    #[cfg(target_os = "windows")]
    {
        let _ = force_wayland;
        SessionBackend::Windows
    }
    #[cfg(target_os = "linux")]
    {
        let has_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let has_x11 = std::env::var_os("DISPLAY").is_some();
        if force_wayland && has_wayland {
            SessionBackend::WaylandNative
        } else if has_wayland && has_x11 {
            SessionBackend::XWayland
        } else if has_x11 {
            SessionBackend::X11
        } else if has_wayland {
            SessionBackend::WaylandNative
        } else {
            SessionBackend::Other
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = force_wayland;
        SessionBackend::Other
    }
}

pub fn list_monitors() -> Vec<MonitorRect> {
    #[cfg(target_os = "linux")]
    {
        linux::list_monitors()
    }
    #[cfg(target_os = "windows")]
    {
        windows::list_monitors()
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        Vec::new()
    }
}

pub fn global_cursor_pos() -> Option<(f32, f32)> {
    #[cfg(target_os = "windows")]
    {
        windows::global_cursor_pos()
    }
    #[cfg(target_os = "linux")]
    {
        linux::global_cursor_pos()
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        None
    }
}

pub fn set_cursor_pos(x: i32, y: i32) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::set_cursor_pos(x, y)
    }
    #[cfg(target_os = "linux")]
    {
        linux::set_cursor_pos(x, y)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (x, y);
        false
    }
}

pub fn open_folder(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path)
        .map_err(|e| format!("Failed to create folder {}: {e}", path.display()))?;
    open::that(path).map_err(|e| format!("Failed to open folder {}: {e}", path.display()))
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        linux::set_autostart(enabled)
    }
    #[cfg(target_os = "windows")]
    {
        windows::set_autostart(enabled)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = enabled;
        Err("Autostart is not supported on this platform.".to_string())
    }
}

pub fn is_autostart_enabled() -> bool {
    #[cfg(target_os = "linux")]
    {
        linux::is_autostart_enabled()
    }
    #[cfg(target_os = "windows")]
    {
        windows::is_autostart_enabled()
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        false
    }
}

pub struct ClickThroughController {
    #[cfg(target_os = "linux")]
    inner: linux::X11OverlayHelper,
    #[cfg(target_os = "windows")]
    inner: windows::Win32OverlayHelper,
    #[cfg(target_os = "linux")]
    last_rects: Vec<(i32, i32, i32, i32)>,
    #[cfg(target_os = "linux")]
    scratch_quantized: Vec<(i32, i32, i32, i32)>,
    #[cfg(target_os = "linux")]
    last_full: bool,
    #[cfg(target_os = "linux")]
    last_vp_size: (i32, i32),
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    last_passthrough: Option<bool>,
    #[cfg(target_os = "linux")]
    last_shape_update: Instant,
    #[cfg(target_os = "linux")]
    shape_initialized: bool,
}

impl Default for ClickThroughController {
    fn default() -> Self {
        Self::new()
    }
}

impl ClickThroughController {
    pub fn new() -> Self {
        Self {
            #[cfg(target_os = "linux")]
            inner: linux::X11OverlayHelper::new(),
            #[cfg(target_os = "windows")]
            inner: windows::Win32OverlayHelper::new(),
            #[cfg(target_os = "linux")]
            last_rects: Vec::with_capacity(8),
            #[cfg(target_os = "linux")]
            scratch_quantized: Vec::with_capacity(8),
            #[cfg(target_os = "linux")]
            last_full: false,
            #[cfg(target_os = "linux")]
            last_vp_size: (0, 0),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            last_passthrough: None,
            #[cfg(target_os = "linux")]
            last_shape_update: Instant::now(),
            #[cfg(target_os = "linux")]
            shape_initialized: false,
        }
    }

    pub fn click_through_active(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.inner.is_shape_active() || self.last_passthrough == Some(true)
        }
        #[cfg(target_os = "windows")]
        {
            self.last_passthrough.is_some()
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            false
        }
    }

    /// Queries the OS pointer position in logical coordinates relative to the overlay window.
    /// Works even when the overlay window is click-through (e.g., X11 SHAPE input region).
    pub fn query_cursor_local(
        &self,
        handle: RawWindowHandle,
        pixels_per_point: f32,
    ) -> Option<(f32, f32)> {
        self.query_cursor_local_and_buttons(handle, pixels_per_point)
            .map(|(x, y, _)| (x, y))
    }

    /// Queries the OS pointer position in logical coordinates relative to the overlay window,
    /// along with whether any primary/secondary/middle mouse button is currently held down.
    pub fn query_cursor_local_and_buttons(
        &self,
        handle: RawWindowHandle,
        pixels_per_point: f32,
    ) -> Option<(f32, f32, bool)> {
        let scale = pixels_per_point.max(0.5);
        #[cfg(target_os = "linux")]
        {
            self.inner
                .query_cursor_local_and_buttons(handle)
                .map(|(px, py, btn)| (px / scale, py / scale, btn))
        }
        #[cfg(target_os = "windows")]
        {
            match (
                windows::global_cursor_pos(),
                self.inner.window_origin_physical(handle),
            ) {
                (Some((gx, gy)), Some((ox, oy))) => {
                    Some(((gx - ox) / scale, (gy - oy) / scale, false))
                }
                _ => None,
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            let _ = (handle, scale);
            None
        }
    }

    /// Warps the real OS cursor to logical coordinates relative to the overlay window.
    pub fn warp_cursor_local(
        &self,
        handle: RawWindowHandle,
        local_x_logical: f32,
        local_y_logical: f32,
        pixels_per_point: f32,
    ) -> bool {
        let scale = pixels_per_point.max(0.5);
        #[cfg(target_os = "linux")]
        {
            self.inner
                .warp_cursor_local(handle, local_x_logical * scale, local_y_logical * scale)
        }
        #[cfg(target_os = "windows")]
        {
            let Some((ox, oy)) = self.inner.window_origin_physical(handle) else {
                return false;
            };
            let gx = (ox + local_x_logical * scale).round() as i32;
            let gy = (oy + local_y_logical * scale).round() as i32;
            windows::set_cursor_pos(gx, gy)
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            let _ = (handle, local_x_logical, local_y_logical, scale);
            false
        }
    }

    pub fn apply_window_hints(&mut self, handle: RawWindowHandle, always_on_top: bool) {
        #[cfg(target_os = "linux")]
        {
            self.inner.apply_ewmh_hints(handle, always_on_top);
        }
        #[cfg(target_os = "windows")]
        {
            self.inner.apply_window_styles(handle, always_on_top);
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            let _ = (handle, always_on_top);
        }
    }

    /// Updates the interactive (non-click-through) regions in logical points.
    /// When `full_window_interactive` is true (e.g. during drag), the whole overlay receives input.
    /// Returns `Some(true)` if the caller should enable winit MousePassthrough, `Some(false)` to disable it.
    pub fn sync_input_regions(
        &mut self,
        handle: RawWindowHandle,
        rects_logical: &[RectF],
        pixels_per_point: f32,
        viewport_size_logical: (f32, f32),
        full_window_interactive: bool,
        cursor_local_logical: Option<(f32, f32)>,
    ) -> Option<bool> {
        let scale = pixels_per_point.max(0.5);

        #[cfg(target_os = "linux")]
        {
            let _ = cursor_local_logical;
            let vp_q = (
                (viewport_size_logical.0 * scale).round() as i32,
                (viewport_size_logical.1 * scale).round() as i32,
            );
            self.scratch_quantized.clear();
            self.scratch_quantized.extend(rects_logical.iter().map(|r| {
                (
                    (r.x * scale).floor() as i32,
                    (r.y * scale).floor() as i32,
                    (r.w * scale).ceil().max(1.0) as i32,
                    (r.h * scale).ceil().max(1.0) as i32,
                )
            }));
            let now = Instant::now();
            if !should_update_input_shape(
                self.shape_initialized,
                self.last_full,
                full_window_interactive,
                self.last_vp_size,
                vp_q,
                &self.last_rects,
                &self.scratch_quantized,
                now.saturating_duration_since(self.last_shape_update),
            ) {
                return None;
            }
            if self
                .inner
                .set_input_shape(handle, &self.scratch_quantized, full_window_interactive)
            {
                self.shape_initialized = true;
                self.last_shape_update = now;
                self.last_full = full_window_interactive;
                self.last_vp_size = vp_q;
                self.last_rects.clear();
                self.last_rects.extend_from_slice(&self.scratch_quantized);
                None
            } else {
                // Native Wayland fallback: pass clicks through so the Manager & desktop remain usable.
                let desired_passthrough = !full_window_interactive;
                if self.last_passthrough == Some(desired_passthrough) {
                    None
                } else {
                    self.last_passthrough = Some(desired_passthrough);
                    self.shape_initialized = true;
                    self.last_shape_update = now;
                    log::info!(
                        "Wayland native fallback: setting MousePassthrough={desired_passthrough}"
                    );
                    Some(desired_passthrough)
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            let _ = viewport_size_logical;
            let desired_passthrough = if full_window_interactive {
                false
            } else {
                let local_cursor = match (
                    windows::global_cursor_pos(),
                    self.inner.window_origin_physical(handle),
                ) {
                    (Some((gx, gy)), Some((ox, oy))) => {
                        Some(((gx - ox) / scale, (gy - oy) / scale))
                    }
                    _ => cursor_local_logical,
                };
                if let Some((lx, ly)) = local_cursor {
                    let hit = rects_logical.iter().any(|r| r.contains(lx, ly));
                    !hit
                } else {
                    true
                }
            };
            if self.last_passthrough == Some(desired_passthrough) {
                None
            } else {
                self.last_passthrough = Some(desired_passthrough);
                Some(desired_passthrough)
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            let _ = (
                handle,
                rects_logical,
                pixels_per_point,
                viewport_size_logical,
                full_window_interactive,
                cursor_local_logical,
            );
            None
        }
    }
}
