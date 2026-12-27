use std::fs;
use std::path::PathBuf;

use raw_window_handle::RawWindowHandle;
use x11rb::connection::Connection;
use x11rb::protocol::randr;
use x11rb::protocol::shape::{self, SK};
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ClipOrdering, ConnectionExt as XProtoExt, EventMask, KeyButMask,
    Rectangle, Window,
};
use x11rb::rust_connection::RustConnection;

use crate::sim::MonitorRect;

pub fn list_monitors() -> Vec<MonitorRect> {
    let mut monitors = Vec::new();
    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        return monitors;
    };
    let screen = &conn.setup().roots[screen_num];
    let root = screen.root;

    let workarea = read_net_workarea(&conn, root);

    if let Ok(cookie) = randr::get_monitors(&conn, root, true)
        && let Ok(reply) = cookie.reply()
    {
        for m in reply.monitors {
            let name = conn
                .get_atom_name(m.name)
                .ok()
                .and_then(|c| c.reply().ok())
                .map(|r| String::from_utf8_lossy(&r.name).to_string())
                .unwrap_or_else(|| "Display".to_string());

            let x = m.x as f32;
            let y = m.y as f32;
            let width = (m.width as f32).max(1.0);
            let height = (m.height as f32).max(1.0);

            let (work_x, work_y, work_width, work_height) = if let Some((wx, wy, ww, wh)) = workarea
            {
                let ix0 = x.max(wx);
                let iy0 = y.max(wy);
                let ix1 = (x + width).min(wx + ww);
                let iy1 = (y + height).min(wy + wh);
                if ix1 > ix0 && iy1 > iy0 {
                    (ix0, iy0, ix1 - ix0, iy1 - iy0)
                } else {
                    (x, y, width, height)
                }
            } else {
                (x, y, width, height)
            };

            let scale_factor = read_dpi_scale(&conn, root);

            monitors.push(MonitorRect {
                name,
                x,
                y,
                width,
                height,
                work_x,
                work_y,
                work_width,
                work_height,
                scale_factor,
                is_primary: m.primary,
            });
        }
    }

    let scale_factor = read_dpi_scale(&conn, root);
    if monitors.is_empty() {
        let w = screen.width_in_pixels as f32;
        let h = screen.height_in_pixels as f32;
        let (wx, wy, ww, wh) = workarea.unwrap_or((0.0, 0.0, w, h));
        monitors.push(MonitorRect {
            name: "Primary".to_string(),
            x: 0.0,
            y: 0.0,
            width: w,
            height: h,
            work_x: wx,
            work_y: wy,
            work_width: ww,
            work_height: wh,
            scale_factor,
            is_primary: true,
        });
    }

    monitors
}

fn read_net_workarea(conn: &RustConnection, root: Window) -> Option<(f32, f32, f32, f32)> {
    let atom = conn
        .intern_atom(false, b"_NET_WORKAREA")
        .ok()?
        .reply()
        .ok()?
        .atom;
    let reply = conn
        .get_property(false, root, atom, AtomEnum::CARDINAL, 0, 4)
        .ok()?
        .reply()
        .ok()?;
    let vals: Vec<u32> = reply.value32()?.collect();
    if vals.len() >= 4 {
        Some((
            vals[0] as f32,
            vals[1] as f32,
            vals[2] as f32,
            vals[3] as f32,
        ))
    } else {
        None
    }
}

fn read_dpi_scale(conn: &RustConnection, root: Window) -> f32 {
    if let Ok(reply_cookie) = conn.get_property(
        false,
        root,
        AtomEnum::RESOURCE_MANAGER,
        AtomEnum::STRING,
        0,
        8192,
    ) && let Ok(reply) = reply_cookie.reply()
        && let Ok(text) = std::str::from_utf8(&reply.value)
    {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("Xft.dpi:")
                && let Ok(dpi) = rest.trim().parse::<f32>()
                && dpi.is_finite()
                && dpi > 48.0
            {
                return (dpi / 96.0).clamp(1.0, 3.0);
            }
        }
    }
    std::env::var("GDK_SCALE")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(1.0)
        .clamp(1.0, 3.0)
}

#[allow(dead_code)]
pub fn global_cursor_pos() -> Option<(f32, f32)> {
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen_num].root;
    let reply = conn.query_pointer(root).ok()?.reply().ok()?;
    Some((reply.root_x as f32, reply.root_y as f32))
}

