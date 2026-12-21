# Meadow desktop

An offline, Simplified Chinese desktop example for the five portable workspace crates. Drag the window titles, resize from the bottom-right corner, or move two windows to the same edge to make a tab group. Write a note first: the text and editor survive every change of host.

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
- In **我的图片**, double-click a thumbnail to open it. Use the viewer controls to browse, zoom, rotate or change the wallpaper. Use **开始 → 重置布局** to return to the initial arrangement.
- **保存布局** and **恢复布局** work with the same set of open panels. Restoring a layout never rolls back the draft. The example starts with the default arrangement on reload.

The live draft belongs to the Rust panel session. The host writes a separate draft backup, wallpaper choice and explicitly saved layout to browser-local storage when available. Storage for `file:` pages depends on browser settings and file location. Use **文件 → 下载为文本** to keep a separate copy of an important note.

## Boundaries and tests

The private `engine/` package is outside the root Cargo workspace. It uses `nsh-workspace` with default features disabled and `serde` enabled. The real Rust model owns sessions, activation, dock selection, floating bounds and layout serialization. DOM and CSS implement the XP-style shell, taskbar and app controls, not the optional NSH `DockArea` renderer. Each open app keeps its DOM subtree until closed. The desktop is confined to one browser tab and does not access system files or change the operating system wallpaper.

```sh
cargo test --locked --manifest-path examples/desktop/engine/Cargo.toml
cargo clippy --locked --manifest-path examples/desktop/engine/Cargo.toml --all-targets -- -D warnings
node examples/desktop/test.cjs
```

The optional browser test requires `playwright` with Chromium available to Node. It opens the actual bundle with networking disabled and writes screenshots to `target/desktop-preview/`. An optional first argument selects another copy of the HTML file.
