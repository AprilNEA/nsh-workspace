const pictures = [
  {key:'coast', name:'海角灯塔.jpg'},
  {key:'alpine', name:'雪山倒影.jpg'},
  {key:'meadow', name:'夏日草坡.jpg'}
];
let wallpaper = pictures.findIndex(p => p.key === storage.read('wallpaper'));
if (wallpaper < 0) wallpaper = 2;
function setWallpaper(index, announce = true) {
  wallpaper = index;
  const key = pictures[index].key;
  surface.style.backgroundImage = `url('${resources[key]}')`;
  if (announce) {
    storage.write('wallpaper', key);
    toast('已将「' + pictures[index].name + '」设为桌面背景');
  }
}
function savePicture(index) {
  const {key,name} = pictures[index];
  download(resources[key], name);
}
function mountPictures(id, pane, api) {
  if (id === 'display') mountViewer(pane, api);
  else mountExplorer(pane, api);
}
function mountExplorer(pane, api) {
  const frame = frames.get('photos');
  pane.classList.add('explorer');
  const menubar = el('div','xp-menu'), tools = el('div','file-tools');
  const address = el('div','address'), main = el('div','directory');
  const sidebar = el('aside','file-sidebar'), files = el('div','files'), status = el('div','file-status');
  const history = ['pc','photos'];
  let cursor = 1, selected = 0, list = false;
  const atHome = () => history[cursor] === 'pc';
  const open = () => {
    if (atHome()) { launch(shortcutIds[selected+1]); return; }
    launch('display');
    frames.get('display').view(selected);
  };
  const go = id => {
    if (id === history[cursor]) return;
    history.splice(++cursor, history.length, id);
    draw();
  };
  frame.go = go;
  function move(step) {
    if (!history[cursor+step]) return;
    cursor += step; draw();
  }
  function select(index) {
    selected = index;
    for (const [i,b] of Array.from(files.children).entries()) b.setAttribute('aria-pressed',i === selected);
    status.replaceChildren(el('span','',files.childElementCount+' 个对象'), el('span','',atHome() ? info(shortcutIds[selected+1]) : pictures[selected].name),el('span','',atHome() ? '本地应用' : '1920 × 1080'));
  }
  function toggleList() {
    list = !list;
    files.classList.toggle('as-list',list);
    mode.title = mode.ariaLabel = list ? '缩略图' : '列表';
    mode.replaceChildren(glyph(list?'grid':'list',19));
  }
  const fileItems = () => [
    {label:'打开',action:open,shortcut:'Enter'},
    ...atHome() ? [] : [{label:'另存为…',action:()=>savePicture(selected),icon:'save'},
      {label:'设为桌面背景',action:()=>setWallpaper(selected),icon:'desk'}],
    null,{label:'关闭',action:api.close}
  ];
  function dropdown(parent, text, items, cls) {
    const b = button(text,cls,()=>menu(b,items()),text);
    b.setAttribute('aria-haspopup','menu'); parent.append(b); return b;
  }
  dropdown(menubar,'文件(F)',fileItems);
  dropdown(menubar,'查看(V)',()=>[
    {label:'缩略图',checked:!list,action:()=>{if(list)toggleList();}},
    {label:'列表',checked:list,action:()=>{if(!list)toggleList();}}
  ]);
  dropdown(menubar,'转到(G)',()=>[
    {label:'后退',action:()=>move(-1),disabled:!cursor},
    {label:'前进',action:()=>move(1),disabled:cursor===history.length-1},null,
    {label:'我的电脑',action:()=>go('pc')},{label:'我的图片',action:()=>go('photos')}
  ]);
  dropdown(menubar,'帮助(H)',()=>[{label:'使用帮助',action:api.about}]);
  const back = iconButton('left','后退',()=>move(-1),'tool prev',17);
  back.append(el('span','','后退'));
  const next = iconButton('right','前进',()=>move(1),'tool next',17);
  const up = button('向上一级','tool parent',()=>go('pc'));
  up.append(icon('photos'),glyph('up',15));
  const view = button('打开','tool open-file',open); view.append(icon('display'),el('span','','打开'));
  const mode = iconButton('list','列表',toggleList,'tool',19);
  tools.append(back,next,up,el('i'),view,el('i'),mode);
  const location = button('选择位置','location',()=>menu(location,['pc','photos'].map(id=>({label:info(id),checked:history[cursor]===id,action:()=>go(id)}))));
  address.append(el('span','','地址(D)'),location);
  function group(title, entries) {
    const section = el('section'), links = el('div');
    const head = button(title,'',()=>{links.hidden=!links.hidden; head.setAttribute('aria-expanded',!links.hidden);},title);
    head.setAttribute('aria-expanded',true); head.append(glyph('chevron',15));
    for (const [img,label,run] of entries) {
      const b = button(label,'',run);
      b.append(resources[img] ? icon(img) : glyph(img,16),label);links.append(b);
    }
    section.append(head,links); sidebar.append(section);
  }
  function draw() {
    const home = atHome(), dir = history[cursor];
    api.title(info(dir));
    for(const host of [frame.task,frame.node.querySelector('.badge')]) host.querySelector('img').src=resources[dir];
    location.replaceChildren(icon(dir),el('span','',info(dir)),glyph('chevron',18));
    back.disabled = !cursor;next.disabled = cursor === history.length-1;up.disabled = home;
    sidebar.replaceChildren(); files.replaceChildren();
    if (home) group('系统任务', [['info','工作区使用帮助',api.about],['tile','并排停靠窗口',()=>arrange('tile')]]);
    else group('图片任务', [
      ['display','查看这张图片',open], ['desk','设为桌面背景',()=>setWallpaper(selected)],
      ['save','另存为…',()=>savePicture(selected)]
    ]);
    group('其他位置',home ? [['photos','我的图片',()=>go('photos')],['notes','记事本',()=>launch('notes')]] : [['pc','我的电脑',()=>go('pc')]]);
    const entries = home ? shortcutIds.slice(1).map(key=>({key,name:info(key)})) : pictures;
    entries.forEach(({key,name},index)=>{
      const b = button(name,'file',e=>{select(index); if(!e.detail || e.pointerType==='touch') open();});
      b.title = name + ' · 双击打开';
      const tile = el('span',home?'app-thumb':'photo-thumb'); tile.append(image(key,''));
      b.append(tile,el('span','file-label',name));
      b.addEventListener('dblclick',()=>{select(index);open();});
      b.addEventListener('contextmenu',e=>{e.preventDefault();select(index);menu(null,fileItems(),[e.clientX,e.clientY]);});
      b.addEventListener('keydown',e=>{
        const dir = {ArrowLeft:-1,ArrowUp:-1,ArrowRight:1,ArrowDown:1}[e.key];
        if (!dir) return;
        e.preventDefault(); select((index+dir+entries.length)%entries.length);files.children[selected].focus();
      });
      files.append(b);
    });
    select(0);
  }
  pane.addEventListener('keydown',e=>{
    if (e.key==='Backspace' && !atHome()) { e.preventDefault();go('pc'); }
  });
  main.append(sidebar,files); pane.append(menubar,tools,address,main,status);draw();
}
function mountViewer(pane, api) {
  const frame = frames.get('display');
  pane.classList.add('viewer');
  const viewport=el('div','photo-viewport'), sheet=el('div','photo-sheet'), photo=image('coast','photo');
  const tools=el('div','viewer-tools'), counter=el('span','counter');
  viewport.tabIndex=0; viewport.ariaLabel='图片预览';
  sheet.append(photo);viewport.append(sheet);pane.append(viewport,tools);
  let index=0, scale=1, rotation=0, pan;
  function fit() {
    const w=viewport.clientWidth, h=viewport.clientHeight;
    if (!w || !h) return;
    const flipped = rotation%180 !== 0;
    const size = Math.min((w-12)/(flipped?9:16),(h-12)/(flipped?16:9))*scale;
    photo.style.width = Math.max(0,size*16)+'px'; photo.style.height = Math.max(0,size*9)+'px';
    photo.style.transform = `rotate(${rotation}deg)`;
    sheet.style.width = Math.max(w,(flipped?9:16)*size)+'px';
    sheet.style.height = Math.max(h,(flipped?16:9)*size)+'px';
    viewport.scrollLeft=(viewport.scrollWidth-w)/2;
    viewport.scrollTop=(viewport.scrollHeight-h)/2;
    viewport.classList.toggle('zoomed',scale>1);
    zoomIn.disabled=scale>=5; zoomOut.disabled=scale<=.5;
    counter.textContent=scale===1 ? `${index+1} / ${pictures.length}` : Math.round(scale*100)+'%';
  }
  function view(i) {
    index=(i+pictures.length)%pictures.length;
    scale=1;rotation=0;
    const p=pictures[index]; photo.src=resources[p.key];photo.alt=p.name;
    api.title(p.name+' - 图片查看器');fit();
  }
  frame.view=view;
  function zoom(by) {scale=clamp(scale*by,.5,5);fit();}
  const zoomIn=iconButton('zoomIn','放大',()=>zoom(1.25)),zoomOut=iconButton('zoomOut','缩小',()=>zoom(.8));
  tools.append(iconButton('left','上一张',()=>view(index-1)),counter,iconButton('right','下一张',()=>view(index+1)),el('i'),
    zoomIn,zoomOut,iconButton('fit','适应窗口',()=>{scale=1;fit();}),iconButton('rotate','顺时针旋转',()=>{rotation=(rotation+90)%360;fit();}),el('i'),
    iconButton('desk','设为桌面背景',()=>setWallpaper(index)),iconButton('save','另存为…',()=>savePicture(index)));
  pane.addEventListener('keydown',e=>{
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    const run={ArrowLeft:()=>view(index-1),ArrowRight:()=>view(index+1),'+':()=>zoom(1.25),'-':()=>zoom(.8),'0':()=>{scale=1;fit();}}[e.key];
    if(run) {e.preventDefault();run();}
  });
  viewport.addEventListener('dblclick',()=>{scale=scale===1?2:1;fit();});
  viewport.addEventListener('pointerdown',e=>{
    if (!e.isPrimary || e.button!==0 || scale<=1) return;
    pan=[e.clientX+viewport.scrollLeft,e.clientY+viewport.scrollTop]; viewport.setPointerCapture(e.pointerId);
  });
  viewport.addEventListener('pointermove',e=>{
    if (pan && viewport.hasPointerCapture(e.pointerId)) viewport.scrollTo(pan[0]-e.clientX,pan[1]-e.clientY);
  });
  viewport.addEventListener('lostpointercapture',()=>pan=null);
  const observer=new ResizeObserver(fit); observer.observe(viewport); api.onClose(()=>observer.disconnect());
  view(0);
}
