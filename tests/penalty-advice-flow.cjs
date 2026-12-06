const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const base=JSON.parse(fs.readFileSync('test-output/penalty-readout-live.json','utf8'));
function backend(n,a){return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+n+'.exe'),[],{input:JSON.stringify(n==='calculate_play'?a.scene:a),encoding:'utf8',maxBuffer:30*1024*1024}));}
function fixture(defending=false,shootout=false){
 const live=structuredClone(base),s=live.scene;
 const taker=s.players.find(p=>p.team===0&&p.id!==1),keeper=s.players.find(p=>p.team===1);
 live.draw_snapshot.human=defending?[false,true]:[true,false];
 live.penalty_readout={shootout,stage:defending?2:1,kick_team:0,active_team:defending?1:0,taker:taker.id,keeper:keeper.id,shooter_cell:defending?4:null,keeper_cell:null,blocked:false,ai_teams:defending?[true,false]:[false,true],ai_generator:structuredClone(live.draw_snapshot.generator),select_weights:[15,21,18,13,18,15],home_team:0,scores:shootout?[3,2]:null,markers:shootout?[[1,1,2,1,0],[1,2,1,0,0]]:null,round:4,sudden_death:false};
 return live;
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.FTAG_TEST_BROWSER,headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];let live=fixture(),calls=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.exposeFunction('backendCall',(n,a)=>{calls.push(n);if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='read_live_match')return live;if(['forecast_penalty','calculate_play','forecast_play','forecast_draws'].includes(n))return backend(n,a);throw Error(n);});
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.evaluate(()=>{state.page='calculator';render();});await page.evaluate(()=>readCalculatorLive());
  assert.equal(await page.locator('.penalty-target').count(),6);assert.match(await page.locator('.penalty-role').textContent(),/YOUR KICK/);
  assert.equal(await page.locator('.penalty-target.recommended').count(),1);assert.equal(await page.locator('.penalty-ai').count(),1);
  const initial=await page.evaluate(()=>JSON.stringify({scene:calc.scene,snapshot:calc.drawSnapshot,penalty:calc.penaltyReadout}));
  await page.locator('[data-penalty-target="5"]').click();assert.match(await page.locator('.penalty-inspect').textContent(),/Upper right/);
  assert.equal(await page.evaluate(()=>JSON.stringify({scene:calc.scene,snapshot:calc.drawSnapshot,penalty:calc.penaltyReadout})),initial);
  await page.screenshot({path:'test-output/penalty-aim-ui.png'});
  live=fixture(true,true);await page.locator('#penalty-refresh').click();await page.waitForSelector('.penalty-scoreboard');
  assert.match(await page.locator('.penalty-role').textContent(),/YOUR GOALKEEPER/);assert.match(await page.locator('.penalty-score').textContent(),/3 : 2/);
  assert.equal(await page.locator('.penalty-mark').count(),10);assert.equal(await page.locator('.penalty-target.recommended').getAttribute('data-penalty-target'),'4');
  assert.match(await page.locator('.penalty-guidance').textContent(),/Captured shooting target/);
  const layout=await page.evaluate(()=>({width:document.documentElement.scrollWidth,view:innerWidth,bottom:document.querySelector('.penalty-workspace').getBoundingClientRect().bottom,height:innerHeight}));
  assert(layout.width<=layout.view&&layout.bottom<=layout.height,JSON.stringify(layout));
  await page.screenshot({path:'test-output/penalty-shootout-ui.png'});
  await page.setViewportSize({width:1280,height:720});
  const compact=await page.locator('.penalty-workspace').boundingBox(),footer=await page.locator('footer').boundingBox();assert(compact.y+compact.height<=footer.y,JSON.stringify({compact,footer}));
  live.penalty_readout.sudden_death=true;await page.locator('#penalty-refresh').click();await page.waitForFunction(()=>document.querySelector('.penalty-score')?.textContent.includes('Sudden death'));
  await page.screenshot({path:'test-output/penalty-shootout-compact-ui.png'});
  await page.locator('#penalty-board').click();await page.waitForSelector('#calc-pitch');await page.locator('#penalty-open').click();await page.waitForSelector('.penalty-workspace');
  live.penalty_readout.blocked=true;await page.locator('#penalty-refresh').click();await page.waitForFunction(()=>!!calc.penaltyError);
  assert.match(await page.locator('.penalty-guidance').textContent(),/injured/);assert.equal(await page.locator('.penalty-target.recommended').count(),0);
  live.penalty_readout=null;await page.locator('#penalty-refresh').click();await page.waitForSelector('#calc-pitch');
  assert.deepEqual(errors,[]);assert(!calls.some(n=>/^(write|save|apply|inject)/.test(n)));
  console.log('PASS: native backend aim/dive predictions, goal orientation, shootout scores and markers, non-mutating target selection, refresh, injury guard, board toggle and 1366×768 layout');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
