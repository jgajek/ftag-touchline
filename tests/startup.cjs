const assert=require('node:assert/strict');
const path=require('node:path');
const {pathToFileURL}=require('node:url');
const {chromium}=require('playwright');

(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try {
  const page=await browser.newPage(),errors=[],calls=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.exposeFunction('recordCall',name=>calls.push(name));
  await page.addInitScript(()=>{
   window.__TAURI__={core:{invoke:name=>{
    window.recordCall(name);
    if(name==='discover_saves')return new Promise((resolve,reject)=>{window.finishDiscovery=resolve;window.failDiscovery=reject;});
    if(name==='app_version')return Promise.resolve('startup-test');
    throw Error('Unexpected startup command: '+name);
   }}};
  });
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.locator('#welcome-calculator').click();
  assert.equal(await page.evaluate(()=>state.page),'calculator','navigation works while discovery is pending');
  await page.evaluate(()=>window.finishDiscovery([]));
  await page.waitForFunction(()=>document.querySelector('#main').dataset.page==='calculator');
  assert.deepEqual(errors,[]);
  assert.deepEqual(calls.sort(),['app_version','discover_saves'],'startup does not launch advisory analysis');
  await page.reload();
  await page.evaluate(()=>window.failDiscovery('Save folder unavailable'));
  await page.waitForFunction(()=>document.querySelector('#toast').textContent.includes('Save folder unavailable'));
  assert(await page.locator('#welcome-calculator').isEnabled());
  assert.deepEqual(errors,[]);
  console.log('Startup: pending and failed save discovery leave the welcome screen usable; no automatic analysis.');
 } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
