# nsh-workspace

[![CI](https://github.com/AprilNEA/nsh-workspace/actions/workflows/ci.yml/badge.svg)](https://github.com/AprilNEA/nsh-workspace/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/nsh-workspace.svg)](https://crates.io/crates/nsh-workspace)
[![docs.rs](https://docs.rs/nsh-workspace/badge.svg)](https://docs.rs/nsh-workspace/)

Build a dockable workspace in Rust. Split a tab group, detach an editor, maximize it, or undo a layout change without copying its session or losing a draft. One model drives [Native Shell](https://nsh.dev/), a custom renderer, or a browser tab.

[API reference](https://docs.rs/nsh-workspace/latest/nsh_workspace/) · [Latest release](https://github.com/AprilNEA/nsh-workspace/releases/latest) · [Changelog](CHANGELOG.md) · [Offline desktop](examples/desktop) · [Web integration](web)

```sh
cargo add nsh-workspace
```

Use [nsh-workspace](crates/nsh-workspace) for the integrated API or depend on individual crates. Requires Rust 1.97 or later. The default `nsh` adapters are unstyled. Disable default features for pure Rust; enable `serde` for layout persistence.

| Crate | Responsibility | Links |
| --- | --- | --- |
| [nsh-panel](crates/nsh-panel) | Stable keys, live sessions and operation policies | [docs.rs](https://docs.rs/nsh-panel/latest/nsh_panel/) · [crates.io](https://crates.io/crates/nsh-panel) |
| [nsh-layout](crates/nsh-layout) | Split trees, activation, window state and validated snapshots | [docs.rs](https://docs.rs/nsh-layout/latest/nsh_layout/) · [crates.io](https://crates.io/crates/nsh-layout) |
| [nsh-dock](crates/nsh-dock) | Group selection, tab overflow and native `DockArea` edits | [docs.rs](https://docs.rs/nsh-dock/latest/nsh_dock/) · [crates.io](https://crates.io/crates/nsh-dock) |
| [nsh-float](crates/nsh-float) | Drag, eight-way resize, snap previews and window arrangement | [docs.rs](https://docs.rs/nsh-float/latest/nsh_float/) · [crates.io](https://crates.io/crates/nsh-float) |
| [nsh-workspace](crates/nsh-workspace) | Policy enforcement, keyboard navigation, presets, recovery and undo | [docs.rs](https://docs.rs/nsh-workspace/latest/nsh_workspace/) · [crates.io](https://crates.io/crates/nsh-workspace) |

## Try it from this checkout

```sh
cargo run -p nsh-workspace --no-default-features --example workbench
cargo test -p nsh-workspace --test nsh
python3 examples/desktop/build.py
node web/smoke.mjs
```

The [workbench](crates/nsh-workspace/examples/workbench.rs) combines a resource selection, editor, metrics and logs. The [NSH engine tests](crates/nsh-workspace/tests/nsh.rs) exercise real controls without opening an OS window. The [offline desktop](examples/desktop) builds `target/meadow/NSH-Desktop.html` and a separate [ES module with TypeScript declarations](web) in `target/web/`.

## Upgrading from 0.1

Keep using stable `PanelId` values. Version 1 snapshots are read as one tab group per populated region; new saves use version 2. Older readers cannot read the new format. Register live sessions before restoring. `restore_layout` remains strict; `restore_with` can keep newly added panels and report obsolete ones. Invalid structures and prohibited changes are rejected, never partially applied. Persist `layout()` only, not the application session or transient view model.

Window placement is local to one application surface. Maximization preserves the underlying slot; it is not center docking. The host owns styling, storage, confirmation prompts, actual keyboard bindings and focus/IME handling. Named layouts share the same sessions; they are not independent application instances.

## Verify

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --no-default-features
cargo test --workspace --all-features
cargo check --workspace --all-features --target wasm32-unknown-unknown
```

## Releases

The five crates share one version. See the [changelog](CHANGELOG.md) for migration notes or browse [GitHub Releases](https://github.com/AprilNEA/nsh-workspace/releases).

### Publishing (maintainers)

Update the changelog, `workspace.package.version` and the four local dependency versions in `Cargo.toml`. Refresh both `Cargo.lock` files (root and `examples/desktop/engine`) and commit to `master`.

Run [Release](https://github.com/AprilNEA/nsh-workspace/actions/workflows/release.yml) manually for a dry run. To publish, push a new `vX.Y.Z` tag matching that commit's version. After CI and a dry run pass, the `crates-io` environment uses [Trusted Publishing](https://crates.io/docs/trusted-publishing) to publish in dependency order. If interrupted, re-run the original tag workflow to resume without re-uploading published versions.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
