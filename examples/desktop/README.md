# Meadow desktop

An offline, Simplified Chinese desktop example for the five portable workspace crates. Drag the window titles, resize from any edge or corner, or move two windows to the same edge to make a tab group. Write a note first: the text and editor survive every change of host.

## Build

Install a Rust toolchain that supports edition 2024, Python 3 and the matching `wasm-bindgen` CLI. From the repository root:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.127 --locked
python3 examples/desktop/build.py
```

Open `target/meadow/NSH-Desktop.html` directly in a modern browser with WebAssembly enabled. The file includes the engine, scripts, icons and pictures. No server, session, external fonts or network connection is required to run it. After editing only the browser code or assets, rebuild with `python3 examples/desktop/build.py --bundle-only`. The template `shell.html` is not the finished demo.

## Try it

- Click a shortcut or choose an app from **开始**. Click the active task to minimize it and click again to restore it.
- Drag to the left, right or bottom edge to dock. Drag a docked title away to float it. Drag to the top or double-click a title to maximize. Press Escape to cancel a drag.
- Focus a title and press an arrow key to move, Shift+arrow to resize, or Enter for the window menu. The title-bar icon opens the same menu.
- The window menu offers **置顶浮窗** for floating windows. Each resize edge also accepts arrow keys. Ctrl+F6 switches windows; Ctrl+Shift+F6 switches in reverse and restores the window's remembered focus.
- Ctrl+Z undoes a layout operation; Ctrl+Shift+Z or Ctrl+Y redoes it. The arrangement menu exposes the same commands. A drag or resize is one undo step; Escape, pointer cancellation, loss of capture or browser blur cancels it. Desktop shortcuts do not intercept text inputs, editable content or IME composition.
- In **我的图片**, double-click a thumbnail to open it. Use the viewer controls to browse, zoom, rotate or change the wallpaper. Use **开始 → 重置布局** to return to the initial arrangement.
- **工作台分屏** divides the visible apps into nested groups. Drag a divider or focus it and use the arrow keys. **合并为标签** joins the views without closing apps. Saving and reloading preserves the split sizes.
- **并排停靠** keeps its original left/right dock-group behavior. **层叠窗口**, **按列排列** and **按行排列** arrange visible panels as floating windows through the engine.
- **保存布局** and **恢复布局** merge saved positions into the current open panels: newly opened panels remain, closed panels are not reopened, and drafts are not rolled back. The example starts with the default arrangement on reload; choose **恢复布局** to apply an explicitly saved layout.

The live draft belongs to the Rust panel session. The host writes a separate draft backup, wallpaper choice and explicitly saved layout to browser-local storage when available. Storage for `file:` pages depends on browser settings and file location. Use **文件 → 下载为文本** to keep a separate copy of an important note.

## Boundaries and tests

The private `engine/` package is outside the root Cargo workspace. It uses `nsh-workspace` with default features disabled and `serde` enabled. The real Rust model owns sessions, activation, dock selection, floating bounds and layout serialization. DOM and CSS implement the XP-style shell, taskbar and app controls, not the optional NSH `DockArea` renderer. Each open app keeps its DOM subtree until closed. The desktop is confined to one browser tab and does not access system files or change the operating system wallpaper.

The host requires synchronous Desk methods `maximize`, `unmaximize`, `pin`, `refit`, `arrange`, `minimize_all`, `cycle`, `undo`, `redo`, `begin_edit`, `cancel_edit`, `commit_edit`, `merge` and `resize_edge`. Snapshot JSON must include top-level `maximized` (the active, visible full-workspace overlay ID or null), plus per-panel `maximized`, `topmost` and `lastRect`. Maximization does not replace the underlying `side` or `rect`; `center` remains a dock region, not a synonym for maximize. Saving and merging must preserve these engine-owned fields. `refit` must constrain floating bounds without restoring minimized panels, changing activation or disturbing dock selection.

The 0.1 desktop stored floating frames separately in `poses` and used the center region for maximized windows. The desktop imports those hints in one undoable operation. The old file did not record the dock side before zooming, so those windows restore to the last known floating frame or the app default. This convention is specific to the old desktop, not to generic v1 layouts. New saves use only the engine layout. Undo/redo are layout-only; the engine must not resurrect closed sessions or remove newly opened sessions. The host keeps live DOM ownership separate from layout history.

```sh
cargo test --locked --manifest-path examples/desktop/engine/Cargo.toml
cargo clippy --locked --manifest-path examples/desktop/engine/Cargo.toml --all-targets -- -D warnings
node --check examples/desktop/desktop.js
node --check examples/desktop/test.cjs
node examples/desktop/test.cjs
```

The optional browser test requires `playwright` with Chromium available to Node. Rebuild with the matching new engine before running it. It opens the actual bundle with networking disabled and writes screenshots to `target/desktop-preview/`. An optional first argument selects another copy of the HTML file. In addition to the existing flows, regression coverage includes right dock → maximize → save → reload → load → unmaximize, changed panel membership, refit activation, focus return, editable/IME shortcut guards, grouped history, eight resize directions, pointer cancellation, pinning and narrow-viewport restoration. Browser execution and visual verification remain separate from JavaScript syntax checks.
