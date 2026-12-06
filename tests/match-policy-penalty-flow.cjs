const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {spawn,execFileSync}=require('child_process'),{createInterface}=require('readline'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const clone=x=>JSON.parse(JSON.stringify(x));
const proof=JSON.parse(fs.readFileSync('test-output/match-policy-final-japan-parity.json','utf8'));
const aim=proof.samples.find(s=>s.tags.includes('action:penalty_aim')),defend=proof.samples.find(s=>s.tags.includes('action:penalty_defend'));
assert(aim&&defend);const weights=JSON.parse(fs.readFileSync('src-tauri/data/penalty.json','utf8')).select;
function live(sample){
 const r=sample.request,p=r.context.restarts.find(r=>r.phase?.kind==='penalty').phase,n=p.penalty;
 return {scene:clone(r.scene),draw_snapshot:clone(r.snapshot),contact_context:clone(r.context),native_ai_snapshot:clone(r.native_ai_snapshot),
  source:'Verified penalty checkpoint',notices:[],penalty_readout:{shootout:false,stage:p.move_count===0?1:2,kick_team:p.kick_team,active_team:p.active_team,
   taker:n.taker,keeper:n.keeper,shooter_cell:n.fw_select,keeper_cell:n.gk_select,blocked:false,ai_teams:r.snapshot.human.map(h=>!h),
   ai_generator:clone(r.native_ai_snapshot.generator),select_weights:weights,home_team:0,scores:null,markers:null,round:0,sudden_death:false}};
}
const native=spawn(path.resolve('test-output/match-policy-final-verified-session.exe'),[],{stdio:['pipe','pipe','pipe'],windowsHide:true});
const pending=[];let stderr='';native.stderr.on('data',d=>stderr+=d);
createInterface({input:native.stdout}).on('line',line=>{const q=pending.shift(),v=JSON.parse(line);if(v.Err)q.reject(Error(v.Err));else q.resolve(v.Ok);});
const evaluate=input=>new Promise((resolve,reject)=>{pending.push({resolve,reject});native.stdin.write(JSON.stringify(input)+'\n');});
native.on('exit',code=>{while(pending.length)pending.shift().reject(Error(`Native ${code}: ${stderr}`));});
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:1100}});page.setDefaultTimeout(120000);
  let active=live(defend),policyCalls=0,reads=0,switchAt=0;const errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.exposeFunction('backendCall',async(name,args)=>{
   if(name==='app_version')return 'test';if(name==='discover_saves')return [];
   if(name==='read_live_match'){reads++;if(reads===switchAt)active=live(aim);return clone(active);}
   if(name==='forecast_penalty')return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/forecast_penalty.exe'),[],
    {input:JSON.stringify(args),encoding:'utf8',windowsHide:true}));
   if(name==='evaluate_match_policy'){policyCalls++;return evaluate(args);}
   if(name==='calculate_play')return {legal:false,reason:'Penalty test'};
   throw Error(name);
  });
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.evaluate(({plan,clubs})=>{state.page='calculator';calc.matchPlan={plan,clubs,requestedPriority:'balanced',last:{clock:{period:1,time:0},key:'prior',action:'end_turn',allowEndTurn:true}};render();},{plan:aim.request.plan,clubs:aim.request.clubs});
  await page.locator('#calc-evaluate').click();await page.waitForFunction(()=>!calc.searchBusy&&!!calc.penaltyAdvice);
  assert.equal(reads,2);assert.equal(policyCalls,1,'Penalty handling must not run a second generic policy request');
  assert.equal(await page.evaluate(()=>calc.penaltyAdvice.recommended_cell),defend.advice.lines[0].steps[0].restart_choice.cell);
  assert.match(await page.locator('.penalty-guidance').textContent(),/Match plan:/);
  assert.equal(await page.evaluate(()=>calc.matchPlan.last),null);
  assert.deepEqual(await page.evaluate(()=>calc.nativeAiSnapshot),active.native_ai_snapshot);
  assert(await page.locator('.calc-match-plan').isVisible());
  // Change the capture during the verification read: retry the new penalty,
  // never leave the prior keeper decision on the shooting screen.
  switchAt=reads+2;await page.locator('#penalty-refresh').click();await page.waitForFunction(()=>!calc.searchBusy&&calc.penaltyAdvice?.shooting===true);
  assert.equal(reads,5);assert.equal(policyCalls,3);
  assert.equal(await page.evaluate(()=>calc.penaltyAdvice.recommended_cell),aim.advice.lines[0].steps[0].restart_choice.cell);
  assert.deepEqual(await page.evaluate(()=>calc.nativeAiSnapshot),active.native_ai_snapshot,'Penalty refresh must replace private AI memory');
  await page.screenshot({path:'test-output/match-policy-penalty-aim.png',fullPage:true});
  const before=policyCalls;active=live(aim);active.native_ai_snapshot=null;
  await page.locator('#penalty-refresh').click();await page.waitForFunction(()=>!calc.searchBusy&&!!calc.penaltyError);
  assert.equal(policyCalls,before);assert.equal(await page.locator('.penalty-target.recommended').count(),0);
  assert.match(await page.locator('.penalty-guidance').textContent(),/Refresh.*capture/);
  await page.locator('#calc-stop-match-plan').click();await page.waitForFunction(()=>!!calc.penaltyAdvice);
  assert.equal(await page.evaluate(()=>calc.matchPlan),null);assert.equal(policyCalls,before);
  // A shootout uses the same dedicated predictor as the simulation's series.
  active=live(aim);active.penalty_readout.shootout=true;active.penalty_readout.scores=[0,0];active.penalty_readout.markers=[[],[]];active.penalty_readout.round=1;
  await page.evaluate(({plan,clubs})=>{calc.matchPlan={plan,clubs,requestedPriority:'balanced',last:null};},{plan:aim.request.plan,clubs:aim.request.clubs});
  await page.locator('#penalty-refresh').click();await page.waitForFunction(()=>!calc.searchBusy&&calc.penaltyAdvice?.shootout===true);
  assert.equal(policyCalls,before);assert(await page.locator('.calc-match-plan').isVisible());
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
  assert.deepEqual(errors,[]);
  console.log('PASS: current-RNG aim/dive agrees with followed policy, distinct equivalent aims stay aligned, fresh AI state on refresh, no duplicate search, missing-capture rejection, stop-to-immediate advice, shootout shared predictor, preserved plan and no writes.');
 }finally{await browser.close();native.stdin.end();}
})().catch(e=>{console.error(e);native.kill();process.exitCode=1;});
