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
  page.setDefaultTimeout(4500);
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
async function run() {
  const browser=await chromium.launch({headless:true});
  console.log('Chromium',browser.version(),file);
  let page;
  try {
    page=await load(browser,1440,900);await desktop(page);await page.close();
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
