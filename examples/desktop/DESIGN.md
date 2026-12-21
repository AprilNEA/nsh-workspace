# Meadow desktop

A small browser host for the portable Rust APIs, not a web port of the NSH renderer. One screen is the desktop: no marketing header, tutorial overlay or browser mockup. The sample files form a local photo trip. The sky, saturated blue title bars, cream controls, compact bitmap-like icons and green launcher borrow the visual language of early 2000s desktops. Use only the original bundled photos and icons. The Chinese interface uses the system CJK typeface at 13–15px and monospace for the draft. This demo is deliberately a fixed light theme; the browser's dark setting must not invert classic controls.

## Surfaces and input

The desktop owns one usable rectangle above the taskbar. Apps keep one DOM subtree per open session. The browser interprets pointer events, keys and edge hit tests; the WASM instance owns membership, text, placement, activation order, selection, bounds and constraints. The shell decides how much space a region gets. A multi-panel region shows its selected tab only. The native NSH adapters remain separate and unmodified. A compact browser keeps window controls and task buttons reachable, with reduced toolbar labels and larger coarse-pointer targets. Scope: desktop web, not system windows, TUI or a mobile OS shell.

## Motion inventory

| Change | Feedback | Reduced motion |
| --- | --- | --- |
| Grab and resize | Direct coordinates from the initial rectangle, no easing or inertia. Mouse threshold 3px; touch 9px. | Same direct tracking |
| Edge docking | Preview fades in; commit on release. Escape cancels. | Same, no movement |
| Raise / choose a tab | Instant frame, selected task and stacking change. | Same |
| Minimize / restore | Hide and reveal the same session; task remains. | Same |
| Launcher and menus | Short opacity and 3px entrance from the anchor. Escape and outside press dismiss. | Opacity only |
| Hover / press | Lighten, then inset a bevel. | Same |
| Wallpaper and image | Immediate change to the selected local file. | Same |

Keep visible keyboard focus. Title-bar commands are available in the window menu; arrow keys on the title can also move a window, Shift+arrows resize it. A single click launches a shortcut. The Start menu offers a reset without erasing note contents. There are no external network calls, account operations, or filesystem access beyond downloads requested by the user.
