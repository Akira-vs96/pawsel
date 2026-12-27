# Pawsel

**Pawsel** (*paws* + *pixel*) is a lightweight, cross-platform pixel-art desktop pet companion written in **Rust** for **Windows (10/11)** and **Linux (X11 + Wayland/XWayland)**.

Bring cozy pixel critters onto your desktop — they walk along your taskbar, eat snacks, nap with `Zzz`, blush with pixel hearts when petted, play with bouncing balls, and let you click straight through transparent space to keep working uninterrupted.

---

## Features

- **Crisp Pixel-Art Rendering**: True nearest-neighbor (`TextureFilter::Nearest`) 32×32 sprites with `1x–4x` scaling (32 px to 128 px).
- **Transparent Always-On-Top Overlay**: Frameless window (`decorations: false`) with native **click-through** (XFixes input regions on Linux X11/XWayland, dynamic `MousePassthrough` on Windows).
- **Autonomous FSM & 2D Physics**:
  - **Walk & Explore** along screen edges and taskbar work area.
  - **Eat** species-specific snacks (Carrot, Fish, Bone, Berry, Bug, Bread) with crumbs and `crunch!` text.
  - **Sleep** curled up with floating `Zzz`.
  - **Petting** on click/hover-rub/menu with blushing `^ ^` eyes, hearts, and `+Joy!`.
  - **Drag & Toss** with gravity, soft bounce, and landing squash.
  - **Play** with hops, cursor chasing, and a bouncing ball.
  - **Multi-Pet Mode**: spawn several different pets at once with proximity greetings.
- **Built-in Species (zero external files required)**:
  - Bunny (*default*), Cat / Kitten, Dog / Puppy, Red Fox, Tree Frog, Duckling.
- **Skins & Accessories**:
  - Bunny skins: *Classic White*, *Strawberry Pink*, *Tuxedo Black*, *Wizard Hat*, *Cyber Bunny*, *Golden Caramel* (plus multiple palettes for every other species).
  - Mix-and-match accessories: *Bowtie*, *Glasses*, *Straw Hat*, *Royal Crown*, *Backpack*.
- **Customization Studio & Built-in 32×32 Pixel Editor**:
  - Modern dark-theme manager window with sidebar (`Choose Pet`, `Skins & Outfits`, `Pixel Editor`, `Physics & Behavior`, `System Settings`).
  - Integrated pixel editor with Pencil, Eraser, Flood Fill, Eyedropper, Mirror X, Undo/Redo, 16-color palette + custom picker, and multi-frame animation timeline.
  - **Hot-Reload**: watches `Assets/Custom` (via `notify`) so edits from Aseprite, Piskel, or the built-in editor update live without restarting.
- **System Tray & Right-Click Menu**:
  - Context menu on any pet: `Pet`, `Feed`, `Sleep`, `Pick Up / Toss`, `Play`, `Settings`, `Remove Pet`, `Quit`.
  - System tray (`StatusNotifierItem` / `ksni` on Linux, native Win32 tray on Windows).

---

## Installation

### Linux (1-line installer)

```bash
curl -fsSL https://raw.githubusercontent.com/Akira-vs96/pawsel/main/install.sh | bash
```

This installs the `pawsel` binary to `~/.local/bin/pawsel`, icon, and `.desktop` menu entry.  
To uninstall:

```bash
curl -fsSL https://raw.githubusercontent.com/Akira-vs96/pawsel/main/install.sh | bash -s -- --uninstall
```

Or download from [GitHub Releases](https://github.com/Akira-vs96/pawsel/releases/latest):
- **`pawsel-linux-x86_64.deb`** — Debian/Ubuntu package (`sudo dpkg -i pawsel-linux-x86_64.deb`)
- **`pawsel-linux-x86_64.AppImage`** — portable AppImage (`chmod +x` and run)
- **`pawsel-linux-x86_64.tar.gz`** — standalone archive

### Windows (10/11)

Download from [GitHub Releases](https://github.com/Akira-vs96/pawsel/releases/latest):
- **`pawsel-windows-x86_64.msi`** — standard installer with Start Menu shortcut & uninstaller
- **`pawsel-windows-x86_64-portable.exe`** — single-file portable executable

### Build from Source

```bash
git clone https://github.com/Akira-vs96/pawsel.git
cd pawsel
cargo build --release
```

Linux build dependencies (Debian/Ubuntu):

```bash
sudo apt-get install libgl1-mesa-dev libx11-dev libxfixes-dev libxext-dev \
  libxrandr-dev libxcursor-dev libxi-dev libxcb1-dev libwayland-dev \
  pkg-config libfontconfig1-dev libfreetype6-dev
```

---

## Linux Wayland vs X11 Notes

- On **X11**, Pawsel uses EWMH hints (`_NET_WM_STATE_ABOVE`, `_NET_WM_STATE_SKIP_TASKBAR`) and **XFixes input shapes** for exact per-pet click-through.
- On **Wayland** sessions where `DISPLAY` is available (GNOME, KDE, Hyprland, Sway with XWayland), Pawsel automatically selects **XWayland** (`WINIT_UNIX_BACKEND=x11`) so always-on-top, positioning, and click-through work reliably.
- To test native Wayland mode explicitly, pass `--force-wayland`. Note that Wayland compositors intentionally restrict global window positioning and always-on-top hints for regular client windows.

---

## CLI Options

```text
--open-manager           Open the Customization Manager on startup (default)
--background             Start silently in the tray without opening the Manager
--assets-dir <PATH>      Override the Assets/Custom directory
--generate-assets <DIR>  Generate built-in PNG/JSON sprites and icons into <DIR>
--force-wayland          Use native Wayland backend instead of XWayland fallback
--smoke-test <SECS>      Run timed smoke test and exit cleanly
-h, --help               Print help
-V, --version            Print version
```

---

## Custom Skins & Modding Guide

1. Open **Settings → Open Skins Folder** (or **Pixel Editor → Open Skins Folder (Assets/Custom)**).
   - Linux: `~/.local/share/pawsel/Assets/Custom/`
   - Windows: `%LOCALAPPDATA%\Pawsel\Pawsel\data\Assets\Custom\`
2. Create a subfolder (e.g. `my_bunny/`) containing `sprite_sheet.png` and `skin.json`:

```json
{
  "schema_version": 1,
  "id": "my_bunny",
  "name": "My Bunny",
  "species": "bunny",
  "author": "You",
  "sprite_sheet": "sprite_sheet.png",
  "frame_width": 32,
  "frame_height": 32,
  "animations": {
    "idle":  { "row": 0, "frames": 2, "fps": 2.5 },
    "walk":  { "row": 1, "frames": 4, "fps": 7.0 },
    "eat":   { "row": 2, "frames": 3, "fps": 5.5 },
    "sleep": { "row": 3, "frames": 2, "fps": 1.5 },
    "pet":   { "row": 4, "frames": 3, "fps": 5.0 },
    "play":  { "row": 5, "frames": 2, "fps": 6.0 },
    "drag":  { "row": 6, "frames": 2, "fps": 5.0 }
  }
}
```

3. Save changes in **Aseprite**, **Piskel**, or the built-in Pixel Editor — Pawsel automatically detects and hot-reloads the skin without restarting! Broken JSON or undersized PNGs never crash the app; they show a clear diagnostic error in System Settings and safely fall back to the default skin.

Built-in reference sprite sheets generated from the engine are available in [`assets/builtin/`](assets/builtin/).

---

## License

MIT — see [LICENSE](LICENSE).
