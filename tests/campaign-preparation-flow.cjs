// Browser wiring contracts with a mocked read-only backend. These do not
// establish fresh native planning capture or paid-talk timing parity.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const clone=v=>JSON.parse(JSON.stringify(v));
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
const snapshot=read('test-output/saved-preparation-snapshot.json');
const saved=read('test-output/saved-preparation-response.json');
const modes=['completed match','same formation tactics','home','away follow','no save','active match','manager changed','reread','failed reread',
 'wrong token','wrong fingerprint','save changed','view changed','draft changed','manager optout','formation review','paid talk',
 'reserves refinement','broad refinement','coordinated refinement'];
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{for(const mode of modes){
  const page=await browser.newPage({viewport:{width:1366,height:900}}),errors=[],calls=[],requests=[];
  let release,reads=0;
  page.on('pageerror',e=>errors.push(e.message));
  const fixture={competition:'amateur',date:{year:2026,month:7,day:19},round:{kind:'number',value:0},
   human_home:mode!=='away follow',league_round:0,weather:'normal',cup:null};
  const capture={capture:'observed-1',fingerprint:'loaded-save',club:saved.advice.club,opponent:saved.advice.opponent,
   date:fixture.date,competition_hint:'amateur',clubs:[{country:'poland',id:0},{country:'poland',id:67}],
   manager_inputs_observed:true,fixture};
  await page.exposeFunction('backendCall',async(name,args)=>{
   calls.push(name);
   if(name==='app_version')return 'test';if(name==='discover_saves')return [];
   if(name==='load_visuals')return {logo:null,portraits:{}};
   if(name==='capture_campaign_preparation'){
    reads++;
    if(mode==='active match')throw Error('A tactical match is active; use live kickoff or move advice');
    if(mode==='failed reread'&&reads>1)throw Error('Manager inputs changed while reading; retry');
    return {...clone(capture),capture:'observed-'+reads};
   }
   if(name==='advise_campaign_preparation'){
    requests.push(clone(args.request));
    await new Promise(resolve=>release=resolve);
    if(mode==='manager changed')throw Error('The campaign planning screen changed; read its squads again before comparing');
    const advice=clone(saved.advice);advice.human_side=fixture.human_home?0:1;
    if(mode==='same formation tactics'){advice.lineup.forEach(p=>{p.previous_placement=clone(p.placement);p.previous_class=p.primary_class;});advice.baseline.strategy.policy.priority='balanced';advice.selected.strategy.policy.priority='win';advice.selected.strategy.management={mode:'tactical_rest',earliest_minute:46,below_energy:80,minimum_gain:10};}
    if(mode.endsWith(' refinement'))advice.follow={mode:'broad',scored:true,improved:false,reused_plan:false,
     formation_candidate:true,preparation_matches:1,attempts:2,candidates:2,completed:2,excluded:0};
    if(mode==='paid talk')advice.selected.manager={kickoff:{kind:'important',cost:0,currency:'fame',already_paid:true},
     halftime:{kind:null,cost:0,currency:'fame'},halftime_choice:'important'};
    return {capture:mode==='wrong token'?'stale':args.request.capture,
     fingerprint:mode==='wrong fingerprint'?'stale':'loaded-save',advice,seeds:args.request.seeds,
     warnings:['Explicit virtual kickoff roll sequences; this does not predict the scheduled match startup RNG'],
     observed_fixture:args.request.use_observed_fixture?clone(fixture):null};
   }
   throw Error('Unexpected backend command: '+name);
  });
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(name,args)=>window.backendCall(name,args)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.evaluate(({save,noSave})=>{
   state.page='calculator';if(!noSave){state.save=structuredClone(save);state.original=structuredClone(save);}render();
  },{save:snapshot,noSave:mode==='no save'});
  if(mode==='completed match')await page.evaluate(()=>{
   calc.contactContext={turn_state:{period:2,terminated:true},game:{duration:45}};
   calc.matchPlan={clubs:{human:'Previous club',opponent:'Previous opponent'}};
   calc.recommendations={stale:true};calc.penaltyReadout={stale:true};
   calc.fixtureEpoch='previous-match';
  });
  await page.locator('#calc-plan-campaign').click();
  await page.waitForFunction(()=>!calc.campaignPreparation?.loading);
  if(mode==='no save'){
   assert(await page.getByRole('heading',{name:'Open the current campaign save'}).isVisible());
   assert.equal(reads,0);
  }else if(mode==='active match'){
   assert.match(await page.locator('#calc-campaign-error').textContent(),/tactical match is active/);
   assert(await page.getByText('A tactical match does not need to be started.',{exact:false}).isVisible());
   assert.equal(requests.length,0);
  }else{
   if(mode==='completed match')assert(await page.evaluate(()=>!calc.contactContext&&!calc.matchPlan&&!calc.recommendations&&!calc.penaltyReadout&&!calc.fixtureEpoch),'Reading the next opponent clears the previous live match and plan');
   assert(await page.locator('#calc-campaign-observed-fixture').isChecked());
   if(mode==='manager optout')await page.locator('#calc-campaign-manager').uncheck();
   const compare=async()=>{
    release=null;await page.locator('#calc-campaign-plan-form button[type=submit]').click();
    await page.waitForFunction(()=>calc.searchBusy);assert(release);
    assert(await page.locator('#calc-campaign-read').isDisabled());
    assert(await page.locator('#calc-campaign-manager').isDisabled());
   };
   await compare();
   assert.equal(requests[0].capture,'observed-1');assert.equal(requests[0].use_observed_fixture,true);
   assert.equal(requests[0].manager_decisions,mode!=='manager optout');
   assert.equal(requests[0].health_candidate,true);assert.equal(requests[0].formation_candidate,false);
   assert(!('teams' in requests[0]));assert(!('manager' in requests[0]));
   if(mode==='save changed')await page.evaluate(()=>{resetCalculatorSavedPreparation();state.original=structuredClone(state.original);render();});
   if(mode==='view changed')await page.locator('#calc-return-live').click();
   if(mode==='draft changed')await page.evaluate(()=>calc.campaignPreparation.revision++);
   release();await page.waitForFunction(()=>!calc.searchBusy);
   if(['save changed','view changed','draft changed'].includes(mode)){
    assert.equal(await page.evaluate(()=>calc.campaignPreparation?.result??null),null);
   }else if(['manager changed','wrong token','wrong fingerprint'].includes(mode)){
    assert(await page.locator('#calc-campaign-error').isVisible());
    assert(await page.locator('#calc-campaign-result').isHidden());
    assert.equal(await page.locator('#calc-follow-match-plan').count(),0);
   }else{
    assert(await page.locator('#calc-campaign-result').isVisible());
    assert.equal(await page.locator('.calc-preparation-lineup li').count(),saved.advice.lineup.length);
    assert.equal(await page.locator('#match-plan-tab-lineup').getAttribute('aria-selected'),'true');
    if(mode==='same formation tactics'){const changes=await page.locator('.calc-plan-change-summary').innerText();assert.match(changes,/Same starting XI & positions/);assert.match(changes,/Balanced → Win-focused/);assert.match(changes,/rest from 46′ below 80 energy/);assert.equal(await page.locator('#calc-follow-match-plan').innerText(),'Use plan for live advice');assert.match(await page.locator('.calc-plan-actions').innerText(),/Apply the lineup and talks yourself/);}
    await page.locator('#match-plan-tab-comparison').click();
    assert(await page.getByRole('rowheader',{name:'Tackles',exact:true}).isVisible());assert(await page.getByRole('columnheader',{name:mode.endsWith(' refinement')?'Previous plan':'Baseline play',exact:true}).count()>0);
    if(mode==='same formation tactics'){assert.match(await page.locator('.calc-strategy-comparison').innerText(),/Win-focused/);assert.match(await page.locator('.calc-strategy-comparison').innerText(),/Rest players below 80|rest players below 80/);}
    if(mode==='paid talk'){
     assert.match(await page.getByRole('row',{name:/Kickoff talk/}).textContent(),/Important · already paid/);
     assert.match(await page.getByRole('row',{name:/Halftime talk/}).textContent(),/Continue Important/);
    }
    await page.locator('#match-plan-tab-lineup').click();
    if(mode==='reread'||mode==='failed reread'){
     await page.locator('#campaign-planning-tab-setup').click();
     await page.locator('#calc-campaign-read').click();await page.waitForFunction(()=>!calc.campaignPreparation.loading);
     assert.equal(await page.evaluate(()=>calc.campaignPreparation.result),null);
     assert.equal(await page.locator('#calc-follow-match-plan').count(),0);
     if(mode==='reread')assert.equal(await page.evaluate(()=>calc.campaignPreparation.capture.capture),'observed-2');
     else {assert.equal(await page.evaluate(()=>calc.campaignPreparation.capture),null);assert(await page.locator('#calc-campaign-error').isVisible());}
    }
    if(mode==='formation review'){
     release=null;await page.locator('#match-plan-tab-tactics').click();await page.locator('#calc-review-formation').click();
     await page.waitForFunction(()=>calc.searchBusy);assert(release);assert.equal(requests.length,2);
     assert.equal(requests[1].formation_candidate,true);assert.equal(requests[1].capture,'observed-1');
     release();await page.waitForFunction(()=>!calc.searchBusy);
    }
    if(mode.endsWith(' refinement')){
     const refinement=mode.split(' ')[0];release=null;await page.locator('#match-plan-tab-tactics').click();
     await page.locator('#calc-refine-'+refinement).click();
     await page.waitForFunction(()=>calc.searchBusy);assert(release);assert.equal(requests.length,2);
     assert.equal(requests[1].follow_refinement,refinement);assert.equal(requests[1].formation_candidate,true);
     assert.equal(requests[1].capture,'observed-1');
     release();await page.waitForFunction(()=>!calc.searchBusy);
    }
    if(mode==='home')for(const width of [1366,1050]){
     await page.setViewportSize({width,height:900});
     assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
     assert(await page.locator('#calc-follow-match-plan').isEnabled());
    }
    if(mode==='same formation tactics'){const before=calls.length;await page.locator('#calc-follow-match-plan').click();assert.equal(await page.evaluate(()=>calc.matchPlan.plan.policy.priority),'win');assert.equal(await page.evaluate(()=>calc.preparationMode),null);assert.equal(calls.length,before,'choosing a plan does not read or operate the game');assert.match(await page.locator('.calc-match-plan').innerText(),/Click Recommend moves each turn; play the actions yourself/);}
    if(mode==='away follow'){
     await page.locator('#calc-follow-match-plan').click();
     const plan=await page.evaluate(()=>calc.matchPlan);
     assert.deepEqual(plan.scheduledFixture.setup,[capture.clubs[1],capture.clubs[0]]);
     assert.equal(plan.scheduledFixture.human_home,false);assert.equal(plan.preparationSide,1);
    }
   }
  }
  assert.deepEqual(errors,[]);assert(!calls.some(name=>/read_live_match|write_save|preview_edits|preview_player_action|advise_match_preparation/.test(name)));
  await page.close();console.log('PASS:',mode);
 }}finally{await browser.close();}
 console.log('PASS: '+modes.length+' campaign planning browser contracts; mocked read-only backend, no native capture/parity claim.');
})().catch(error=>{console.error(error);process.exitCode=1;});
