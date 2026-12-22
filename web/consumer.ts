// Compile against the built package, not the source declaration in this directory.
import { createWorkspace, type DockNode, type Snapshot } from '../target/web/index.js';

function selected(node: DockNode): string[] {
  if (node.kind === 'split') return node.children.flatMap(selected);
  return node.selected ? [node.selected] : [];
}

export async function setup(render: (state: Snapshot, panels: string[]) => void) {
  const surface = await createWorkspace();
  const stop = surface.subscribe(state => render(state, state.regions.flatMap(r => selected(r.root))));
  const success: boolean = surface.update(desk => {
    desk.open('resources', 0, 0, 250, 400);
    desk.open('logs', 0, 0, 320, 220);
    desk.dock('resources', 'center');
    // @ts-expect-error 'top' means maximize, never a portable dock side
    if (false) desk.dock('logs', 'top');
    return desk.split('logs', 'resources', 'vertical');
  });
  if (success) surface.setPolicy('logs', { close: 'confirm', deny: ['float'] });
  return () => { stop(); surface.dispose(); };
}
