use std::fs;
use std::path::PathBuf;

use raw_window_handle::RawWindowHandle;
use x11rb::connection::Connection;
use x11rb::protocol::randr;
use x11rb::protocol::shape::SK;
use x11rb::protocol::xfixes::{self, ConnectionExt as XFixesExt};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as XProtoExt, PropMode, Rectangle, Window};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as WrapperExt;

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

            let scale_factor = std::env::var("GDK_SCALE")
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(1.0)
                .clamp(1.0, 3.0);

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
            scale_factor: 1.0,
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

pub fn global_cursor_pos() -> Option<(f32, f32)> {
    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen_num].root;
    let reply = conn.query_pointer(root).ok()?.reply().ok()?;
    Some((reply.root_x as f32, reply.root_y as f32))
}

pub struct X11OverlayHelper {
    conn: Option<RustConnection>,
    xfixes_ready: bool,
    hints_applied: bool,
}

impl X11OverlayHelper {
    pub fn new() -> Self {
        let (conn, xfixes_ready) = match x11rb::connect(None) {
            Ok((c, _)) => {
                let ok = xfixes::query_version(&c, 5, 0)
                    .ok()
                    .and_then(|cookie| cookie.reply().ok())
                    .is_some();
                (Some(c), ok)
            }
            Err(err) => {
                log::warn!("X11 helper unavailable (likely Wayland-native session): {err}");
                (None, false)
            }
        };
        Self {
            conn,
            xfixes_ready,
            hints_applied: false,
        }
    }

    pub fn apply_ewmh_hints(&mut self, handle: RawWindowHandle, always_on_top: bool) {
        if self.hints_applied {
            return;
        }
        let RawWindowHandle::Xlib(h) = handle else {
            return;
        };
        let Some(conn) = &self.conn else {
            return;
        };
        let win = h.window as Window;

        let atom_state = intern(conn, b"_NET_WM_STATE");
        let atom_skip_taskbar = intern(conn, b"_NET_WM_STATE_SKIP_TASKBAR");
        let atom_skip_pager = intern(conn, b"_NET_WM_STATE_SKIP_PAGER");
        let atom_sticky = intern(conn, b"_NET_WM_STATE_STICKY");
        let atom_above = intern(conn, b"_NET_WM_STATE_ABOVE");
        let atom_type = intern(conn, b"_NET_WM_WINDOW_TYPE");
        let atom_dock = intern(conn, b"_NET_WM_WINDOW_TYPE_UTILITY");

        if let (Some(state), Some(skip_tb), Some(skip_pg), Some(sticky), Some(above)) = (
            atom_state,
            atom_skip_taskbar,
            atom_skip_pager,
            atom_sticky,
            atom_above,
        ) {
            let mut props = vec![skip_tb, skip_pg, sticky];
            if always_on_top {
                props.push(above);
            }
            let _ = conn.change_property32(PropMode::REPLACE, win, state, AtomEnum::ATOM, &props);
        }

        if let (Some(ty), Some(dock)) = (atom_type, atom_dock) {
            let _ = conn.change_property32(PropMode::REPLACE, win, ty, AtomEnum::ATOM, &[dock]);
        }

        let _ = conn.flush();
        self.hints_applied = true;
    }

    pub fn set_input_shape(
        &mut self,
        handle: RawWindowHandle,
        rects: &[(i32, i32, i32, i32)],
        full_window: bool,
    ) -> bool {
        let RawWindowHandle::Xlib(h) = handle else {
            return false;
        };
        if !self.xfixes_ready {
            return false;
        }
        let Some(conn) = &self.conn else {
            return false;
        };
        let win = h.window as Window;

        if full_window {
            // 0 = None resets the input shape so the entire window accepts input
            let res = conn.xfixes_set_window_shape_region(win, SK::INPUT, 0, 0, 0u32);
            let _ = conn.flush();
            return res.is_ok();
        }

        let Ok(region) = conn.generate_id() else {
            return false;
        };

        let x_rects: Vec<Rectangle> = rects
            .iter()
            .map(|&(x, y, w, h)| Rectangle {
                x: x.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                y: y.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                width: w.clamp(1, u16::MAX as i32) as u16,
                height: h.clamp(1, u16::MAX as i32) as u16,
            })
            .collect();

        if conn.xfixes_create_region(region, &x_rects).is_err() {
            return false;
        }
        let ok = conn
            .xfixes_set_window_shape_region(win, SK::INPUT, 0, 0, region)
            .is_ok();
        let _ = conn.xfixes_destroy_region(region);
        let _ = conn.flush();
        ok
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
        "[Desktop Entry]\nType=Application\nName=Pawsel\nComment=Cross-platform pixel-art desktop pet companion\nExec=\"{}\"\nIcon=pawsel\nTerminal=false\nCategories=Utility;Game;\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    );
    fs::write(&path, content).map_err(|e| format!("Failed to write autostart file: {e}"))?;
    Ok(())
}

pub fn is_autostart_enabled() -> bool {
    autostart_desktop_path().is_some_and(|p| p.exists())
}
