# User Guide (`rnote-egui`)

Welcome to `rnote-egui`! If you are familiar with desktop [**Rnote**](https://rnote.flxzt.net), you will feel right at home.

---

## 1. Interface Overview

1. **HeaderBar (Top):**
   - Left: Toggle Left Sidebar, New Tab (`+`), Focus Mode (hides tabs & floating toolbars).
   - Center: Editable document title & folder subtitle.
   - Right: Zoom (`%` reset), Save document, Canvas Menu (zoom presets, touch drawing, pinch lock, origin indicator, clear document), and App Menu (Light/Dark theme, New Tab, Open, Import PDF, Save / Save As, Focus Mode).
2. **Document Tabs Bar:** Open and switch between multiple notebooks or PDFs simultaneously, or close tabs individually.
3. **Top-Center Color Picker Pill:**
   - Stroke nib target + Shape fill bucket target.
   - 8 Adwaita quick-select swatches + full RGBA custom Color Wheel popover.
4. **Left Side Vertical Pen-Options Pill & Bottom-Center Pen Picker Pill:**
   - Switch between **Brush** (`FountainPen`, `Fineliner`, `Highlighter`, `Textured`), **Shaper** (`Line`, `Rectangle`, `Ellipse`, `Arrow`, `CoordSystem2D`, `QuadrantCoordSystem2D`, `CoordSystem3D`, `Grid`), **Typewriter** (inline canvas text), **Eraser** (split-stroke or whole-stroke deletion), **Selector** (`Rectangle` marquee, `Polygon` lasso, `Single` click-to-select, `Intersecting Path`, corner resize w/ aspect lock, rotate handle, `Select All`, `Deselect All`, `Invert Selection Colors`, `Duplicate`, `Delete`), and **Tools** (`VerticalSpace`, `Zoom`, `Laser`).
   - Adjust stroke width via `+`/`-` stepper or 3 proportional quick-width dots.

---

## 2. Left Sidebar (`Workspace` & `Settings`)

Toggle the sidebar from the HeaderBar button at the top left:

### `Workspace` Tab
- View the active folder name/path, click **Open Folder…** to pick a notebook directory, **Refresh**, and click any `.inkbook`, `.rnote`, or `.pdf` item to open it in the canvas.

### `Settings` Tab
- **General:** Switch live between 36 bundled languages (**Language** dropdown — auto-detected from your OS locale on startup), toggle **Right-handed Tools**, **Touch Drawing**, and **Block Pinch Zoom**.
- **Page Format:** Pick **A4, A3, A5, A6, A2, US Letter, US Legal, or Custom** (`W × H`), toggle **Landscape / Portrait**, or click the top-right **Reset Format** icon to restore A4 Portrait defaults.
- **Document:**
  - **Document Layout:** Switch between **Semi-Infinite** (unbounded A4/A3/etc. tiled grid anchored at `(0, 0)`), **Continuous**, **Fixed Size**, and **Infinite**.
  - **Show Format Borders**, **Format Border Color**, **Background Color**, **Pattern** (`Grid`, `Dots`, `Lines`, `Isometric Grid`, `Isometric Dots`, `None`), **Pattern Color**, **Pattern Spacing** (`16–64 px` stepper), **Origin Indicator**, and **Invert Colors**.
- **Button Shortcuts:** Rebind right-click / stylus **Secondary Button** to `Eraser`, `Move` (pan), or `None`, and quick-trigger **Clear Doc** or **Origin `(0,0)`**.
- **PDF Textbook (when a PDF is loaded):** Navigate `< Page X / Y >`.

---

## 3. Keyboard & Pointer Shortcuts

| Input | Action |
| :--- | :--- |
| `Ctrl/Cmd + Z` | Undo |
| `Ctrl/Cmd + Shift + Z` or `Ctrl/Cmd + Y` | Redo |
| Scroll Wheel | Zoom anchored under the pointer |
| Middle-Click Drag | Pan canvas |
| Right-Click / Secondary Stylus Button | Configured Secondary Button (`Eraser`, `Move`, or `None`) |
| Single-Finger Touch (`Touch Drawing` OFF, default) | Drag to pan around pages smoothly without accidental ink |
| Single-Finger Touch (`Touch Drawing` ON) | Draw / operate the active tool |
| Two-Finger Touch (`multi_touch`) | Always pan & pinch-zoom around pages (automatic palm rejection while stylus is active) |
| `Space + Left-Drag` / Middle-Click Drag | Pan canvas on desktop mouse/trackpad |
| Keyboard / Stylus (Linux Wayland, iPadOS, Android) | Native `zwp_tablet_manager_v2` pressure, tilt, hardware eraser tip & barrel shortcut |
