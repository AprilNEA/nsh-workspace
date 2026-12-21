# nsh-workspace

[![CI](https://github.com/AprilNEA/nsh-workspace/actions/workflows/ci.yml/badge.svg)](https://github.com/AprilNEA/nsh-workspace/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/nsh-workspace.svg)](https://crates.io/crates/nsh-workspace)
[![docs.rs](https://docs.rs/nsh-workspace/badge.svg)](https://docs.rs/nsh-workspace/)

Dock, float and minimize panels inside one [Native Shell](https://nsh.dev/) surface. Moving a panel changes its placement, not the session that holds its draft or selection.

Use [nsh-workspace](crates/nsh-workspace) for both modes, or pick only the crate you need. Requires Rust 1.97 or later.

```sh
cargo add nsh-workspace
```

| Crate | Responsibility |
| --- | --- |
| [nsh-panel](crates/nsh-panel) | Stable panel IDs and typed sessions |
| [nsh-layout](crates/nsh-layout) | Placement, activation order, minimization and versioned snapshots |
| [nsh-dock](crates/nsh-dock) | Tab groups, selection, reordering and the NSH `DockArea` bridge |
| [nsh-float](crates/nsh-float) | Floating frames, drag handles, resizing, stacking and viewport constraints |
| [nsh-workspace](crates/nsh-workspace) | One API for both hosts and the sessions they share |

The default `nsh` feature on the three UI crates adds unstyled adapters. Disable default features for pure Rust. Enable `serde` on `nsh-layout` or `nsh-workspace` to save positions and order without serializing application data.

## Try it from this checkout

Build the [offline desktop demo](examples/desktop) with `python3 examples/desktop/build.py`, then open `target/meadow/NSH-Desktop.html` in a browser.

```sh
cargo run -p nsh-workspace --example round_trip
cargo test -p nsh-workspace --test nsh
```

The [console example](crates/nsh-workspace/examples/round_trip.rs) exercises the data model. The [engine tests](crates/nsh-workspace/tests/nsh.rs) use an [NSH input and drag handle](crates/nsh-workspace/tests/support/mod.rs) to check text and position across host changes. Neither command opens an OS window.

## Scope

Floating windows share one application surface, including inside a browser tab. No popup or native child window is required. The portable dock model has one tab group per region. It rejects native edits it cannot represent, such as nested splits, instead of losing information. The application owns presentation, taskbar controls, storage and view-specific focus policy.

## Verify

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --no-default-features
cargo test --workspace --all-features
cargo check --workspace --all-features --target wasm32-unknown-unknown
```

## Releases

The five crates share one stable version. Update `workspace.package.version` and the four local dependency versions in `Cargo.toml`, refresh both `Cargo.lock` files (root and `examples/desktop/engine`), and commit to `master`.

Run [Release](https://github.com/AprilNEA/nsh-workspace/actions/workflows/release.yml) manually for a dry run. To publish, push a new `vX.Y.Z` tag matching that commit's version. After CI and a dry run pass, the `crates-io` environment uses [Trusted Publishing](https://crates.io/docs/trusted-publishing) to publish in dependency order. If interrupted, re-run the original tag workflow to resume without re-uploading published versions.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
