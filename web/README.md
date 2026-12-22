# nsh-workspace for the web

Run `python3 examples/desktop/build.py` from the repository with the `wasm32-unknown-unknown` target and `wasm-bindgen-cli 0.2.127`. Copy **the contents of `target/web/`**, not the source directory, into a static assets directory. Serve `.wasm` as `application/wasm`. No framework, registry package, popup, server-side session or CDN is required. For `file://`, use the bundled desktop example instead.

```js
import { createWorkspace } from './index.js';

const workspace = await createWorkspace();
const stop = workspace.subscribe(state => console.log(state.regions));
workspace.update(desk => {
  desk.open('editor', 20, 20, 600, 400);
  desk.open('logs', 40, 40, 480, 180);
  desk.dock('editor', 'center');
  desk.split('logs', 'editor', 'vertical');
});
const saved = workspace.save();
workspace.update(desk => desk.maximize('logs'));
const changes = workspace.reconcile(saved); // null on rejection, otherwise {ignored, added}
stop();
workspace.dispose();
```

Each call creates one independent workspace. `createWorkspace(bytes)` also accepts WASM bytes at first initialization. `read()` returns a detached view model. Render the active `maximized` ID instead of mounting it twice. Otherwise walk each region's `root`, rendering the `selected` ID per leaf, then paint `windows` in order. Tab lists retain minimized slots; filter using `panels`. Bounds are `[x, y, width, height]` in integer logical points. Supply positive dimensions within unsigned 32-bit range and signed 32-bit coordinates.

`update` borrows the engine for a **synchronous** callback and emits once at its end, including for no-ops. Do not retain or free the handle, await inside it, or issue updates from render listeners. Use `begin_edit`, `commit_edit` and `cancel_edit` for pointer previews, not for application state. Call `end_cycle` on switcher key release. Focus tokens identify controls; the host handles actual focus and IME. Policy, history, focus and text are excluded from `save()`. Legacy scalar commands ignore invalid requests; inspect the projection or use the boolean commands where available. `load` is strict, `reconcile` preserves live additions and drops obsolete IDs.

The same Rust bridge drives the offline desktop. The view model is not a durable wire format. Only persist `save()` and keep business data in your application, keyed by stable panel ID.
