import init, { Desk } from './engine.js';

let ready;

/** Initialize the shared WASM module once, with independent state for each surface. */
export async function createWorkspace(module) {
  ready ??= init(module === undefined ? undefined : { module_or_path: module })
    .catch(error => { ready = undefined; throw error; });
  await ready;
  const desk = new Desk();
  const listeners = new Set();
  let disposed = false;
  let depth = 0;
  function check() {
    if (disposed) throw new Error('Workspace has been disposed');
  }
  function read() {
    check();
    return JSON.parse(desk.snapshot());
  }
  function update(operation) {
    check();
    depth++;
    try {
      return operation(desk);
    } finally {
      if (--depth === 0 && listeners.size) {
        const snapshot = read();
        for (const listener of [...listeners]) listener(snapshot);
      }
    }
  }
  return {
    read,
    update,
    subscribe(listener) {
      check();
      listeners.add(listener);
      return () => { listeners.delete(listener); };
    },
    save() { check(); return desk.save(); },
    reconcile(saved) {
      const report = update(engine => engine.reconcile(saved));
      return report === undefined ? null : JSON.parse(report);
    },
    setPolicy(id, { close = 'allow', deny = [] }) {
      return update(engine => engine.set_policy(id, close, JSON.stringify(deny)));
    },
    preview(x, y, width, height, threshold) {
      check();
      return JSON.parse(desk.snap_preview(x, y, width, height, threshold));
    },
    dispose() {
      if (!disposed) {
        disposed = true;
        listeners.clear();
        desk.free();
      }
    },
  };
}