#[allow(dead_code)]
pub fn set_cursor_pos(x: i32, y: i32) -> bool {
    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        return false;
    };
    let root = conn.setup().roots[screen_num].root;
    let dx = x.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    let dy = y.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    let ok = conn
        .warp_pointer(x11rb::NONE, root, 0, 0, 0, 0, dx, dy)
        .is_ok();
    let _ = conn.flush();
    ok
}

pub struct X11OverlayHelper {
    conn: Option<RustConnection>,
    root: Window,
    shape_ready: bool,
    shape_active: bool,
    hints_applied: bool,
    last_always_on_top: Option<bool>,
    logged_shape: bool,
    scratch_x_rects: Vec<Rectangle>,
}

impl X11OverlayHelper {
    pub fn new() -> Self {
        let (conn, root, shape_ready) = match x11rb::connect(None) {
            Ok((c, screen_num)) => {
                let root = c.setup().roots[screen_num].root;
                let ok = shape::query_version(&c)
                    .ok()
                    .and_then(|cookie| cookie.reply().ok())
                    .is_some();
                (Some(c), root, ok)
            }
            Err(err) => {
                log::warn!("X11 helper unavailable (likely Wayland-native session): {err}");
                (None, 0, false)
            }
        };
        Self {
            conn,
            root,
            shape_ready,
            shape_active: false,
            hints_applied: false,
            last_always_on_top: None,
            logged_shape: false,
            scratch_x_rects: Vec::with_capacity(8),
        }
    }

    pub fn is_shape_active(&self) -> bool {
        self.shape_active
    }

    pub fn query_cursor_local(&self, handle: RawWindowHandle) -> Option<(f32, f32)> {
        self.query_cursor_local_and_buttons(handle)
            .map(|(x, y, _)| (x, y))
    }

    pub fn query_cursor_local_and_buttons(
        &self,
        handle: RawWindowHandle,
    ) -> Option<(f32, f32, bool)> {
        let win = extract_x11_window(handle)?;
        let conn = self.conn.as_ref()?;
        let reply = conn.query_pointer(win).ok()?.reply().ok()?;
        let buttons_down = reply
            .mask
            .intersects(KeyButMask::BUTTON1 | KeyButMask::BUTTON2 | KeyButMask::BUTTON3);
        Some((reply.win_x as f32, reply.win_y as f32, buttons_down))
    }

    pub fn warp_cursor_local(
        &self,
        handle: RawWindowHandle,
        local_x_phys: f32,
        local_y_phys: f32,
    ) -> bool {
        let Some(win) = extract_x11_window(handle) else {
            return false;
        };
        let Some(conn) = self.conn.as_ref() else {
            return false;
        };
        let dx = local_x_phys.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        let dy = local_y_phys.round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        let ok = conn
            .warp_pointer(x11rb::NONE, win, 0, 0, 0, 0, dx, dy)
            .is_ok();
        let _ = conn.flush();
        ok
    }

    pub fn apply_ewmh_hints(&mut self, handle: RawWindowHandle, always_on_top: bool) {
        if self.hints_applied && self.last_always_on_top == Some(always_on_top) {
            return;
        }
        let Some(win) = extract_x11_window(handle) else {
            return;
        };
        let Some(conn) = &self.conn else {
            return;
        };
        let root = self.root;
        let Some(atom_state) = intern(conn, b"_NET_WM_STATE") else {
            return;
        };

        if !self.hints_applied {
            // Add SKIP_TASKBAR & SKIP_PAGER
            if let (Some(skip_tb), Some(skip_pg)) = (
                intern(conn, b"_NET_WM_STATE_SKIP_TASKBAR"),
                intern(conn, b"_NET_WM_STATE_SKIP_PAGER"),
            ) {
                send_ewmh_client_message(conn, root, win, atom_state, [1, skip_tb, skip_pg, 1, 0]);
            }
            // Add STICKY (all virtual desktops)
            if let Some(sticky) = intern(conn, b"_NET_WM_STATE_STICKY") {
                send_ewmh_client_message(conn, root, win, atom_state, [1, sticky, 0, 1, 0]);
            }
            // Remove MAXIMIZED_HORZ & MAXIMIZED_VERT so Mutter keeps it in the floating above layer
            if let (Some(max_h), Some(max_v)) = (
                intern(conn, b"_NET_WM_STATE_MAXIMIZED_HORZ"),
                intern(conn, b"_NET_WM_STATE_MAXIMIZED_VERT"),
            ) {
                send_ewmh_client_message(conn, root, win, atom_state, [0, max_h, max_v, 1, 0]);
            }
            // Pin to ALL virtual workspaces (0xFFFFFFFF)
            if let Some(atom_desktop) = intern(conn, b"_NET_WM_DESKTOP") {
                send_ewmh_client_message(conn, root, win, atom_desktop, [0xFFFF_FFFF, 1, 0, 0, 0]);
            }
            self.hints_applied = true;
        }

        if self.last_always_on_top != Some(always_on_top)
            && let Some(above) = intern(conn, b"_NET_WM_STATE_ABOVE")
        {
            let action = if always_on_top { 1 } else { 0 };
            send_ewmh_client_message(conn, root, win, atom_state, [action, above, 0, 1, 0]);
            self.last_always_on_top = Some(always_on_top);
        }

        let _ = conn.flush();
    }

