'use strict';

// Exercise the actual file:// bundle through the same controls as a desktop user.
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const { pathToFileURL } = require('node:url');
const { chromium } = require('playwright');
const out = path.resolve(__dirname,'../../target/desktop-preview');
const file = path.resolve(process.argv[2] || path.join(__dirname,'../../target/meadow/NSH-Desktop.html'));
const failures = [];
fs.mkdirSync(out,{recursive:true});

async function load(browser, width, height, touch = false) {
  const page = await browser.newPage({viewport:{width,height},locale:'zh-CN',offline:true,
    hasTouch:touch, isMobile:touch, reducedMotion:touch?'reduce':'no-preference',colorScheme:touch?'dark':'light'});
  page.setDefaultNavigationTimeout(30000);
  page.setDefaultTimeout(9000);
  page.on('pageerror',err=>{failures.push(err.stack);console.error(err.stack);});
  page.on('console',msg=>{if(msg.type()==='error'){failures.push(msg.text());console.error(msg.text());}});
  page.on('request',r=>{if(/^https?:/.test(r.url())) failures.push('External request: '+r.url());});
  await page.goto(pathToFileURL(file).href);
  const tree = await page.locator('body').ariaSnapshot();
  assert.match(tree,/图片查看器/);
  assert.match(tree,/开始/);
  assert.equal(await page.locator('#error').count(),0,failures.join('\n'));
  assert.equal(await page.evaluate(()=>typeof wasm_bindgen.Desk),'function');
  assert.equal(await page.locator('.task').count(),3);
  if (width >= 1024) {
    const captions=await page.locator('.file-label').evaluateAll(labels=>labels.map(node=>node.getBoundingClientRect().bottom));
    const preview=await page.locator('[data-id="display"]').boundingBox();
    assert.ok(captions.length===3 && Math.max(...captions)<=preview.y,`Obscured filenames at ${width}x${height}`);
  }
  return page;
}
async function shot(page, name) {
  await page.evaluate(async()=>{
    await document.fonts.ready;
    await Promise.all([...document.images].map(img=>img.decode()));
    await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
  });
  const dest = path.join(out,name+'.png');
  await page.screenshot({path:dest,animations:'disabled'});
  console.log(dest);
}
async function desktop(page) {
  const el=s=>page.locator(s), frame=id=>el(`.window[data-id="${id}"]`);
  const task=name=>el('#tasks').getByRole('button',{name,exact:true});
  const action=(id,key)=>frame(id).locator(`[data-action="${key}"]`).click();
  const menu=label=>el('#popup').getByText(label,{exact:true}).click();
  const arrange=async label=>{await el('#arrange').click();await menu(label);};
  const active=()=>el('.window.active:visible').getAttribute('data-id');
  const handle=id=>frame(id).locator('.handle');
  const drag=async(loc,dx,dy,edge)=>{
    const r=await loc.boundingBox();
    const x=Math.round(r.x+r.width/2),y=Math.round(r.y+r.height/2);
    await page.mouse.move(x,y);await page.mouse.down();
    await page.mouse.move(edge?dx:x+dx,edge?dy:y+dy,{steps:7});
    if(edge) assert.equal(await el('#preview.on span').textContent(),edge);
    await page.mouse.up();
  };
  const notes=frame('notes'), photos=frame('photos'), display=frame('display');
  const text=el('.notes-editor');
  const sameEditor=await text.elementHandle();
  const initial=await text.inputValue();
  assert.equal(await active(),'display');
  assert.equal(await el('.window:visible').count(),3);
  assert.equal(await el('.photo-thumb').count(),3);
  await shot(page,'desktop');
  await el('#start').click();await shot(page,'start');await page.keyboard.press('Escape');
  assert.ok(await el('#popup').isHidden());
  await text.click({position:{x:42,y:20}});
  assert.equal(await active(),'notes');
  const draft=initial+'\n\n周六 08:30，海边车站见。';
  await text.fill(draft);
  await text.press('Control+s');
  assert.equal(await el('#notice').textContent(),'已保存到本机');
  const before=await notes.boundingBox();
  await drag(handle('notes'),-72,40);
  const moved={...before,x:before.x-72,y:before.y+40};
  assert.deepEqual(await notes.boundingBox(),moved);
  await drag(notes.locator('.grip'),42,46);
  const sized={...moved,width:moved.width+42,height:moved.height+46};
  assert.deepEqual(await notes.boundingBox(),sized);
  await action('notes','min');assert.ok(await notes.isHidden());
  await task('记事本').click();assert.deepEqual(await notes.boundingBox(),sized);
  await handle('notes').dblclick();assert.equal(await notes.getAttribute('data-mode'),'full');
  await action('notes','max');assert.deepEqual(await notes.boundingBox(),sized);
  await arrange('保存布局');
  assert.ok(!await page.evaluate(()=>localStorage.getItem('meadow-v1:layout').includes('海边车站')));
  await text.fill(draft+'\n记得提前买票。');
  await arrange('层叠窗口');await arrange('恢复布局');
  assert.deepEqual(await notes.boundingBox(),sized);
  assert.equal(await text.inputValue(),draft+'\n记得提前买票。');
  console.log('PASS activation, drag, resize, minimize, maximize and layout-only restoration');
  const rect=await handle('notes').boundingBox();
  await page.mouse.move(rect.x+55,rect.y+15);await page.mouse.down();await page.mouse.move(2,260,{steps:5});
  await page.keyboard.press('Escape');await page.mouse.up();assert.deepEqual(await notes.boundingBox(),sized);
  await drag(handle('notes'),3,290,'停靠到左侧');
  assert.equal(await notes.getAttribute('data-side'),'left');
  await task('我的图片').click();await action('photos','dock');await menu('停靠到左侧');
  assert.equal(await photos.locator('.tab').count(),2);assert.ok(await notes.isHidden());
  await photos.locator('.tab').getByText('记事本').click();assert.equal(await active(),'notes');
  assert.ok(await photos.isHidden());
  await task('图片查看器').click();await drag(handle('display'),1438,355,'停靠到右侧');
  assert.equal(await display.getAttribute('data-side'),'right');
  assert.equal((await display.boundingBox()).x,(await notes.boundingBox()).width);
  assert.equal(await sameEditor.evaluate(e=>e===document.querySelector('.notes-editor')),true);
  assert.equal(await sameEditor.inputValue(),draft+'\n记得提前买票。');
  await el('#notice').waitFor({state:'hidden'});await shot(page,'docked');
  await el('#show').click();assert.equal(await el('.window:visible').count(),0);
  await el('#show').click();assert.equal(await el('.window:visible').count(),2);
  assert.ok(await notes.isVisible());
  await action('notes','dock');assert.equal(await notes.getAttribute('data-mode'),'float');
  assert.deepEqual(await notes.boundingBox(),sized);
  await action('notes','dock');await menu('停靠到底部');
  assert.equal(await notes.getAttribute('data-side'),'bottom');
  await action('notes','min');await task('记事本').click();
  assert.equal(await notes.getAttribute('data-side'),'bottom');
  await drag(handle('notes'),-75,-120);assert.equal(await notes.getAttribute('data-mode'),'float');
  await el('#start').click();await menu('重置布局');assert.equal(await el('[data-mode=float]:visible').count(),3);
  assert.equal(await text.inputValue(),draft+'\n记得提前买票。');
  console.log('PASS drag cancellation, edge docking, grouped tabs, show desktop, undock and retained DOM');
  const view=label=>display.getByRole('button',{name:label,exact:true}).click();
  await view('下一张');assert.match(await handle('display').textContent(),/雪山倒影/);
  await view('放大');assert.equal(await el('.counter').textContent(),'125%');
  await view('顺时针旋转');assert.match(await el('.photo').getAttribute('style'),/90deg/);
  await view('适应窗口');await view('设为桌面背景');
  assert.equal(await page.evaluate(()=>localStorage.getItem('meadow-v1:wallpaper')),'alpine');
  const downloaded=page.waitForEvent('download');await view('另存为…');
  assert.equal((await downloaded).suggestedFilename(),'雪山倒影.jpg');
  await el('[data-open=pc]').click();assert.equal(await handle('photos').textContent(),'我的电脑');
  assert.ok(await photos.locator('.next').isDisabled());
  await photos.locator('.prev').click();assert.equal(await handle('photos').textContent(),'我的图片');
  await photos.locator('.next').click();assert.equal(await handle('photos').textContent(),'我的电脑');
  await photos.locator('.prev').click();assert.equal(await handle('photos').textContent(),'我的图片');
  await photos.getByRole('button',{name:'列表',exact:true}).click();assert.ok(await el('.files.as-list').count());
  await photos.getByRole('button',{name:'夏日草坡.jpg',exact:true}).dblclick();
  assert.match(await handle('display').textContent(),/夏日草坡/);await view('设为桌面背景');
  await el('[data-open=calc]').click();await page.keyboard.type('27*14');await page.keyboard.press('Enter');
  assert.equal(await el('.calc-display').inputValue(),'378');
  await action('calc','min');await task('计算器').click();assert.equal(await el('.calc-display').inputValue(),'378');
  await shot(page,'calculator');
  await action('calc','close');assert.equal(await frame('calc').count(),0);
  await el('#clock').click();assert.equal(await el('.today').count(),1);await page.keyboard.press('Escape');
  await task('记事本').click();await action('notes','close');await el('[data-open=notes]').click();
  assert.equal(await text.inputValue(),draft+'\n记得提前买票。');
  await action('notes','min');
  await page.setViewportSize({width:390,height:780});await task('记事本').click();
  const narrow=await notes.boundingBox();assert.ok(narrow.x>=0 && narrow.x+narrow.width<=390,JSON.stringify(narrow));
  await page.reload();assert.equal(await text.inputValue(),draft+'\n记得提前买票。');
  console.log('PASS gallery, local download, wallpaper, calculator, clock, draft persistence and viewport changes');
}
async function workspaceRegression(page) {
  const frame=id=>page.locator(`.window[data-id="${id}"]`);
  const action=(id,key)=>frame(id).locator(`[data-action="${key}"]`).click();
  const handle=id=>frame(id).locator('.handle');
  const menu=label=>page.locator('#popup').getByText(label,{exact:true}).click();
  const arrange=async label=>{await page.locator('#arrange').click();await menu(label);};
  const model=()=>page.evaluate(()=>({
    active:document.querySelector('.window.active')?.dataset.id ?? null,
    maximized:document.querySelector('.window:not([hidden])[data-mode="full"]')?.dataset.id ?? null,
    panels:[...document.querySelectorAll('.window')].map(node=>({
      id:node.dataset.id, side:node.dataset.side || null, topmost:node.dataset.topmost==='true',
      minimized:document.querySelector(`#tasks [data-panel="${node.dataset.id}"]`).classList.contains('minimized')
    }))
  }));
  const panel=async id=>(await model()).panels.find(p=>p.id===id);
  const text=page.locator('.notes-editor');
  await text.fill('布局回归草稿');
  const editor=await text.elementHandle();
  const floating=await frame('notes').boundingBox();
  await action('notes','dock');await menu('停靠到右侧');
  await action('notes','max');
  assert.equal((await panel('notes')).side,'right');
  assert.equal((await model()).maximized,'notes');
  assert.equal(await page.locator('.window:visible').count(),1);
  assert.equal(await frame('notes').getAttribute('data-mode'),'full');
  await arrange('保存布局');
  await page.reload();
  await arrange('恢复布局');
  assert.equal((await panel('notes')).side,'right');
  assert.equal((await model()).maximized,'notes');
  await action('notes','max');
  assert.equal(await frame('notes').getAttribute('data-mode'),'dock');
  assert.equal(await frame('notes').getAttribute('data-side'),'right');
  await action('notes','dock');
  assert.deepEqual(await frame('notes').boundingBox(),floating);
  assert.equal(await text.inputValue(),'布局回归草稿');
  // A loaded layout merges only shared panel keys; it does not recreate sessions.
  await arrange('保存布局');
  await page.locator('[data-open=calc]').click();
  await page.locator('#tasks [data-panel="display"]').click();
  await action('display','close');
  const retainedEditor=await text.elementHandle();
  await arrange('恢复布局');
  assert.equal(await frame('calc').count(),1);
  assert.equal(await frame('display').count(),0);
  assert.equal(await retainedEditor.evaluate(node=>node===document.querySelector('.notes-editor')),true);
  await page.locator('#tasks [data-panel="calc"]').click();
  await action('calc','min');
  const activeBefore=(await model()).active;
  await page.setViewportSize({width:1000,height:700});
  assert.equal((await model()).active,activeBefore);
  assert.equal((await panel('calc')).minimized,true);
  await page.setViewportSize({width:1440,height:900});
  await arrange('重置布局');
  await text.click();
  const editingActive=(await model()).active;
  await text.press('Control+F6');
  assert.equal((await model()).active,editingActive);
  // Composition and editable targets must not dispatch desktop commands.
  await handle('notes').focus();
  await handle('notes').dispatchEvent('keydown',{key:'F6',ctrlKey:true,isComposing:true});
  assert.equal((await model()).active,'notes');
  await page.keyboard.down('Control');
  await page.keyboard.press('F6');
  assert.notEqual((await model()).active,'notes');
  await page.keyboard.press('Shift+F6');
  await page.keyboard.up('Control');
  assert.equal((await model()).active,'notes');
  await page.keyboard.press('Control+F6');
  assert.notEqual((await model()).active,'notes');
  await page.keyboard.press('Control+F6');
  assert.equal((await model()).active,'notes');
  assert.ok(await handle('notes').evaluate(node=>node===document.activeElement));
  await text.click();await action('notes','min');
  await page.locator('#tasks').getByRole('button',{name:'记事本',exact:true}).click();
  assert.ok(await text.evaluate(node=>node===document.activeElement));
  await handle('notes').focus();
  const before=await frame('notes').boundingBox();
  await page.keyboard.press('ArrowLeft');
  assert.equal((await frame('notes').boundingBox()).x,before.x-12);
  await page.keyboard.press('Control+z');
  assert.deepEqual(await frame('notes').boundingBox(),before);
  await page.keyboard.press('Control+Shift+z');
  assert.equal((await frame('notes').boundingBox()).x,before.x-12);
  await page.keyboard.press('Control+z');
  for(const edge of ['n','ne','e','se','s','sw','w','nw']) {
    await handle('notes').focus();
    const start=await frame('notes').boundingBox();
    const grip=frame('notes').locator(`[data-edge="${edge}"]`);
    const r=await grip.boundingBox();
    const dx=edge.includes('w')?-15:edge.includes('e')?15:0;
    const dy=edge.includes('n')?-15:edge.includes('s')?15:0;
    const x=r.x+r.width/2,y=r.y+r.height/2;
    await page.mouse.move(x,y);await page.mouse.down();
    await page.mouse.move(x+dx,y+dy,{steps:6});await page.mouse.up();
    assert.deepEqual(await frame('notes').boundingBox(),{
      x:start.x+(edge.includes('w')?dx:0),y:start.y+(edge.includes('n')?dy:0),
      width:start.width+Math.abs(dx),height:start.height+Math.abs(dy)
    },edge);
    await handle('notes').focus();await page.keyboard.press('Control+z');
    assert.deepEqual(await frame('notes').boundingBox(),start,edge+' grouped undo');
  }
  const beforeCancel=await frame('notes').boundingBox();
  const r=await handle('notes').boundingBox();
  await page.mouse.move(r.x+40,r.y+15);await page.mouse.down();
  await page.mouse.move(r.x-50,r.y+75,{steps:5});
  await handle('notes').dispatchEvent('pointercancel',{pointerId:1});await page.mouse.up();
  assert.deepEqual(await frame('notes').boundingBox(),beforeCancel);
  await handle('notes').press('Enter');await menu('置顶浮窗');
  assert.equal((await panel('notes')).topmost,true);
  await page.locator('#tasks').getByRole('button',{name:'图片查看器',exact:true}).click();
  assert.ok(Number(await frame('notes').evaluate(n=>n.style.zIndex))>Number(await frame('display').evaluate(n=>n.style.zIndex)));
  await arrange('按列排列');
  assert.ok((await model()).panels.filter(p=>!p.minimized).every(p=>!p.side));
  await arrange('按行排列');
  assert.equal(await retainedEditor.evaluate(node=>node===document.querySelector('.notes-editor')),true);
  await action('notes','dock');await menu('停靠到右侧');
  await action('notes','max');await arrange('保存布局');
  await page.setViewportSize({width:390,height:780});await arrange('恢复布局');
  await action('notes','max');await action('notes','dock');
  const narrow=await frame('notes').boundingBox();
  assert.ok(narrow.x>=0 && narrow.y>=0 && narrow.x+narrow.width<=390 && narrow.y+narrow.height<=743);
  assert.equal(await text.inputValue(),'布局回归草稿');
  await editor.dispose();
  console.log('PASS maximize persistence, merge membership, refit activation, focus, shortcuts, history, eight-edge resize, cancel and pin');
}
async function splitRegression(page) {
  const arrange=async label=>{
    await page.locator('#arrange').click();
    await page.locator('#popup').getByText(label,{exact:true}).click();
  };
  const editor=page.locator('.notes-editor');
  const split=page.locator('.divider[aria-orientation=vertical]');
  const visible=page.locator('.window:visible');
  async function checkTiles() {
    const v=await split.boundingBox();
    const h=await page.locator('.divider[aria-orientation=horizontal]').boundingBox();
    const boxes=await Promise.all((await visible.all()).map(frame=>frame.boundingBox()));
    boxes.sort((a,b)=>a.x-b.x || a.y-b.y);
    assert.ok(boxes.every(box=>box.width>=225 && box.height>=85),JSON.stringify(boxes));
    assert.equal(h.x,v.x+v.width);
    assert.equal(h.x+h.width,page.viewportSize().width);
    assert.deepEqual(boxes,[
      {x:0,y:0,width:v.x,height:v.height},
      {x:h.x,y:0,width:h.width,height:h.y},
      {x:h.x,y:h.y+h.height,width:h.width,height:v.height-h.y-h.height}
    ]);
  }
  await editor.fill('保存分屏时，不把草稿写进布局。');
  await arrange('工作台分屏');
  assert.equal(await visible.count(),3);
  assert.equal(await page.locator('.divider').count(),2);
  await checkTiles();
  const bar=await split.boundingBox();
  await page.mouse.move(bar.x+3,bar.y+80);await page.mouse.down();
  await page.mouse.move(bar.x+63,bar.y+80,{steps:6});await page.mouse.up();
  assert.equal((await split.boundingBox()).x,bar.x+60);
  await split.press('ArrowLeft');
  assert.equal((await split.boundingBox()).x,bar.x+48);
  await arrange('撤销布局');
  assert.equal((await split.boundingBox()).x,bar.x+60);
  await arrange('保存布局');
  await page.reload();await arrange('恢复布局');
  assert.equal((await split.boundingBox()).x,bar.x+60);
  assert.equal(await visible.count(),3);
  assert.equal(await editor.inputValue(),'保存分屏时，不把草稿写进布局。');
  await checkTiles();
  await page.locator('#notice').waitFor({state:'hidden'});
  await shot(page,'workbench');
  await arrange('合并为标签');
  assert.equal(await visible.count(),1);
  assert.equal(await page.locator('.tab:visible').count(),3);
  await arrange('撤销布局');assert.equal(await visible.count(),3);
  await checkTiles();
  await arrange('重做布局');assert.equal(await visible.count(),1);
  console.log('PASS nested splits, keyboard and drag sizing, tab merge, undo, redo and reload');
}
async function legacyRegression(page) {
  const arrange=async label=>{
    await page.locator('#arrange').click();
    await page.locator('#popup').getByText(label,{exact:true}).click();
  };
  const notes=page.locator('.window[data-id="notes"]');
  const photos=page.locator('.window[data-id="photos"]');
  const before=await notes.boundingBox();
  await page.evaluate(()=>{
    const layout=JSON.stringify({version:1,panels:[
      ['photos',{visible:{docked:'left'}}],['notes',{visible:{docked:'center'}}],
      ['display',{minimized:{docked:'right'}}]
    ],activation:['photos','notes']});
    const poses={notes:[800,100,390,270],photos:[180,70,608,350],display:[500,230,490,330]};
    localStorage.setItem('meadow-v1:layout',JSON.stringify({layout,poses}));
  });
  await arrange('恢复布局');
  assert.equal(await notes.getAttribute('data-mode'),'full');
  await arrange('撤销布局');
  assert.deepEqual(await notes.boundingBox(),before);
  await arrange('重做布局');
  await arrange('保存布局');
  const saved=await page.evaluate(()=>JSON.parse(localStorage.getItem('meadow-v1:layout')));
  assert.equal(JSON.parse(saved.layout).version,2);
  assert.equal(saved.poses,undefined);
  await page.reload();await arrange('恢复布局');
  assert.equal(await notes.getAttribute('data-mode'),'full');
  await notes.locator('[data-action=max]').click();
  assert.deepEqual(await notes.boundingBox(),{x:800,y:100,width:390,height:270});
  assert.equal(await photos.getAttribute('data-side'),'left');
  assert.ok(await page.locator('#tasks [data-panel=display].minimized').count());
  await photos.locator('[data-action=dock]').click();
  assert.deepEqual(await photos.boundingBox(),{x:180,y:70,width:608,height:350});
  console.log('PASS 0.1 desktop migration, single-step undo, v2 re-save, zoom and remembered frames');
}
async function run() {
  const browser=await chromium.launch({headless:true});
  console.log('Chromium',browser.version(),file);
  let page;
  try {
    page=await load(browser,1440,900);await desktop(page);await page.close();
    page=await load(browser,1440,900);await workspaceRegression(page);await page.close();
    page=await load(browser,1440,900);await splitRegression(page);await page.close();
    page=await load(browser,1440,900);await legacyRegression(page);await page.close();
    for(const [width,height] of [[1280,720],[1024,768],[390,844]]) {
      page=await load(browser,width,height,width===390);
      await shot(page,'desktop-'+width);
      if(width===390) {
        await page.getByRole('navigation',{name:'已打开的窗口'}).getByRole('button',{name:'记事本'}).tap();
        await page.locator('.notes-editor').fill('窄屏草稿');
        await page.locator('.window.active [data-action=dock]').tap();await page.getByText('停靠到左侧',{exact:true}).tap();
        await page.locator('.window.active [data-action=min]').tap();
        await page.locator('#tasks .task[aria-label="记事本"]').tap();
        assert.equal(await page.locator('.notes-editor').inputValue(),'窄屏草稿');
        await page.locator('#start').tap();await page.getByText('并排停靠',{exact:true}).tap();
        for(const close of await page.locator('.window:visible [data-action=close]').all()) {
          const box=await close.boundingBox();assert.ok(box.x>=0 && box.x+box.width<=width,JSON.stringify(box));
        }
      }
      await page.close();
    }
    assert.deepEqual(failures,[]);console.log('PASS touch, reduced motion, offline boot; no script errors or network requests');
  } catch (err) {
    if(page && !page.isClosed()) await page.screenshot({path:path.join(out,'failure.png')});
    throw err;
  } finally {await browser.close();}
}
run().catch(err=>{console.error(err);process.exitCode=1;});
