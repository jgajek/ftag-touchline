const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const initial=JSON.parse(fs.readFileSync('test-output/role-advisor-v1-save.json','utf8'));
global.FTAGRules=require('../src/rules.js');
const opponents=require('./roster-flexibility-fixtures.cjs').opponents();
const response=JSON.parse(fs.readFileSync('test-output/saved-preparation-response.json','utf8'));
const catalog=JSON.parse(fs.readFileSync('test-output/saved-preparation-catalog.json','utf8'));catalog.path=initial.path;
const live=JSON.parse(fs.readFileSync('test-output/corner-defense-fixed-capture.json','utf8').replace(/^\uFEFF/,''));
const recommendation=JSON.parse(fs.readFileSync('test-output/live-adviser-default-corner-result.json','utf8').replace(/^\uFEFF/,''));
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:900}}),errors=[],measurements=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(cmd,args)=>cmd==='app_version'?'compact-test':cmd==='roster_flexibility_opponents'?{path:initial.path,profile_team:999,division:'Test league',opponents:opponents.filter(c=>c.scope==='league'),clubs:[],warnings:[]}:cmd==='saved_preparation_catalog'?catalog:cmd==='advise_saved_preparation'?response:cmd==='read_live_match'?live:cmd==='evaluate_turn'?recommendation:cmd==='calculate_play'?{legal:false,reason:'Restart setup',notes:[]}:[]);
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(f=>{state.save=clone(f);state.original=clone(f);state.page='squad';render();},initial);
 const delta=await page.evaluate(()=>{const p=state.save.players[0],ideal=RoleProfiles.allocation(p,roleAdvisorProfile(p));return {expected:ideal.map((v,i)=>v-p.attributes[i]),actual:[...document.querySelectorAll('#squad-rows tr:first-child .attr-cell')].map(c=>Number(c.querySelector('[data-attribute-delta]')?.dataset.attributeDelta||0))};});assert.deepEqual(delta.actual,delta.expected);assert(delta.actual.some(n=>n>0)&&delta.actual.some(n=>n<0),'signed positive and negative changes are shown');
 const first=page.locator('[data-allocation-profile]').first(),savedRole=await first.inputValue(),otherRole=await first.locator('option').last().getAttribute('value');await first.selectOption(otherRole);assert(await page.locator('#squad-rows tr:first-child [data-attribute-delta]').count()>0);await first.selectOption(savedRole);
 const baseline=await page.evaluate(()=>JSON.stringify(state.save));
 const check=async name=>{const m=await page.locator('#main').evaluate(e=>({width:e.clientWidth,height:e.clientHeight,scrollWidth:e.scrollWidth,scrollHeight:e.scrollHeight}));measurements.push({name,...m});await page.evaluate(()=>{$('#toast').className='';$('#main').scrollTop=0;});await page.screenshot({path:`test-output/compact-${name}.png`});};
 for(const viewport of [{width:1366,height:900},{width:1050,height:720}]){
  await page.setViewportSize(viewport);const suffix=viewport.width;
  await page.evaluate(()=>{go('development');roleAdvisorState.tab='advice';render();});await page.waitForFunction(()=>roleOpponentPool?.data);
  for(const id of ['steps','attributes','skills']){await page.locator('#pd-individual-tab-'+id).click();await check('individual-'+id+'-'+suffix);}
  await page.locator('#role-tab-recruitment').click();for(const id of ['guide','squad']){await page.locator('#pd-recruit-tab-'+id).click();await check('recruit-'+id+'-'+suffix);}
  await page.locator('#role-tab-coverage').click();for(const id of ['improvements','matchups','cover']){await page.locator('#pd-coverage-tab-'+id).click();await check('coverage-'+id+'-'+suffix);}
  await page.locator('#role-tab-xp').click();for(const id of ['squad','players']){await page.locator('#pd-xp-tab-'+id).click();await check('xp-'+id+'-'+suffix);}
  await page.locator('#pd-xp-search').fill(initial.players.at(-1).name);assert.equal(await page.locator('.pd-xp-player:visible').count(),1);await page.locator('#pd-xp-search').fill('');
  await page.evaluate(()=>{calc.contactContext=null;calc.preparationMode=null;calc.matchPlan=null;go('calculator');});await check('match-entry-'+suffix);
  await page.evaluate(r=>{sectionTabState['match-plan']='lineup';calc.preparationMode='save';calc.savedPreparation={result:r,catalog:{clubs:[],manager:'Test',profile_club:'Test'},draft:{home:1,away:2,priority:'balanced',action_seed:1,global_seed:2,tour:1,weather:'normal',competition:'auto',manager_decisions:true,league:'saved'},revision:0};sectionTabState['save-planning']='result';render();},response);
  if(response.advice.selected.manager){assert(await page.locator('.calc-plan-manager').isVisible());assert.match(await page.locator('.calc-plan-manager').innerText(),/Kickoff:.*Half-time:/s);}
  await page.evaluate(()=>{const a=structuredClone(calc.savedPreparation.result.advice);a.lineup.forEach(p=>{p.previous_placement=[...p.placement];p.previous_class=p.primary_class;});a.baseline.strategy.policy.priority='balanced';a.selected.strategy.policy.priority='win';a.selected.strategy.management={mode:'tactical_rest',earliest_minute:46,below_energy:80,minimum_gain:10};calc.savedPreparation.result.advice=a;sectionTabState['match-plan']='lineup';render();});await check('plan-same-shape-'+suffix);
  await page.evaluate(r=>{calc.savedPreparation.result=r;render();},response);
  for(const id of ['lineup','tactics','comparison']){await page.locator('#match-plan-tab-'+id).click();await check('plan-'+id+'-'+suffix);}
  await page.locator('#save-planning-tab-setup').click();await check('plan-setup-'+suffix);
  await page.evaluate(r=>{calc.preparationMode='campaign';calc.campaignPreparation={capture:{capture:'observed-1',fingerprint:'test',club:r.advice.club,opponent:r.advice.opponent,date:{year:2026,month:7,day:19},fixture:{competition:'amateur',date:{year:2026,month:7,day:19},human_home:true,league_round:0,weather:'normal',cup:null}},draft:{priority:'balanced',action_seed:1,global_seed:2,tour:1,weather:'normal',competition:'auto',manager_decisions:true,use_observed_fixture:true},revision:0};sectionTabState['campaign-planning']='setup';render();},response);await check('game-squads-setup-'+suffix);
  await page.evaluate(r=>{calc.campaignPreparation.result=r;sectionTabState['campaign-planning']='result';sectionTabState['match-plan']='lineup';render();},response);await check('game-squads-plan-'+suffix);

  await page.evaluate(()=>{calc.preparationMode=null;calc.contactContext=null;render();});await page.locator('#calc-evaluate').click();await page.locator('.calc-advice-line').first().waitFor();await check('match-live-'+suffix);await page.evaluate(r=>{const a=r.advice;calc.matchPlan={clubs:{human:a.club,opponent:a.opponent},plan:a.selected.strategy,manager:a.selected.manager,lineup:a.lineup,benched:a.benched,requestedPriority:'balanced'};render();},response);await check('match-following-'+suffix);
 }
 assert.deepEqual(await page.evaluate(()=>JSON.stringify(state.save)),baseline,'browsing every compact view leaves squad data unchanged');
 await page.evaluate(()=>{calc.preparationMode=null;calc.savedPreparation=null;render();});await page.locator('#calc-plan-from-save').click();await page.locator('#calc-save-plan-form').waitFor();
 await page.evaluate(()=>sectionTabState['match-plan']='comparison');
 const home=await page.locator('#calc-save-home').inputValue();await page.locator('#calc-save-plan-form button[type=submit]').click();await page.waitForFunction(()=>!!calc.savedPreparation?.result&&!calc.searchBusy);
 assert.equal(await page.locator('#save-planning-tab-result').getAttribute('aria-selected'),'true');assert.equal(await page.locator('#match-plan-tab-lineup').getAttribute('aria-selected'),'true','a fresh plan opens on its actionable lineup');
 await page.locator('#save-planning-tab-setup').click();assert.equal(await page.locator('#calc-save-home').inputValue(),home);await page.locator('#save-planning-tab-result').click();assert(await page.locator('#calc-follow-match-plan').isVisible());
 await page.locator('#save-planning-tab-setup').click();await page.locator('#calc-save-priority').selectOption('energy');assert(await page.locator('#save-planning-tab-result').isDisabled(),'editing setup invalidates the old result');
 await page.evaluate(()=>{go('development');roleAdvisorState.tab='advice';sectionTabState['pd-individual']='steps';render();});await page.locator('#pd-individual-tab-steps').focus();await page.keyboard.press('ArrowRight');assert.equal(await page.locator('#pd-individual-tab-attributes').getAttribute('aria-selected'),'true');
 await page.evaluate(()=>go('squad'));await page.locator('#recommend-squad').click();assert.equal(await page.locator('[data-attribute-delta]').count(),0,'applying profiles removes all nonzero deltas');
 const overflow=measurements.filter(m=>m.scrollHeight>m.height+2||m.scrollWidth>m.width+2);assert.deepEqual(overflow,[],'primary views fit without page scrolling at both supported sizes');
 assert.deepEqual(errors,[]);fs.writeFileSync('test-output/compact-layout-measurements.json',JSON.stringify(measurements,null,2));console.log(JSON.stringify(measurements.filter(m=>m.scrollHeight>m.height+2||m.scrollWidth>m.width+2)));console.log('UI render and delta checks passed; layout measurements recorded.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
