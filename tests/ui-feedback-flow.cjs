const path=require('node:path'),{pathToFileURL}=require('node:url'),{execFileSync}=require('node:child_process'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const example=n=>path.resolve('src-tauri/target/release/examples/'+n+'.exe');
const initial=JSON.parse(execFileSync(example('preview_action'),[path.resolve('test-output/dlc3_single_1.original')],{encoding:'utf8',maxBuffer:4*1024*1024}));
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1440,height:900}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 let reads=0,fail=false,onDisk=structuredClone(initial);onDisk.resources.money+=100;
 await page.exposeFunction('backendCall',async(name,args)=>{
  if(name==='app_version')return '0.14.0';if(name==='discover_saves')return [];if(name==='load_visuals')return {logo:null,portraits:{}};
  if(name==='open_save'){assert.equal(args.path,initial.path);reads++;if(fail)throw Error('File is temporarily unavailable');return structuredClone(onDisk);}
  if(name==='calculate_play')return JSON.parse(execFileSync(example('calculate_play'),[],{input:JSON.stringify(args.scene),encoding:'utf8'}));
  throw Error('Unexpected command '+name);
 });
 await page.addInitScript(()=>{window.__TAURI__={core:{invoke:(name,args)=>window.backendCall(name,args)}};});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 assert.equal(await page.locator('#reload-button').isVisible(),false);
 await page.evaluate(f=>{state.save=structuredClone(f);state.original=structuredClone(f);state.page='squad';render();},initial);
 assert.equal(await page.locator('#reload-button').isVisible(),true);await page.locator('#reload-button').click();await page.waitForFunction(m=>state.save.resources.money===m,onDisk.resources.money);
 assert.equal(reads,1);assert.equal(await page.evaluate(()=>state.page),'squad');
 await page.evaluate(()=>{state.save.resources.fans++;render();});await page.locator('#reload-button').click();assert.equal(await page.locator('#confirm-dialog').isVisible(),true);assert.match(await page.locator('#confirm-dialog').textContent(),/Reloading reads the current file/);await page.locator('#keep-editing').click();assert.ok(await page.evaluate(()=>dirtyCount()>0));assert.equal(reads,1);
 fail=true;await page.locator('#reload-button').click();await page.locator('#discard-open').click();await page.waitForFunction(()=>!state.busy);assert.ok(await page.evaluate(()=>dirtyCount()>0),'failed reload retains staged edits');
 fail=false;await page.locator('#reload-button').click();await page.locator('#discard-open').click();await page.waitForFunction(()=>dirtyCount()===0);assert.equal(reads,3);
 assert.equal(await page.locator('#nav .nav-icon').count(),9);assert.ok(await page.locator('#nav .nav-icon').evaluateAll(icons=>icons.every(e=>e.textContent.trim()||e.querySelector('img')?.complete)));assert.equal(await page.locator('#nav .nav-icon img').count(),3);
 await page.evaluate(()=>{state.page='calculator';calculatorPreset('shot');render();});await page.waitForFunction(()=>calc.analysis?.legal);
 assert.equal(await page.locator('[data-penalty-area=home]').getAttribute('width'),'120');assert.equal(await page.locator('[data-penalty-area=home]').getAttribute('height'),'120');assert.equal(await page.locator('.calc-goal-area').first().getAttribute('height'),'40');
 assert.equal(await page.locator('[data-calc-effect]').count(),await page.evaluate(()=>calc.analysis.contests.length));assert.deepEqual(await page.evaluate(()=>calc.analysis.contests[0].tile),[9,3]);
 await page.locator('[data-calc-player="5"]').hover();assert.equal(await page.locator('[data-calc-effect="0"]').evaluate(e=>e.classList.contains('emphasis')),true);assert.match(await page.locator('#calc-hover-info').textContent(),/Interception contributor/);await page.screenshot({path:'test-output/calculator-interception-feedback.png'});
 await page.locator('[data-calc-panel="results"]').click();await page.waitForFunction(()=>calc.analysis?.legal);await page.locator('.calc-outcome-row[data-calc-contest="0"]').hover();assert.equal(await page.locator('[data-calc-effect="0"]').evaluate(e=>e.classList.contains('emphasis')),true);
 await page.locator('[data-calc-preset="air"]').click();await page.waitForFunction(()=>calc.analysis?.legal);assert.equal(await page.locator('.calc-air-effect').count(),1);assert.equal(await page.locator('[data-air-player]').count(),2);await page.screenshot({path:'test-output/calculator-aerial-preview.png'});
 await page.locator('[data-calc-preset="skill"]').click();await page.waitForFunction(()=>!!calc.analysis);assert.equal(await page.locator('.calc-skill-effect').count(),1);assert.match(await page.locator('#calc-summary').textContent(),/skill outcome odds unavailable/);assert.equal(await page.locator('#calc-summary .calc-stacked-bar').count(),0);
 await page.locator('[data-calc-panel="abilities"]').click();await page.locator('[data-calc-ability="skill_cannon_kick"]').fill('3');await page.locator('[data-calc-ability="skill_cannon_kick"]').press('Tab');await page.waitForFunction(()=>calc.scene.players.find(p=>p.id===2).abilities.skill_cannon_kick===3);await page.screenshot({path:'test-output/calculator-skill-preview.png'});
 for(const preset of ['shot','air','skill'])for(const [width,height]of [[1366,768],[1050,720]]){
  await page.evaluate(preset=>{calculatorPreset(preset);calc.panel=preset==='skill'?'abilities':'player';render();},preset);await page.setViewportSize({width,height});await page.waitForFunction(()=>!!calc.analysis);
  assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),preset+' fits '+width);
 }
 assert.deepEqual(errors,[]);console.log('UI feedback checks passed: reload/cancel/failure safety, colorful navigation, penalty dimensions, backend-linked interceptions, cross-highlighting, aerial and skill previews, and compact layouts.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exit(1);});
