const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {spawn}=require('child_process'),{createInterface}=require('readline'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const clone=x=>JSON.parse(JSON.stringify(x));
const prefix=process.env.MATCH_POLICY_PROOF_PREFIX||'match-policy-final';
const proof=JSON.parse(fs.readFileSync(`test-output/${prefix}-canada-parity.json`,'utf8'));
const chosen=proof.samples.find(s=>s.tags.includes('health_changed_choice')&&s.request.allow_end_turn);
assert(chosen,'Verify a real health-changing decision, not just a kickoff');
const second=proof.samples.find(s=>s.tags.includes('period2')&&s.request.allow_end_turn);assert(second);
const response=JSON.parse(fs.readFileSync(`test-output/${prefix}-saved-response.json`,'utf8'));
const savedRequest=JSON.parse(fs.readFileSync(`test-output/${prefix}-saved-request.json`,'utf8'));
const catalog=JSON.parse(fs.readFileSync(`test-output/${prefix}-saved-catalog.json`,'utf8'));
const native=spawn(path.resolve('test-output/match-policy-final-verified-session.exe'),[],{stdio:['pipe','pipe','pipe'],windowsHide:true});
let stderr='';const pending=[];native.stderr.on('data',d=>stderr+=d);
createInterface({input:native.stdout}).on('line',line=>{const q=pending.shift(),v=JSON.parse(line);if(v.Err)q.reject(Error(v.Err));else q.resolve(v.Ok);});
native.on('exit',code=>{while(pending.length)pending.shift().reject(Error(`Native ${code}: ${stderr}`));});
const evaluate=input=>new Promise((resolve,reject)=>{pending.push({resolve,reject});native.stdin.write(JSON.stringify(input)+'\n');});
const live=s=>({scene:clone(s.request.scene),draw_snapshot:clone(s.request.snapshot),contact_context:clone(s.request.context),
 native_ai_snapshot:clone(s.request.native_ai_snapshot),source:'Verified virtual checkpoint',notices:[]});
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:1000}});page.setDefaultTimeout(120000);
  let active=live(chosen),last,reads=0,evals=0,legacy=0,hold=false,release,arrived=false;const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.exposeFunction('backendCall',async(name,args)=>{
   if(name==='app_version')return 'test';if(name==='discover_saves')return [];
   if(name==='read_live_match'){reads++;return clone(active);}
   if(name==='calculate_play')return {legal:false,reason:'Policy UI fixture'};
   if(name==='advise_saved_preparation'){
    assert.equal(args.request.health_candidate,true);assert.equal(args.request.seeds.tour,0);
    assert.deepEqual(args.request.teams,savedRequest.teams);return clone(response);
   }
   if(name==='evaluate_match_policy'){
    evals++;arrived=true;assert.deepEqual(args.plan.policy,response.advice.selected.strategy.policy);
    assert.deepEqual(args.plan.objectives,response.advice.selected.strategy.objectives);
    assert.deepEqual(args.plan.management,response.advice.selected.strategy.management);
    assert.deepEqual(args.nativeAiSnapshot,active.native_ai_snapshot);
    if(hold)await new Promise(resolve=>release=resolve);
    last=await evaluate(args);return last;
   }
   if(name==='evaluate_turn'){legacy++;return {...clone(chosen.advice),match_policy:false};}
   throw Error(name);
  });
  await page.addInitScript(()=>{localStorage.clear();window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}};});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.evaluate(({catalog,request})=>{
   state.page='calculator';state.original={team:'Loaded campaign',file_name:'immutable backup'};
   calc.preparationMode='save';calc.savedPreparation={catalog,revision:1,busy:false,draft:{home:request.teams[0],away:request.teams[1],
    country:'',priority:'balanced',manager_decisions:true,action_seed:request.seeds.action_seed,global_seed:request.seeds.global_seed,
    tour:0,weather:'normal',competition:'main_cup',league:'saved',setup_open:true,
    cup:{format:'single',round:'final',away_goals:false,prior_home:0,prior_away:0,teams:4,played:5,home_points:0,away_points:0}}};render();
  },{catalog,request:savedRequest});
  assert.equal(await page.locator('#calc-save-tour').getAttribute('min'),'0');
  await page.locator('#calc-save-plan-form button[type=submit]').click();await page.waitForFunction(()=>!calc.searchBusy);
  await page.locator('#calc-follow-match-plan').click();
  assert.equal(await page.evaluate(()=>calc.searchPriority),'balanced','Preserve the requested match objective, independently of the selected move policy');
  assert(await page.locator('.calc-match-plan').isVisible(),'Plan remains visible before the first live read');
  assert.match(await page.locator('.calc-match-plan').textContent(),/Balanced plan.*Positional XP moves/);
  assert.match(await page.locator('.calc-match-plan').textContent(),/Health-aware native response review/);
  await page.getByText('Preparation checklist',{exact:true}).click();
  assert.equal(await page.locator('.calc-match-plan-checklist li').count(),11);
  assert.equal(await page.locator('.calc-match-plan-checklist li b').first().textContent(),'A4');
  await page.getByText('Preparation checklist',{exact:true}).click();
  await page.locator('#calc-evaluate').click();await page.waitForFunction(()=>!calc.searchBusy&&!!calc.recommendations);
  assert.equal(evals,1);assert.equal(legacy,0);assert.equal(reads,2);
  assert.deepEqual(last.lines[0].steps,chosen.advice.lines[0].steps);
  assert.match(await page.locator('.calc-advice-line summary').first().textContent(),/Next match-plan decision/);
  await page.locator('#calc-evaluate').click();await page.waitForFunction(()=>!calc.searchBusy);assert(last.cache_hit);
  for(const width of [1366,1050]){
   await page.setViewportSize({width,height:1000});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   await page.screenshot({path:`test-output/match-policy-live-${width}.png`,fullPage:true});
  }
  active=live(second);await page.locator('#calc-evaluate').click();await page.waitForFunction(()=>!calc.searchBusy);
  assert.deepEqual(last.lines[0].steps,second.advice.lines[0].steps);assert(await page.evaluate(()=>!!calc.matchPlan));
  assert.equal(last.human_team,second.advice.human_team);
  await page.getByText('Preparation checklist',{exact:true}).click();
  assert.equal(await page.locator('.calc-match-plan-checklist li b').first().textContent(),'L4');
  await page.getByText('Preparation checklist',{exact:true}).click();
  // A completed refresh carries the whole policy, even after the side swap.
  await page.locator('#calc-stop-match-plan').click();assert.equal(await page.evaluate(()=>calc.matchPlan),null);
  await page.locator('#calc-evaluate').click();await page.waitForFunction(()=>!calc.searchBusy);assert.equal(legacy,1);
  const activate=()=>page.evaluate(({advice,clubs})=>{calc.matchPlan={plan:clone(advice.selected.strategy),clubs,requestedPriority:'balanced',last:null};calc.searchPriority=advice.selected.strategy.policy.priority;calc.recommendations=null;render();},
   {advice:response.advice,clubs:chosen.request.clubs});
  active=live(chosen);await activate();await page.locator('#calc-evaluate').click();await page.waitForFunction(()=>!calc.searchBusy);
  let checkedCalls=evals;assert(active.contact_context.game.duration>1);active.contact_context.game.duration-=1;
  await page.locator('#calc-evaluate').click();await page.waitForFunction(()=>!calc.searchBusy);
  assert.equal(evals,checkedCalls);assert.equal(await page.evaluate(()=>calc.matchPlan),null,'An observed clock rollback stops the plan');
  active=live(chosen);await activate();active.native_ai_snapshot=null;
  await page.locator('#calc-evaluate').click();await page.waitForFunction(()=>!calc.searchBusy);
  assert.equal(evals,checkedCalls);assert.equal(await page.evaluate(()=>calc.recommendations),null,'Missing opponent memory must not reuse a prior answer');
  await activate();const before=evals;active=live(chosen);
  active.contact_context.restarts[0].roster.team_fields.find(([k])=>k==='name')[1].value='A different club';
  await page.locator('#calc-evaluate').click();await page.waitForFunction(()=>!calc.searchBusy);
  assert.equal(evals,before);assert.equal(legacy,1);assert.equal(await page.evaluate(()=>calc.matchPlan),null);
  active=live(chosen);await activate();hold=true;arrived=false;
  await page.locator('#calc-evaluate').click();
  while(!arrived)await new Promise(resolve=>setTimeout(resolve,20));
  await page.locator('#calc-search-priority').selectOption('win');release();hold=false;
  await page.waitForFunction(()=>!calc.searchBusy);assert.equal(await page.evaluate(()=>calc.recommendations),null);
  assert.equal(await page.evaluate(()=>calc.matchPlan),null);
  // The same stalled capture keeps its guard choice; a new play/time resets it.
  assert.deepEqual(await page.evaluate(()=>{
   const c={context:{game:{duration:5},turn_state:{period:1,duration_base:0}}};
   const p={last:{clock:{period:1,time:5},key:'same',action:'end_turn',allowEndTurn:true}};
   const a=calculatorMatchPlanAllowsEndTurn(p,c,'same'),b=calculatorMatchPlanAllowsEndTurn(p,c,'changed');
   p.last.allowEndTurn=false;const d=calculatorMatchPlanAllowsEndTurn(p,c,'same');
   p.last.action='substitute';const e=calculatorMatchPlanAllowsEndTurn(p,c,'changed');
   c.context.game.duration=7;return [a,b,d,e,calculatorMatchPlanAllowsEndTurn(p,c,'changed')];
  }),[true,false,false,true,true]);
  const trajectories=['canada','japan','brazil','away'].map(n=>JSON.parse(fs.readFileSync(`test-output/${prefix}-${n}-parity.json`,'utf8')).rows);
  const mismatches=await page.evaluate(trajectories=>trajectories.flatMap((rows,game)=>{
   const p={last:null},issues=[];
   for(const row of rows){
    const captured={context:{game:{duration:row.minute},turn_state:{period:row.period,duration_base:0}}};
    const allowed=calculatorMatchPlanAllowsEndTurn(p,captured,row.state_key);
    if(allowed!==row.allow_end_turn)issues.push({game,minute:row.minute,action:row.action,allowed,expected:row.allow_end_turn});
    p.last={clock:calculatorMatchPlanClock(captured.context),key:row.state_key,action:row.action,allowEndTurn:allowed};
   }
   return issues;
  }),trajectories);assert.deepEqual(mismatches,[],'Live cycle control must match every tested simulator boundary');
  await activate();await page.evaluate(()=>{calc.matchPlan.clubs.human='<img src=x onerror=alert(1)>';render();});
  assert.equal(await page.locator('.calc-match-plan img').count(),0);
  assert.match(await page.locator('.calc-match-plan').textContent(),/<img src=x/);
  assert.deepEqual(errors,[]);
  console.log('PASS: saved health plan → current-RNG live policy; full settings/management, actual health-changing step, cold/warm cache, halftime side swap, stop/manual priority, club rejection, stale-policy race, cycle guard, escaping and 1366/1050 layouts. No game or save writes.');
 }finally{await browser.close();native.stdin.end();}
})().catch(e=>{console.error(e);native.kill();process.exitCode=1;});
