const $ = selector => document.querySelector(selector);
const surface = $('#desktop'), popup = $('#popup'), taskbar = $('#tasks');
const el = (tag, cls = '', text) => {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text !== undefined) node.textContent = text;
  return node;
};
const button = (label, cls, action, text) => {
  const node = el('button', cls, text);
  node.type = 'button';
  node.ariaLabel = label;
  if (!text) node.title = label;
  node.addEventListener('click', action);
  return node;
};
function image(key, cls = 'app-icon', alt = '') {
  const node = el('img', cls);
  node.src = resources[key];
  node.draggable = false;
  node.alt = alt;
  return node;
}
const paths = {
  min: 'M4 18h10v2H4z', max: 'M3 4h18v16H3z M3 7h18', close: 'M5 5l14 14M5 19L19 5',
  restore: 'M8 9V3h13v12h-5M8 5h13M3 9h13v12H3zM3 11h13',
  dock: 'M3 4h18v16H3zM14 4v16M17.5 7v10', float: 'M3 16V4h13M8 9h13v11H8z',
  left: 'M21 12H4m7-7-7 7 7 7', right: 'M3 12h17m-7-7 7 7-7 7',
  up: 'M12 21V4m-7 7 7-7 7 7', check: 'M4 12l5 5L20 6',
  zoomIn: 'M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0M16 16l6 6M6 10h8m-4-4v8',
  zoomOut: 'M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0M16 16l6 6M6 10h8',
  fit: 'M3 9V3h6M15 3h6v6M3 15v6h6M15 21h6v-6M6 8h12v8H6z',
  rotate: 'M20 4v6h-6M20 10a8.5 8.5 0 1 0 .2 4',
  save: 'M12 3v13m-5-5 5 5 5-5M4 16v5h16v-5',
  list: 'M3 5h2M3 12h2M3 19h2M9 5h12M9 12h12M9 19h12',
  grid: 'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
  tile: 'M2 4h20v16H2zM12 4v16', cascade: 'M2 13V2h13M6 17V6h13M10 10h12v11H10z',
  reset: 'M4 4v6h6M4 10a8.5 8.5 0 1 1 .1 5',
  info: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0M12 11v6m0-10v.2',
  chevron: 'M6 9l6 6 6-6', desk: 'M2 4h20v13H2zM9 17v3m6-3v3M6 20h12M5 14l5-5 4 4 2-2 3 3',
  grip: 'M5 21 21 5M12 21l9-9M19 21l2-2'
};
function glyph(name, size = 16) {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg'), path = document.createElementNS(ns, 'path');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('width', size); svg.setAttribute('height', size);
  svg.setAttribute('aria-hidden', 'true'); svg.setAttribute('class', 'glyph g-' + name);
  path.setAttribute('d', paths[name]); path.setAttribute('fill', 'none');
  path.setAttribute('stroke', 'currentColor'); path.setAttribute('stroke-width', name === 'close' ? 3.2 : 2.1);
  path.setAttribute('stroke-linejoin', 'round'); path.setAttribute('stroke-linecap', 'round');
  svg.append(path);
  return svg;
}
function iconButton(name, label, action, cls = 'tool', size = 18) {
  const b = button(label, cls, action);
  b.append(glyph(name, size));
  return b;
}
let popupAnchor, noticeTimer;
function toast(message) {
  const node = $('#notice');
  node.textContent = message; node.hidden = false;
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => node.hidden = true, 2600);
}
function dismiss(refocus = false) {
  if (popup.hidden) return;
  popup.hidden = true;
  popupAnchor?.setAttribute('aria-expanded', 'false');
  if (refocus) popupAnchor?.focus({preventScroll: true});
  popupAnchor = null;
  popup.replaceChildren();
}
function showPopup(anchor, cls, populate, point) {
  const repeat = anchor && anchor === popupAnchor;
  dismiss();
  if (repeat) return;
  popupAnchor = anchor;
  anchor?.setAttribute('aria-expanded', 'true');
  popup.className = cls;
  popup.setAttribute('role', cls === 'menu' ? 'menu' : 'group');
  populate(popup);
  popup.hidden = false;
  const r = anchor?.getBoundingClientRect();
  const up = r && r.bottom > surface.clientHeight;
  const left = point ? point[0] : cls === 'launcher' ? 0 : r.left;
  let top = point ? point[1] : up ? surface.clientHeight - popup.offsetHeight : r.bottom;
  if (!point && !up && top + popup.offsetHeight > innerHeight) top = r.top - popup.offsetHeight;
  popup.style.left = Math.max(0, Math.min(left, innerWidth - popup.offsetWidth)) + 'px';
  popup.style.top = Math.max(0, Math.min(top, innerHeight - popup.offsetHeight)) + 'px';
  popup.style.transformOrigin = up ? 'left bottom' : 'left top';
  popup.querySelector('button:enabled')?.focus({preventScroll: true});
}
function menu(anchor, items, point) {
  showPopup(anchor, 'menu', box => {
    for (const item of items) {
      if (!item) { box.append(el('hr')); continue; }
      const row = button(item.label, 'menu-item', () => { dismiss(true); item.action(); });
      row.removeAttribute('title');
      row.setAttribute('role', item.checked === undefined ? 'menuitem' : 'menuitemcheckbox');
      if (item.checked !== undefined) row.setAttribute('aria-checked', !!item.checked);
      const icon = el('span', 'item-icon');
      if (item.checked || item.icon) icon.append(glyph(item.checked ? 'check' : item.icon, 15));
      row.append(icon, el('span', '', item.label), el('span', 'shortcut-key', item.shortcut || ''));
      row.disabled = !!item.disabled;
      box.append(row);
    }
  }, point);
}
document.addEventListener('pointerdown', e => {
  if (!popup.contains(e.target) && !popupAnchor?.contains(e.target)) dismiss();
}, true);
document.addEventListener('keydown', e => {
  if (popup.hidden) return;
  if (e.key === 'Escape') { e.preventDefault(); dismiss(true); return; }
  if (e.key === 'Tab') { dismiss(true); return; }
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) return;
  const rows = [...popup.querySelectorAll('button:enabled')];
  if (!rows.length) return;
  e.preventDefault();
  const ix = rows.indexOf(document.activeElement);
  const next = e.key === 'Home' ? 0 : e.key === 'End' ? rows.length - 1 : (ix + (e.key === 'ArrowUp' ? -1 : 1) + rows.length) % rows.length;
  rows[next].focus();
});
popup.addEventListener('pointermove', event => {
  if (event.pointerType === 'mouse') event.target.closest('button:enabled')?.focus({preventScroll:true});
});
function download(href, name) {
  const a = el('a'); a.href = href; a.download = name;
  document.body.append(a); a.click(); a.remove();
}
const temporary = new Map();
const storage = {
  read(key) {
    if (temporary.has(key)) return temporary.get(key);
    try { return localStorage.getItem('meadow-v1:' + key); } catch { return null; }
  },
  write(key, value) {
    try { localStorage.setItem('meadow-v1:' + key, value); temporary.delete(key); return true; }
    catch { temporary.set(key, value); return false; }
  }
};