    pub fn set_input_shape(
        &mut self,
        handle: RawWindowHandle,
        rects: &[(i32, i32, i32, i32)],
        full_window: bool,
    ) -> bool {
        let Some(win) = extract_x11_window(handle) else {
            return false;
        };
        if !self.shape_ready {
            return false;
        }
        let Some(conn) = &self.conn else {
            return false;
        };

        if full_window {
            // Reset SHAPE::INPUT mask to 0 (None) so the entire window accepts input during drag.
            let res = shape::mask(conn, shape::SO::SET, SK::INPUT, win, 0, 0, 0u32);
            let _ = conn.flush();
            return res.is_ok();
        }

        self.scratch_x_rects.clear();
        self.scratch_x_rects
            .extend(rects.iter().map(|&(x, y, w, h)| Rectangle {
                x: x.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                y: y.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                width: w.clamp(1, u16::MAX as i32) as u16,
                height: h.clamp(1, u16::MAX as i32) as u16,
            }));

        let ok = shape::rectangles(
            conn,
            shape::SO::SET,
            SK::INPUT,
            ClipOrdering::UNSORTED,
            win,
            0,
            0,
            &self.scratch_x_rects,
        )
        .is_ok();
        let _ = conn.flush();
        if ok {
            self.shape_active = true;
            if !self.logged_shape {
                log::info!(
                    "Applied X11 SHAPE input region | window=0x{win:x} | rects={} | first={:?}",
                    self.scratch_x_rects.len(),
                    self.scratch_x_rects.first()
                );
                self.logged_shape = true;
            }
        }
        ok
    }
}

fn send_ewmh_client_message(
    conn: &RustConnection,
    root: Window,
    win: Window,
    msg_type: u32,
    data: [u32; 5],
) {
    let event = ClientMessageEvent::new(32, win, msg_type, data);
    let _ = conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        event,
    );
}

fn extract_x11_window(handle: RawWindowHandle) -> Option<Window> {
    match handle {
        RawWindowHandle::Xlib(h) => Some(h.window as Window),
        RawWindowHandle::Xcb(h) => Some(h.window.get()),
        _ => None,
    }
}

impl Default for X11OverlayHelper {
    fn default() -> Self {
        Self::new()
    }
}

fn intern(conn: &RustConnection, name: &[u8]) -> Option<u32> {
    conn.intern_atom(false, name)
        .ok()?
        .reply()
        .ok()
        .map(|r| r.atom)
}

fn autostart_desktop_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("autostart").join("pawsel.desktop"))
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let path = autostart_desktop_path()
        .ok_or_else(|| "Could not determine ~/.config/autostart directory".to_string())?;
    if !enabled {
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("Failed to remove autostart file: {e}"))?;
        }
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create autostart directory: {e}"))?;
    }
    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to resolve current executable: {e}"))?;
    let content = format!(
        "[Desktop Entry]\nType=Application\nName=Pawsel\nComment=Cross-platform pixel-art desktop pet companion\nExec=\"{}\" --background\nIcon=pawsel\nTerminal=false\nCategories=Utility;Game;\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    );
    fs::write(&path, content).map_err(|e| format!("Failed to write autostart file: {e}"))?;
    Ok(())
}

pub fn is_autostart_enabled() -> bool {
    autostart_desktop_path().is_some_and(|p| p.exists())
}
