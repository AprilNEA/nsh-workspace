# Workspace development

- `nsh-panel` owns stable panel keys and live sessions. `nsh-layout` owns placement, activation order and snapshots. Neither depends on a renderer. Snapshots must never contain application state.
- `nsh-dock` and `nsh-float` depend on `nsh-layout`, not each other. Keep NSH adapters behind the `nsh` feature and defer styling to the application. Reuse NSH DockArea for docked panels.
- `nsh-workspace` composes the two modes. Always preserve the key and the live session across a change in placement. Never create a second copy of a panel's state to show it in another host.
- Keep documentation and code in English. Put each crate's tests in its `tests/` directory and document public items. Use `cargo fmt --all -- --check`, Clippy with `-D warnings`, workspace tests with all and no default features, and `cargo check --workspace --all-features --target wasm32-unknown-unknown`.
- Keep commits human-authored without tool attribution. Do not commit, push or publish without explicit authorization.
