// Project the Rust tree into one frame per selected leaf. Never duplicate a session.
const dividers = new Map();
let dividerDrag;

function workbench(groupOnly = false) {
  end(true);
  const ids = snapshot.panels.filter(p => !p.minimized).map(p => p.id);
  if (ids.length < 2) { toast('请先打开至少两个窗口。'); return; }
  if (!desk.begin_edit()) return;
  const [first, second, third, ...others] = ids;
  for (const id of ids) desk.dock(id, 'center');
  for (const id of ids.slice(1)) desk.join(id, first);
  if (!groupOnly) {
    desk.split(second, first, 'horizontal');
    if (third) desk.split(third, second, 'vertical');
    for (const id of others) desk.join(id, first);
  }
  if (snapshot.active) desk.activate(snapshot.active);
  desk.commit_edit();
  beforeShowDesktop = null;
  render();
  focusActive();
}

function sizePair(split, delta) {
  const { sizes, before, after, span, min, start, path, side } = split;
  const value = clamp(Math.round(start + delta), min, span - min);
  const next = sizes.slice();
  next[before] = value;
  next[after] = span - value;
  if (desk.set_split_sizes(side, JSON.stringify(path), JSON.stringify(next))) render();
}

function finishDivider(cancel) {
  if (!dividerDrag) return;
  const { node, pointer } = dividerDrag;
  dividerDrag = null;
  if (node.hasPointerCapture(pointer)) node.releasePointerCapture(pointer);
  if (cancel) desk.cancel_edit(); else desk.commit_edit();
  render();
}

function divider(key) {
  if (dividers.has(key)) return dividers.get(key);
  const node = el('div', 'divider');
  node.tabIndex = 0;
  node.setAttribute('role', 'separator');
  node.setAttribute('aria-label', '调整分屏大小');
  node.addEventListener('keydown', e => {
    const s = node.split;
    const delta = s.horizontal ? {ArrowLeft:-12, ArrowRight:12} : {ArrowUp:-12, ArrowDown:12};
    if (!delta[e.key] || dividerDrag) return;
    e.preventDefault();
    sizePair(s, delta[e.key]);
  });
  node.addEventListener('pointerdown', e => {
    if (e.button !== 0 || !e.isPrimary || gesture || dividerDrag || !desk.begin_edit()) return;
    e.preventDefault();
    node.focus({preventScroll:true});
    dividerDrag = {node, pointer:e.pointerId, x:e.clientX, y:e.clientY, split:node.split};
    node.setPointerCapture(e.pointerId);
  });
  node.addEventListener('pointermove', e => {
    const drag = dividerDrag;
    if (!drag || drag.pointer !== e.pointerId) return;
    sizePair(drag.split, drag.split.horizontal ? e.clientX - drag.x : e.clientY - drag.y);
  });
  for (const type of ['pointerup', 'pointercancel', 'lostpointercapture']) {
    node.addEventListener(type, e => {
      if (dividerDrag?.pointer === e.pointerId) finishDivider(type !== 'pointerup');
    });
  }
  surface.append(node);
  dividers.set(key, node);
  return node;
}

function projectDocks(slots) {
  const leaves = new Map(), activeDividers = new Set();
  const visible = n => n.kind === 'tabs' ? !!n.selected : n.children.some(visible);
  function visit(n, side, path, rect) {
    if (n.kind === 'tabs') {
      if (n.selected) leaves.set(n.selected, {rect, peers:n.tabs.map(state).filter(p => p && !p.minimized)});
      return;
    }
    const parts = n.children.map((child, index) => ({child, index})).filter(p => visible(p.child));
    if (!parts.length) return;
    const horizontal = n.axis === 'horizontal' && rect[2] >= 550;
    const axis = horizontal ? 0 : 1;
    const gap = 7;
    const extent = Math.max(parts.length, rect[axis+2] - gap*(parts.length-1));
    const min = Math.min(horizontal ? 225 : 85, Math.floor(extent/parts.length));
    const auto = parts.filter(p => !n.sizes[p.index]).length;
    const fixed = parts.reduce((sum,p) => sum+(n.sizes[p.index] || 0), 0);
    const flex = Math.max(min, (extent-fixed)/Math.max(auto,1));
    const sizes = n.sizes.slice();
    const weights = parts.map(p => Math.max(min,n.sizes[p.index] || flex));
    let sum = weights.reduce((a,b) => a+b,0), left = extent;
    parts.forEach(({index}, i) => {
      const size = i === parts.length-1 ? left : clamp(Math.round(weights[i]*left/sum), min, left-(parts.length-i-1)*min);
      sizes[index] = size;
      left -= size; sum -= weights[i];
    });
    let pos = rect[axis];
    parts.forEach(({child,index}, i) => {
      const box = rect.slice(); box[axis] = pos; box[axis+2] = sizes[index];
      visit(child,side,[...path,index],box);
      pos += sizes[index];
      if (i+1 === parts.length || snapshot.maximized) return;
      const key = [side,...path,index].join(':');
      const node = divider(key), after = parts[i+1].index;
      activeDividers.add(key);
      const start = sizes[index], span = start + sizes[after];
      node.split = {side,path,sizes,before:index,after,span,min,start,horizontal};
      node.setAttribute('aria-orientation', horizontal ? 'vertical' : 'horizontal');
      node.setAttribute('aria-valuenow', String(Math.round(100*start/span)));
      const separator = rect.slice();
      separator[axis] = pos; separator[axis+2] = gap;
      geometry(node,separator);
      pos += gap;
    });
  }
  for (const {side,root} of snapshot.regions) visit(root,side,[],slots[side]);
  for (const [key,node] of dividers) {
    if (!activeDividers.has(key)) { node.remove(); dividers.delete(key); }
  }
  return leaves;
}

window.addEventListener('blur', () => finishDivider(true));
window.addEventListener('resize', () => finishDivider(true));
document.addEventListener('keydown', e => {
  if (dividerDrag && e.key === 'Escape') { e.preventDefault(); finishDivider(true); }
});
