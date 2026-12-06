const path=require('node:path'),{pathToFileURL}=require('node:url'),{execFileSync}=require('node:child_process'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const source=path.resolve('test-output/dlc3_single_1.original'),example=n=>path.resolve('src-tauri/target/release/examples/'+n+'.exe');
const initial=JSON.parse(execFileSync(example('preview_action'),[source],{encoding:'utf8',maxBuffer:4*1024*1024}));
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1440,height:900}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',async(name,args)=>{
  if(name==='app_version')return '0.12.1';if(name==='discover_saves')return [];
  if(name==='calculate_play')return JSON.parse(execFileSync(example('calculate_play'),[],{input:JSON.stringify(args.scene),encoding:'utf8'}));
  if(name==='read_live_match'){const live=JSON.parse(require('node:fs').readFileSync('test-output/live-match-snapshot.json','utf8').replace(/^\uFEFF/,''));assert.ok(live.scene.weather&&live.scene.players.every(p=>Number.isFinite(p.energy)&&Number.isFinite(p.max_energy)),'live fixture must include imported conditions');return live;}
  throw Error('Unexpected command '+name);
 });
 await page.addInitScript(()=>{window.__TAURI__={core:{invoke:(name,args)=>window.backendCall(name,args)}};});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(f=>{state.save=structuredClone(f);state.original=structuredClone(f);state.page='calculator';render();},initial);
 await page.waitForFunction(()=>calc.analysis?.legal===true);
 await page.locator('[data-calc-player="2"]').focus();await page.keyboard.press('ArrowUp');await page.keyboard.press('ArrowUp');assert.equal(await page.evaluate(()=>calc.scene.players.find(p=>p.id===2).y),1,'keyboard focus survives rerenders');
 await page.locator('[data-calc-preset="shot"]').click();await page.waitForTimeout(200);
 const svg=await page.locator('#calculator-svg').boundingBox();const scale=Math.min(svg.width/744,svg.height/304),ox=svg.x+(svg.width-744*scale)/2,oy=svg.y+(svg.height-304*scale)/2;await page.mouse.move(ox+522*scale,oy+152*scale);await page.mouse.down();await page.mouse.move(ox+522*scale,oy+192*scale,{steps:5});await page.mouse.up();assert.equal(await page.evaluate(()=>calc.scene.players.find(p=>p.id===2).y),4,'drag moves player');await page.locator('[data-calc-preset="shot"]').click();await page.waitForTimeout(200);

 // Occupied opponent targets support dribbling, but never lofted passes.
 await page.locator('[data-calc-player="4"]').click();await page.waitForFunction(()=>calc.analysis?.legal&&calc.scene.action==='dribble');
 assert.equal(await page.locator('[data-calc-play="dribble"]').count(),1);
 assert.ok(await page.evaluate(()=>calc.analysis.contests.some(c=>c.players.includes(4))));
 await page.locator('[data-calc-preset="pass"]').click();await page.locator('[data-calc-player="5"]').click();
 assert.equal(await page.locator('[data-calc-play="lofted"]').count(),0);
 await page.locator('#calc-action').selectOption('lofted');await page.waitForFunction(()=>calc.analysis?.legal===false);
 assert.match(await page.locator('#calc-summary').textContent(),/require a teammate/);
 await page.locator('[data-calc-player="2"]').click();await page.waitForFunction(()=>calc.analysis?.legal);
 assert.equal(await page.locator('[data-calc-play="lofted"]').count(),1);
 await page.locator('[data-calc-tile="9,1"]').click();await page.waitForFunction(()=>calc.analysis?.legal===false);
 assert.equal(await page.locator('[data-calc-play="lofted"]').count(),0);
 await page.locator('[data-calc-preset="shot"]').click();await page.waitForFunction(()=>calc.analysis?.legal);

 // Ordinary and held left clicks select targets, never merely an inspector row.
 await page.evaluate(()=>calculateScene());await page.locator('[data-calc-player="3"]').click({delay:250});
 assert.deepEqual(await page.evaluate(()=>calc.scene.target),[7,1]);assert.equal(await page.evaluate(()=>calc.scene.actor),2);assert.equal(await page.evaluate(()=>calc.scene.action),'pass');
 assert.ok(await page.locator('.calc-target-menu').isVisible());await page.locator('[data-calc-play="pass"]').click();
 await page.locator('[data-calc-tile="9,4"]').click();assert.equal(await page.evaluate(()=>calc.scene.action),'dribble');assert.deepEqual(await page.evaluate(()=>calc.scene.target),[9,4]);await page.locator('[data-calc-play="dribble"]').click();
 await page.locator('[data-calc-player="6"]').click();await page.waitForFunction(()=>calc.analysis?.legal);await page.screenshot({path:'test-output/calculator-target-menu.png'});assert.equal(await page.evaluate(()=>calc.scene.action),'precision');await page.locator('[data-calc-play="power"]').click();assert.equal(await page.evaluate(()=>calc.scene.action),'power');
 await page.locator('[data-calc-player="4"]').click({button:'right'});assert.equal(await page.evaluate(()=>calc.selected),4);assert.deepEqual(await page.evaluate(()=>calc.scene.target),[11,3]);
 await page.locator('#calc-player').selectOption('4');await page.locator('#calc-ball').click();await page.waitForFunction(()=>calc.analysis?.legal);assert.equal(await page.evaluate(()=>calc.scene.actor),4);assert.equal(await page.evaluate(()=>calc.scene.ball),4);await page.locator('[data-calc-preset="pass"]').click();await page.locator('[name="energy"]').fill('25');await page.locator('#calc-weather').selectOption('rain');
 await page.waitForFunction(()=>Math.abs((calc.analysis?.effective_attributes?.[3]?.[1]??Infinity)-22.5)<0.00001);assert.equal(await page.locator('[name="energy-range"]').inputValue(),'25');
 for(const weather of ['normal','hot','snow']){await page.locator('#calc-weather').selectOption(weather);await page.waitForFunction(()=>Math.abs((calc.analysis?.effective_attributes?.[3]?.[1]??Infinity)-37.5)<0.00001);}
 await page.locator('[data-calc-preset="shot"]').click();await page.waitForFunction(()=>calc.analysis?.legal);
 const saved=await page.evaluate(()=>JSON.stringify(state.save));
 await page.locator('[name="attribute-0"]').fill('120');await page.waitForFunction(()=>calc.analysis?.contests?.[0]?.attack===59);
 await page.locator('[data-calc-preset="tackle"]').click();await page.waitForFunction(()=>calc.analysis?.outcomes?.[0]?.label==='Ball won');
 assert.ok(await page.evaluate(()=>Math.abs(calc.analysis.outcomes.reduce((s,o)=>s+o.probability,0)-1)<1e-12));
 await page.locator('[data-calc-preset="pass"]').click();await page.waitForFunction(()=>calc.analysis?.legal);
 await page.locator('[data-calc-panel="setup"]').click();await page.locator('#calc-import-player').selectOption(String(initial.players[0].id));await page.waitForTimeout(200);
 assert.equal(await page.evaluate(()=>JSON.stringify(state.save)),saved,'scenario never edits save');
 await page.locator('[data-calc-preset="shot"]').click();await page.locator('[data-calc-panel="player"]').click();await page.waitForTimeout(300);
 for(const [width,height] of [[1440,900],[1366,768],[1050,720]]){
  await page.setViewportSize({width,height});await page.screenshot({path:`test-output/calculator-${width}.png`});
  assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'calculator fits '+width);console.log('Layout',width,height,await page.evaluate(()=>({doc:[document.documentElement.scrollWidth,document.documentElement.scrollHeight],main:[document.querySelector('main').clientHeight,document.querySelector('main').scrollHeight],side:document.querySelector('.calculator-player').getBoundingClientRect().toJSON()})));
 }
 await page.setViewportSize({width:1440,height:900});
 if(process.env.TEST_LIVE){await page.locator('#calc-live').click();await page.waitForFunction(()=>calc.source.startsWith('Live match'),null,{timeout:30000});assert.equal(await page.evaluate(()=>calc.scene.players.length),22);await page.waitForFunction(()=>calc.analysis?.legal&&calc.analysis.outcomes[0].label==='Pass completed');await page.screenshot({path:'test-output/calculator-live.png'});await page.setViewportSize({width:1050,height:720});assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'live board fits smallest window');}
 await page.evaluate(()=>{state.save=null;state.page='calculator';render();});assert.equal(await page.locator('#nav').isVisible(),false);assert.equal(await page.locator('#calculator-svg').isVisible(),true);assert.deepEqual(errors,[]);console.log('Calculator flow passed: native left-click target flow, delayed clicks, target play menu, right-click inspection, drag/keyboard setup, energy/weather calculations, live snapshot, save isolation and layouts.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exit(1);});
