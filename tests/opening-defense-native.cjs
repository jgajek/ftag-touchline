const fs=require('node:fs'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
(async()=>{const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS);try{
 const page=browser.contexts()[0].pages()[0],errors=[],defenses=[];page.on('pageerror',e=>errors.push(e.message));
 assert.equal(await page.evaluate(()=>invoke('app_version')),'0.23.12');
 for(const [fixture,name] of [['reported-pass-shot-defense.json','pass-shot'],['reported-cross-defense.json','cross']]){
  const c=read('tests/fixtures/'+fixture),cli=read('test-output/release-0.23.12-'+name+'.json');
  const r=await page.evaluate(i=>invoke('evaluate_turn',i),{scene:c.scene,snapshot:c.draw_snapshot,context:c.contact_context,nativeAiSnapshot:c.native_ai_snapshot,executionSnapshot:c.execution_snapshot,options:c.options});
  assert.equal(r.lines[0].opponent_reply.native_ai.available,true);assert.equal(r.lines[0].opponent_reply.native_ai.opponent_scores,false);
  assert.deepEqual(r.lines[0].steps,cli.lines[0].steps);assert.deepEqual(r.lines[0].opponent_reply,cli.lines[0].opponent_reply);
  assert(r.warnings.some(s=>s.startsWith('Coordinated defensive cover reviewed ')&&!s.startsWith('Coordinated defensive cover reviewed 0 ')));
  defenses.push({name,steps:r.lines[0].steps.map(s=>({name:s.name,action:s.action,target:s.target})),native_goal:false});
  if(name==='pass-shot'){
   await page.evaluate(({c,r})=>{state.page='calculator';calc.scene=c.scene;calc.contactContext=c.contact_context;calc.drawSnapshot=c.draw_snapshot;calc.nativeAiSnapshot=c.native_ai_snapshot;calc.executionSnapshot=c.execution_snapshot;calc.searchPriority=c.options.priority;calc.recommendations={result:r,captured:{scene:c.scene,context:c.contact_context,snapshot:c.draw_snapshot}};calc.panel='recommendations';render();},{c,r});
   assert.match(await page.locator('.calc-advice-line summary').first().textContent(),/No goal conceded/);
   await page.screenshot({path:'test-output/release-0.23.12-defense-native.png'});
  }
 }
 const half=read('tests/fixtures/halftime-opening-before.json'),advice=read('test-output/release-0.23.12-half.json');
 await page.evaluate(({half,advice})=>{state.page='calculator';calc.scene=half.scene;calc.contactContext=half.contact_context;calc.drawSnapshot=half.draw_snapshot;calc.halftimeAdvice=advice;calc.searchPriority='energy';render();},{half,advice});
 const views=[];
 for(const width of [1050,1366]){
  await page.setViewportSize({width,height:720});assert(await page.getByText('First play:',{exact:true}).first().isVisible());
  assert(await page.getByText('Wojtyra → Andrzejczak',{exact:true}).isVisible());
  const size=await page.locator('#main').evaluate(e=>({w:e.clientWidth,sw:e.scrollWidth,h:e.clientHeight,sh:e.scrollHeight}));
  assert(size.sw<=size.w+2&&size.sh<=size.h+2,JSON.stringify(size));views.push({width,...size});
  await page.screenshot({path:`test-output/release-0.23.12-opening-native-${width}.png`});
 }
 await page.getByRole('tab',{name:'Manager talk',exact:true}).click();assert(await page.getByRole('heading',{name:'Manager talk',exact:true}).isVisible());
 const plan=read('test-output/complete-planning-independent.json').advice[0],kickoff=read('test-output/release-0.23.12-kickoff.json');
 // A presentation-only composite exercises the existing plan renderer; the
 // kickoff replay itself is independently verified against its own fixture.
 plan.selected.opening=kickoff;
 await page.evaluate(r=>{calc.halftimeAdvice=null;document.getElementById('main').innerHTML=calculatorPreparationResult(r,'');bindSectionTabs();},plan);
 assert(await page.getByText('First play:',{exact:true}).first().isVisible());assert.equal(await page.locator('.calc-preparation-lineup li').count(),11);
 assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
 await page.screenshot({path:'test-output/release-0.23.12-kickoff-plan-render.png'});
 assert.deepEqual(errors,[]);const result={passed:true,version:'0.23.12',compiled_backend_defense_verified:true,cli_matches_native_command:true,game_actions_executed:0,defenses,opening_views:views,kickoff_plan_render:true,errors};
 fs.writeFileSync('test-output/release-0.23.12-native-ui-result.json',JSON.stringify(result,null,2));console.log(JSON.stringify(result));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
