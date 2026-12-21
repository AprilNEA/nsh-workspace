wasm_bindgen.initSync({module:binary});
const desk = new wasm_bindgen.Desk();
const apps = {
  pc: ['我的电脑', 360, 248], photos:['我的图片', 340, 255], notes:['记事本', 255, 155],
  display:['图片查看器', 280, 195], calc:['计算器', 277, 302], help:['关于工作区', 300, 246]
};
const shortcutIds = ['pc','photos','notes','display','calc'];
const info = id => apps[id][0];
const icon = id => image(id === 'help' ? 'pc' : id);
const frames = new Map();
let snapshot = JSON.parse(desk.snapshot()), gesture, beforeShowDesktop;
const sideLabels = {left:'停靠到左侧',right:'停靠到右侧',bottom:'停靠到底部',center:'最大化'};
const width = () => surface.clientWidth, height = () => surface.clientHeight;
const state = id => snapshot.panels.find(p => p.id === id);
const initialNote = '海边旅行清单\n\n1. 查好去灯塔的路线\n2. 带上相机和两卷胶片\n3. 给家里寄张明信片';
const clamp = (v, min, max) => Math.min(max, Math.max(min, v));
const geometry = (node, [x,y,w,h]) => {
  node.style.transform = `translate(${x}px,${y}px)`;
  node.style.width = w + 'px'; node.style.height = h + 'px';
};
function initialRect(id) {
  const W=width(), H=height(), mobile=W<690;
  const wide = clamp(W*.455, W>=1000?532:490, 732);
  const folderY = clamp(H*.17-78,22,105);
  // Leave the entire row of thumbnail captions above the foreground viewer.
  const viewerY = Math.max(H*.403,folderY+270);
  const photo = Math.min(clamp(W*.425,440,725),Math.max(355,(H-viewerY-108)*16/9));
  const note = clamp(W*.255,305,436);
  const boxes = {
    photos:[W*.118, folderY, wide, clamp(H*.44,338,390)],
    notes:[W*.94-note,folderY+54,note,clamp(H*.32,257,320)],
    display:[(W-photo)*.59,viewerY,photo,photo*.5625+84],
    calc:[W*.62, H*.32, 302,341], pc:[W*.18,H*.18,494,334], help:[(W-410)/2,(H-317)/2,410,317]
  };
  let [x,y,w,h] = boxes[id];
  if (mobile) {
    w=Math.min(W-14,id==='calc'?304:474); x=(W-w)/2;
    h = id==='display' ? w*.5625+103 : Math.max(h,300);
    y = id==='display' ? Math.min(H-h-12, Math.max(H*.42,410)) : id==='notes' ? H*.17 : H*.07;
  }
  w=clamp(w,1,W); h=clamp(h,1,H);
  return [clamp(x,0,W-w),clamp(y,0,H-h),w,h].map(Math.round);
}
function regions(extra) {
  const W=width(),H=height();
  const used = s => snapshot.selected[s] || extra===s;
  const both = used('left') && used('right');
  const sideWidth = both ? Math.floor(W/2) : Math.min(W,Math.max(325,Math.round(W*.435)));
  const bottomHeight = Math.min(H,Math.max(224,Math.floor(H*.42)));
  const sideHeight = used('bottom') && H>480 ? H-bottomHeight : H;
  if (W<610 && both) {
    const split=Math.floor(sideHeight/2);
    return {left:[0,0,W,split],right:[0,split,W,sideHeight-split],bottom:[0,H-bottomHeight,W,bottomHeight],center:[0,0,W,H]};
  }
  return {left:[0,0,sideWidth,sideHeight],right:[W-sideWidth,0,both?W-sideWidth:sideWidth,sideHeight],bottom:[0,H-bottomHeight,W,bottomHeight],center:[0,0,W,H]};
}
function render() {
  snapshot=JSON.parse(desk.snapshot());
  const slots=regions();
  for (const p of snapshot.panels) {
    const f=frames.get(p.id), {node,task}=f;
    const active=snapshot.active===p.id;
    node.hidden=p.minimized || !!(p.side && snapshot.selected[p.side]!==p.id);
    node.classList.toggle('active',active);
    task.setAttribute('aria-pressed',active);
    task.classList.toggle('minimized',p.minimized);
    if (node.hidden) continue;
    const mode=p.side==='center'?'full':p.side?'dock':'float';
    node.dataset.mode=mode; node.dataset.side=p.side || '';
    node.style.zIndex=active?100:p.side?1:10+snapshot.windows.indexOf(p.id);
    const rect=p.side?slots[p.side]:p.rect;
    f.rect=rect;
    geometry(node,rect);
    f.grip.hidden=!!p.side;
    const peers=p.side && p.side!=='center' ? snapshot.panels.filter(q=>!q.minimized && q.side===p.side):[];
    const tabKey=peers.map(t=>t.id).join(',');
    if (tabKey!==f.tabKey) {
      f.tabs.replaceChildren(); f.tabKey=tabKey;
      if (peers.length>1) for (const q of peers) {
        const tab=button(info(q.id),'tab',()=>{activate(q.id); frames.get(q.id).handle.focus();});
        tab.setAttribute('role','tab'); tab.setAttribute('aria-selected',q.id===p.id);
        tab.append(icon(q.id),el('span','',info(q.id))); f.tabs.append(tab);
      }
      f.tabs.hidden=peers.length<2;
    }
    if (mode!==f.mode) {
      f.mode=mode;
      for (const [control, symbol, label] of [[f.dock,mode==='dock'?'float':'dock',mode==='dock'?'取消停靠':'停靠窗口'],[f.max,mode==='full'?'restore':'max',mode==='full'?'还原大小':'最大化']]) {
        control.title=control.ariaLabel=label; control.replaceChildren(glyph(symbol,16));
      }
    }
  }
}
function activate(id) {
  const p=state(id);
  if (!p) return;
  if (p.minimized) {
    desk.restore(id);
    if (p.rect) put(id,p.rect);
  }
  desk.activate(id); render();
}
function moveTo(id, side) {
  const f=frames.get(id), p=state(id);
  if (p.rect) f.last=p.rect.slice();
  if (side) desk.dock(id,side); else put(id,f.last);
  render();
}
function put(id, [x,y,w,h]) {
  desk.drag(id, x,y,w,h,0,0,width(),height());
}
function toggleMax(id) {
  const f=frames.get(id), p=state(id);
  if (p.side==='center') moveTo(id,f.beforeMax || null);
  else { f.beforeMax=p.side; moveTo(id,'center'); }
}
function minimize(id) { desk.minimize(id); render(); }
function closeWindow(id) {
  if (id==='notes') storage.write('draft',desk.text(id));
  const f=frames.get(id);
  f.onClose?.(); f.node.remove(); f.task.remove(); frames.delete(id);
  desk.close(id); render();
}
function placementItems(id) {
  return [
    {label:'浮动窗口',icon:'float',checked:!state(id).side,action:()=>moveTo(id,null)},
    ...['left','right','bottom'].map(side=>({label:sideLabels[side],checked:state(id).side===side,action:()=>moveTo(id,side)}))
  ];
}
function systemMenu(id, anchor, point) {
  menu(anchor,[...placementItems(id),null,
    {label:'最小化',action:()=>minimize(id),icon:'min'},
    {label:state(id).side==='center'?'还原大小':'最大化',action:()=>toggleMax(id),icon:'max'},null,
    {label:'关闭',action:()=>closeWindow(id),icon:'close'}],point);
}
function create(id) {
  const box=initialRect(id), name=info(id);
  desk.open(id,...box);
  if (id==='notes') desk.edit(id,storage.read('draft') ?? initialNote);
  const node=el('section','window'), cap=el('header','caption'), tabs=el('nav','tabs'), pane=el('div','pane');
  node.dataset.id=id; node.setAttribute('aria-label',name);
  tabs.hidden=true; tabs.setAttribute('role','tablist'); tabs.ariaLabel='停靠的窗口';
  const badge=button('窗口菜单','badge',()=>systemMenu(id,badge)); badge.append(icon(id));
  const handle=el('div','handle'), label=el('span','',name);
  handle.append(label); handle.tabIndex=0; handle.setAttribute('role','button');
  handle.title='拖到边缘停靠 · 双击最大化 · 方向键移动';
  const action=(key, title, fn)=>{
    const c=iconButton(key,title,fn,'cap-action',16); c.dataset.action=key; return c;
  };
  const dock=action('dock','停靠窗口',()=>{
    const side=state(id).side;
    if(side && side!=='center') moveTo(id,null); else menu(dock,placementItems(id));
  });
  const max=action('max','最大化',()=>toggleMax(id));
  cap.append(badge,handle,dock,action('min','最小化',()=>minimize(id)),max,action('close','关闭',()=>closeWindow(id)));
  const grip=el('div','grip'); grip.append(glyph('grip',14)); grip.title='调整大小';
  node.append(cap,tabs,pane,grip);
  const task=button(name,'task',()=>{
    if (snapshot.active===id) minimize(id); else activate(id);
  });
  const taskName=el('span','',name); task.append(icon(id),taskName); taskbar.append(task);
  const f={node,task,pane,handle,grip,dock,max,tabs,last:box}; frames.set(id,f);
  surface.append(node);
  node.addEventListener('pointerdown',()=>{ if(snapshot.active!==id) activate(id); },true);
  node.addEventListener('focusin',()=>{if (!node.hidden && state(id) && snapshot.active!==id) activate(id);});
  handle.addEventListener('dblclick',()=>toggleMax(id));
  handle.addEventListener('contextmenu',e=>{e.preventDefault();systemMenu(id,null,[e.clientX,e.clientY]);});
  handle.addEventListener('keydown',e=>{
    if(e.key==='Enter'||e.key===' ') {e.preventDefault(); systemMenu(id,handle);return;}
    const dir={ArrowLeft:[-12,0],ArrowRight:[12,0],ArrowUp:[0,-12],ArrowDown:[0,12]}[e.key];
    if(!dir) return;
    e.preventDefault();
    if(e.altKey) {moveTo(id, {ArrowLeft:'left',ArrowRight:'right',ArrowUp:'center',ArrowDown:'bottom'}[e.key]);return;}
    if(state(id).side) moveTo(id,null);
    updateGeometry(id,e.shiftKey,f.rect,...dir);render();
  });
  for (const target of [handle,grip]) target.addEventListener('pointerdown',e=>begin(e,id,target===grip));
  const api={
    read:()=>desk.text(id), write:text=>{desk.edit(id,text);storage.write('draft',text);},
    save:()=>toast(storage.write('draft',desk.text(id))?'已保存到本机':'浏览器没有开放本地存储，请下载文本。'),
    download:()=>download('data:text/plain;charset=utf-8,'+encodeURIComponent(desk.text(id)),'海边旅行.txt'),
    close:()=>closeWindow(id), about:()=>launch('help'), toast, menu,
    title:text=>{label.textContent=text;task.title=text;taskName.textContent=text;},
    onClose:fn=>f.onClose=fn
  };
  if (id==='calc'||id==='notes') {
    if(id==='notes') api.title('海边旅行.txt - 记事本');
    mountAccessories(id,pane,api);
  } else if(id==='help') mountHelp(pane,api);
  else mountPictures(id,pane,api);
}
function launch(request) {
  dismiss();
  const id=request==='pc'?'photos':request;
  if (!frames.has(id)) create(id);
  else activate(id);
  render();
  const f=frames.get(id);
  if (id==='photos') f.go(request);
  if (id==='calc') f.pane.focus({preventScroll:true});
  if (id==='display') f.pane.querySelector('.photo-viewport').focus({preventScroll:true});
}
function updateGeometry(id,resize,start,dx,dy) {
  if(resize) desk.resize(id,...start,dx,dy,apps[id][1],apps[id][2],width(),height());
  else desk.drag(id,...start,dx,dy,width(),height());
}
function begin(e,id,resize) {
  if (!e.isPrimary || e.button!==0 || gesture) return;
  e.preventDefault();
  const f=frames.get(id), target=e.currentTarget;
  f.handle.focus({preventScroll:true});
  const start=f.rect.slice(), original=state(id).side;
  const g={target,id,pointer:e.pointerId,resize,start,original,x:e.clientX,y:e.clientY,moved:false,edge:null};
  gesture=g; target.setPointerCapture(e.pointerId);
  target.onpointermove=track;
  target.onpointerup=event=>{ if(event.pointerId===g.pointer) {track(event);end(false);} };
  target.onlostpointercapture=target.onpointercancel=()=>end(true);
}
function track(e) {
  const g=gesture;
  if(!g || e.pointerId!==g.pointer) return;
  const dx=Math.round(e.clientX-g.x),dy=Math.round(e.clientY-g.y);
  if(!g.moved) {
    if(Math.hypot(dx,dy)<(e.pointerType==='touch'?9:3)) return;
    g.moved=true;
    if(g.original) {
      const [, , w,h]=frames.get(g.id).last;
      g.start=[Math.round(g.x-(g.x-g.start[0])*w/g.start[2]),Math.round(g.y-15),w,h];
    }
  }
  updateGeometry(g.id,g.resize,g.start,dx,dy);
  render();
  if(g.resize) return;
  const dist=e.pointerType==='touch'?30:20;
  const edge=e.clientX<=dist?'left':e.clientX>=width()-dist?'right':e.clientY<=dist?'center':e.clientY>=height()-dist?'bottom':null;
  if(g.edge===edge) return;
  g.edge=edge;
  const preview=$('#preview'); preview.classList.toggle('on',!!edge);
  if (edge) { geometry(preview,regions(edge)[edge]); preview.firstElementChild.textContent=sideLabels[edge]; }
}
function end(cancel) {
  if(!gesture) return;
  const {target,id,moved,pointer,edge,start,original}=gesture; gesture=null;
  target.onpointermove=target.onpointerup=target.onlostpointercapture=target.onpointercancel=null;
  if(target.hasPointerCapture(pointer)) target.releasePointerCapture(pointer);
  $('#preview').classList.remove('on');
  if(!moved||!state(id)) return;
  if(cancel) {
    if(original) desk.dock(id,original); else put(id,start);
    render();
  } else if(edge) {
    const f=frames.get(id);
    if(!original) f.last=start;
    if(edge==='center' && original!=='center') f.beforeMax=original;
    desk.dock(id,edge); render();
  }
}
function showDesktop() {
  dismiss();
  const visible=snapshot.panels.filter(p=>!p.minimized);
  if(visible.length) {
    beforeShowDesktop=desk.save();
    for(const p of visible) desk.minimize(p.id);
  } else {
    if(!beforeShowDesktop || !desk.load(beforeShowDesktop)) {
      for(const id of frames.keys()) desk.restore(id);
    }
    beforeShowDesktop=null;
    render();refit();return;
  }
  render();
}
function arrange(kind) {
  if(kind==='reset') {
    for(const id of [...frames.keys()]) if(!['photos','notes','display'].includes(id)) closeWindow(id);
    for(const id of ['photos','notes','display']) { if(!frames.has(id)) create(id); put(id,initialRect(id)); }
    if(width()<690) {desk.minimize('photos');desk.minimize('notes');}
  } else {
    let ids=[...frames.keys()];
    if(!ids.length) {arrange('reset');return;}
    if(kind==='tile') {
      ids.forEach((id,i)=>{ if(state(id)?.rect) frames.get(id).last=state(id).rect;desk.dock(id,i%2?'right':'left'); });
    } else ids.forEach((id,i)=>put(id,[50+i*33,32+i*33,...initialRect(id).slice(2)]));
  }
  beforeShowDesktop=null;render();
}
function storeLayout() {
  const poses=Object.fromEntries([...frames].map(([id,f])=>[id,f.last]));
  toast(storage.write('layout',JSON.stringify({layout:desk.save(),poses}))?'窗口布局已保存':'无法写入本地存储');
}
function loadLayout() {
  let saved;
  try { saved=JSON.parse(storage.read('layout')); } catch { saved=null; }
  if(!saved||typeof saved.layout!=='string'||!desk.load(saved.layout)) {
    toast('请先打开与保存时相同的窗口，再恢复布局。');return;
  }
  for(const [id,f] of frames) {
    const rect=saved.poses?.[id];
    if(Array.isArray(rect)&&rect.length===4&&rect.every(Number.isInteger)&&rect[2]>0&&rect[3]>0) f.last=rect;
  }
  render();refit();toast('已恢复窗口布局');
}
function arrangeItems() {
  return [{label:'并排停靠',icon:'tile',action:()=>arrange('tile')},{label:'层叠窗口',icon:'cascade',action:()=>arrange('cascade')},
    {label:'显示桌面 / 还原',icon:'desk',action:showDesktop},null,{label:'保存布局',icon:'save',action:storeLayout},
    {label:'恢复布局',action:loadLayout,disabled:!storage.read('layout')},null,{label:'重置布局',icon:'reset',action:()=>arrange('reset')}];
}
function refit() {
  dismiss();end(true);
  const current=snapshot.active;
  for(const id of snapshot.windows) put(id,state(id).rect);
  if(current) desk.activate(current);
  render();
}
function mountHelp(pane,api) {
  const content=el('div','about'), head=el('header');
  head.append(icon('pc'),'NSH Workspace');content.append(head);
  for (const line of ['拖动标题栏移动窗口，拖到屏幕左、右或下边缘即可停靠。多个窗口停靠在同侧会组成标签组。','双击标题栏切换最大化。点标题栏左上角的图标可选择停靠方向。选中标题栏后，按方向键移动，按 Shift 与方向键调整大小。','在开始菜单中保存或恢复布局。记事本草稿只保存在本机，重置布局不会清空草稿。']) content.append(el('p','',line));
  content.append(button('确定','classic',api.close,'确定'));pane.append(content);
}
function startMenu() {
  showPopup($('#start'),'launcher',box=>{
    const head=el('header');head.append(image('meadow'),'本地用户');box.append(head);
    const cols=el('div','launch-cols'),left=el('div'),right=el('div');
    for(const id of shortcutIds) {
      const b=button(info(id),'',()=>launch(id));b.append(icon(id),info(id));left.append(b);
    }
    for(const item of [...arrangeItems(),{label:'使用帮助',icon:'info',action:()=>launch('help')}]) {
      if(!item) {right.append(el('hr'));continue;}
      const row=button(item.label,'',()=>{dismiss();item.action();});
      row.disabled=!!item.disabled;row.append(glyph(item.icon||'restore',18),item.label);right.append(row);
    }
    cols.append(left,right);box.append(cols);
    const footer=el('footer');footer.append(el('span','','NSH Workspace'),el('span','','Rust  ·  WebAssembly'));box.append(footer);
  });
}
function calendar() {
  const today=new Date();let month=today.getMonth(),year=today.getFullYear();
  function paint(box) {
    box.replaceChildren();const head=el('header');
    function step(delta) {const t=new Date(year,month+delta,1);month=t.getMonth();year=t.getFullYear();paint(box);}
    head.append(iconButton('left','上个月',()=>step(-1)),el('b','',`${year} 年 ${month+1} 月`),iconButton('right','下个月',()=>step(1)));
    const grid=el('div','days');for(const d of '日一二三四五六') grid.append(el('b','',d));
    for(let i=0;i<new Date(year,month,1).getDay();i++)grid.append(el('span'));
    for(let d=1;d<=new Date(year,month+1,0).getDate();d++) grid.append(el('span',today.toDateString()===new Date(year,month,d).toDateString()?'today':'',d));
    box.append(head,grid);
  }
  showPopup($('#clock'),'calendar',paint);
}
function clock() {
  const dt=new Date();$('#clock').textContent=dt.toTimeString().slice(0,5);$('#clock').title=dt.toLocaleDateString('zh-CN',{dateStyle:'full'});
}
for(const id of shortcutIds) {
  const b=button(info(id),'shortcut',()=>launch(id)); b.dataset.open=id;
  b.append(icon(id),el('span','',info(id)));$('#shortcuts').append(b);
}
$('#start').onclick=startMenu;$('#clock').onclick=calendar;
$('#arrange').append(glyph('cascade',19));$('#arrange').onclick=()=>menu($('#arrange'),arrangeItems());
$('#show').append(icon('pc'));$('#show').onclick=showDesktop;
surface.addEventListener('contextmenu',e=>{
  if(e.target!==surface) return;
  e.preventDefault();menu(null,[...arrangeItems(),null,{label:'切换壁纸',icon:'desk',action:()=>setWallpaper((wallpaper+1)%pictures.length)},{label:'使用帮助',icon:'info',action:()=>launch('help')}],[e.clientX,e.clientY]);
});
window.addEventListener('resize',refit);
window.addEventListener('blur',()=>{end(true);dismiss();});
document.addEventListener('keydown',e=>{
  if(e.key==='Escape' && gesture) end(true);
  if(e.ctrlKey && e.key==='Escape') {e.preventDefault();startMenu();}
});
clock(); setInterval(clock,10000);
setWallpaper(wallpaper,false);
arrange('reset');
$('#error').remove();
