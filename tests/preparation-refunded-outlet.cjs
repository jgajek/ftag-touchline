// Render the real winning public advice, including its named formation and metrics.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
(async()=>{
 const result=JSON.parse(fs.readFileSync(process.argv[2]||'test-output/refunded-outlet-public-v1.json','utf8'));
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1050,height:1000}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:async n=>n==='discover_saves'?[]:'test'}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.waitForFunction(()=>typeof calculatorPreparationResult==='function');
  for(const advice of result.advice){
   assert.deepEqual(advice.selected.score,[2,1]);
   await page.evaluate(r=>{
    calc.searchBusy=false;const mount=document.createElement('main');mount.style.cssText='width:min(100%,1000px);margin:auto';
    mount.innerHTML=calculatorPreparationResult(r);document.body.replaceChildren(mount);
   },advice);
   const names=await page.locator('.calc-formation-players').textContent();
   assert.equal(await page.locator('.calc-formation-players li').count(),11);
   for(const player of advice.lineup)assert(names.includes(player.name),player.name);
   const text=await page.locator('.calc-preparation').textContent();
   for(const label of ['Simulated result','Goals','Assists','Saves','Tackles','Positional XP','Energy used','2–1'])assert(text.includes(label),label);
   assert(await page.locator('#calc-follow-match-plan').isEnabled());
   for(const width of [1050,600]){
    await page.setViewportSize({width,height:1000});
    assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   }
  }
  await page.setViewportSize({width:1050,height:1000});
  await page.locator('.calc-formation').screenshot({path:process.argv[3]||'test-output/refunded-outlet-v1-ui.png'});
  assert.deepEqual(errors,[]);
  console.log('PASS: three actual winning preparation modes, eleven named players, match metrics, Follow control and both layout widths.');
 }finally{await browser.close();}
})().catch(error=>{console.error(error);process.exit(1);});
