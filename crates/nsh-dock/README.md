# nsh-dock

Dock panels and reorder tabs without changing their stable IDs or live sessions. Regions can contain nested horizontal and vertical split trees with independently selected tab groups. The default `nsh` feature bridges this model to Native Shell's existing `DockArea`. Disable default features for pure Rust.

```rust
use nsh_dock::{DockSide, Layout, PanelId, Placement, dock, reorder, selected, tabs};

let mut layout = Layout::new();
let files = PanelId::new("files")?;
let search = PanelId::new("search")?;
layout.insert(files.clone(), Placement::Docked(DockSide::Center))?;
layout.insert(search.clone(), Placement::Docked(DockSide::Left))?;
dock(&mut layout, &files, DockSide::Left)?;
reorder(&mut layout, &search, Some(&files))?;
assert_eq!(tabs(&layout, DockSide::Left).next(), Some(&search));
assert_eq!(selected(&layout, DockSide::Left), Some(&files));
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Groups and overflow

`dock` restores and selects a panel. `tabs` and `selected` retain the original region-wide APIs: they aggregate visible members across the region. Use `group_tabs(layout, anchor)` and `selected_in_group(layout, anchor)` for a particular tree group. The anchor may be minimized. Selection follows reverse visible MRU order, independently of tab order. `select` activates only visible docked members; it never restores a minimized panel.

`reorder` moves a visible tab before a visible peer in the same actual tree group; pass `None` to move it after the group's last visible member. It rejects a peer in another split group even within the same region. Reordering does not activate or restore members. Hidden peers keep their group slots, and unrelated panels keep their global order slots. The operation is atomic, including layout-policy rejection.

`tab_page(layout, anchor, page, capacity)` returns an exact zero-based overflow page. Out-of-range pages clamp to the last page. `tab_window(layout, anchor, start, capacity)` returns a sliding window, clamping its start and shifting it only as needed to keep selection visible. Both return `TabWindow` with stable panel references, total count, start, selected key and overflow counts; neither changes the layout. Zero capacity yields an empty view. Saturating arithmetic handles extreme page/offset requests without panics. Applications own tab widths, scroll controls, overflow menus, accessibility and styling.

## Native Shell

Use `dock_area_layout` to project visible portable trees into NSH 0.10.1's `DockAreaLayout`. Supply panel renderers, tab titles and styling on NSH's `DockArea`. Keys are stable application IDs, not titles, indices or NSH container IDs. A tabs-only center receives NSH's required horizontal split wrapper; an empty center is an empty split. Nested splits, axes, constrained child sizes and edge region size/open/collapsible options are projected.

**Minimized and floating panels are excluded from the native tree.** A minimized key never becomes a tab, leaf or control. Hidden-only branches disappear only from the projection: the original complete tree still owns their membership, position and sizes. Surviving visible children retain their corresponding split sizes. Selection is the group's most recently activated visible member.

Pass complete visible proposals to `apply_dock_area_layout`. The input must contain exactly every current visible docked key, once each. Minimized, floating and unknown keys, duplicates, omissions, empty groups, empty nested splits and invalid selection indices are rejected atomically. Only the root empty center split is accepted as an empty region. Split size arrays must match children exactly; `None` is automatic sizing and `Some` must be positive and finite. Native fractional points round to the nearest integer logical point, half up; values rounding to zero or outside `u32` are errors. Raw tree depth is bounded before recursive conversion. Validate proposals before calling NSH normalization: normalization repairs malformed data and can discard duplicate keys.

Nested splits, constrained sizes, tab reordering, cross-region visible moves and edge options are supported. Before a complete model replacement, visible proposals are merged with the old hidden tree. Unchanged and selection-only normalized round trips preserve the original full tree, hidden branches and all ordering slots. Reordering a mixed group preserves its hidden members' slots. Floating frames and minimized placements remain intact. An unchanged proposal preserves activation history. Changed visible selections are applied in center/left/right/bottom depth-first order; the last changed group becomes globally active.

### Conservative hidden-tree merge

A region containing a wholly hidden leaf must retain the same normalized visible topology and split sizes; visible tab reordering, selection and region options remain editable. Ambiguous topology/size changes in that region are rejected with `UnsupportedStructure`, rather than guessing where an invisible branch should move. Other regions remain independently editable. A completely hidden region retains its complete tree and stored options when absent from the proposal; adding visible content into it through a native proposal is conservatively rejected. Explicit `Layout` operations can perform such changes with full-tree knowledge.

Mixed groups without wholly hidden leaves support visible restructuring when all of each old mixed group's visible peers remain together in the same region. Hidden peers are merged into that group at their retained slots. Splitting those visible peers apart or moving their entire group to another region is rejected, preserving minimized placement. Model-level operations are the explicit alternative. No unsupported merge silently drops, moves, restores or activates hidden panels.

NSH has no center-region metadata field, so center options are retained. Omitted edge regions retain their stored options for later reuse. Native normalization may collapse equivalent split wrappers, flatten same-axis nesting or clamp dock sizes to its own minimum; unchanged normalized proposals restore the original portable structure. Native lengths are `f32`, so very large portable integer sizes can lose precision on projection; values beyond `u32::MAX` on import are rejected rather than saturated.

`ReorderError` and `DockAreaChangeError` retain their original variants and implement `From<LayoutError>` for policy integration. The old unsupported-shape/region variants now describe malformed structures/options or ambiguous hidden merges, not a blanket rejection of supported nested trees or custom region state.

The portable layout requires at least two children per split. The adapter removes an unconstrained singleton center wrapper around tabs (including after native groups are joined). A constrained singleton split is rejected through `DockAreaChangeError::Layout` instead of silently discarding its size. Non-center singleton splits and other noncanonical singleton proposals must be normalized by the caller only when that normalization is intentional; malformed raw data is never automatically repaired.
