// Captured-match QA: pass a read_live_match JSON file as the first argument.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const capture=JSON.parse(fs.readFileSync(process.argv[2]||'test-output/ordinary-shots-live.json','utf8'));
const cli=n=>path.resolve('src-tauri/target/release/examples/'+n+'.exe');
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];let result;
  page.setDefaultTimeout(120000); // Native bridge runs synchronously in this test harness.
  page.on('pageerror',e=>errors.push(e.message));
  await page.exposeFunction('backendCall',(n,a)=>{
   if(n==='app_version')return '0.17.4';
   if(n==='discover_saves')return [];
   if(n==='read_live_match')return capture;
   if(n==='evaluate_turn')return result=JSON.parse(execFileSync(cli(n),[],{input:JSON.stringify(a),encoding:'utf8',maxBuffer:20*1024*1024}));
   if(n==='calculate_play')return JSON.parse(execFileSync(cli(n),[],{input:JSON.stringify(a.scene),encoding:'utf8'}));
   throw Error(n);
  });
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.evaluate(()=>{state.page='calculator';render();});
  assert.deepEqual(await page.locator('#calc-search-priority option').evaluateAll(options=>options.map(o=>o.value)),['balanced','positional_xp','energy','win']);
  await page.locator('#calc-search-priority').selectOption('energy');
  await page.reload();await page.evaluate(()=>{state.page='calculator';render();});
  assert.equal(await page.locator('#calc-search-priority').inputValue(),'energy','priority persists across reload');
  await page.locator('#calc-search-priority').selectOption('balanced');
  assert.equal(await page.locator('#calc-analyze').isDisabled(),true);
  await page.locator('#calc-live').click();await page.waitForFunction(()=>!!calc.contactContext);
  const before=await page.evaluate(()=>JSON.stringify({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot}));
  await page.locator('#calc-analyze').click();await page.locator('.calc-search-dialog[open]').waitFor({timeout:60000});
  assert.ok(result.lines.some(l=>l.complete),'finds at least one completed human turn');
  assert.ok(result.finishing_replays>0,'explicit end-of-turn comparisons run outside beam pruning');
  assert.match(await page.locator('.calc-search-dialog').textContent(),/finishing replays/);
  for(const line of result.lines){
   assert.ok(line.valuation,'score components are returned');
   assert.ok(Math.abs(Object.values(line.valuation).reduce((a,b)=>a+b,0)-line.score)<1e-7,'components sum to utility');
   if(line.opponent_reply){
    assert.ok(line.opponent_reply.completed_probability>=0&&line.opponent_reply.completed_probability<=1+1e-8);
    assert.ok(line.opponent_reply.possession_probability>=0&&line.opponent_reply.possession_probability<=1+1e-8);
    assert.ok(line.opponent_reply.example.every(s=>s.actor==null||capture.scene.players.find(p=>p.id===s.actor)?.team!==result.human_team),'opponent replies remain separate');
   }
  }
  assert.match(await page.locator('.calc-search-valuation').first().textContent(),/Utility/);
  assert.match(await page.locator('.calc-search-method').textContent(),/Injury cost scales with added absence days/);
  const valuation=page.locator('.calc-search-valuation').first();
  await valuation.locator(':scope > summary').click();
  assert.equal(await valuation.locator(':scope > div').isVisible(),true,'utility details expand');
  assert.match(await valuation.locator(':scope > div').textContent(),/Goals.*Possession.*Energy.*Cards.*Injuries/);
  await valuation.locator(':scope > summary').click();
  assert.ok(result.lines.every(l=>l.steps.every(s=>capture.scene.players.find(p=>p.id===s.actor).team===result.human_team)),'never executes an opponent move');
  async function checkSteps(){
   for(let i=0;i<result.lines.length;i++){
    const rows=page.locator('.calc-search-line').nth(i).locator('ol > li');
    for(let j=0;j<result.lines[i].steps.length;j++){
     const step=result.lines[i].steps[j],label=await rows.nth(j).locator('div').textContent();
     if(['pass','lofted','longpass'].includes(step.action)){
      assert.ok(step.receiver_name,'recipient resolved from projected action state');
      assert.ok(label.includes(step.name+' → '+step.receiver_name),'pass names its receiver');
     }
     if(step.target_player_name&&step.action!=='swap')assert.ok(label.includes(step.name+' → '+step.target_player_name),'player target comes from projected step');
     if(step.action==='swap'){assert.ok(step.receiver_name);assert.equal(label,step.name+' ↔ '+step.receiver_name+' · Swap positions');}
     if(step.action==='end_turn')assert.equal(label,'End turn','team command has no arbitrary actor or coordinate');
     if(step.ball_owner_name&&['pass','lofted','longpass','layoff','cross','throwin'].includes(step.action))assert.ok((await rows.nth(j).textContent()).includes('Ball with '+step.ball_owner_name));
     if(step.positional_xp_gain>0)assert.ok((await rows.nth(j).textContent()).includes('+'+step.positional_xp_gain.toFixed(1)+' positional XP'));
    }
   }
  }
  await checkSteps();
  assert.match(await page.locator('.calc-search-dialog').textContent(),/Experimental|EXPERIMENTAL/);
  assert.equal(await page.evaluate(()=>JSON.stringify({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot})),before);
  for(const [width,height] of [[1366,768],[1050,720]]){
   await page.setViewportSize({width,height});
   assert.ok(await page.locator('.calc-search-dialog').evaluate(e=>e.scrollWidth<=e.clientWidth+2));
   await page.screenshot({path:`test-output/turn-search-${width}.png`});
  }
  const first=result.lines[0].steps[0];await page.locator('[data-search-preview="0"]').click();
  await page.locator('.calc-search-dialog').waitFor({state:'detached'});
  assert.equal(await page.locator('.calc-search-dialog').count(),0);
  assert.deepEqual(await page.evaluate(()=>[calc.scene.actor,calc.scene.action,calc.scene.target]),[first.actor,first.action,first.target]);
  assert.equal(await page.evaluate(()=>JSON.stringify(calc.contactContext)),JSON.stringify(capture.contact_context));
  const summaries=[];
  for(const priority of (process.argv.includes('--labels-only')?[]:['positional_xp','energy','win'])){
   await page.locator('#calc-search-priority').selectOption(priority);
   await page.locator('#calc-analyze').click();
   await page.locator('.calc-search-dialog[open]').waitFor({timeout:60000});
   assert.equal(result.priority,priority,'selected priority reaches Rust');
   assert.ok(result.lines.some(line=>line.complete),'zero-cost manager plans cannot crowd out a completed playable turn');
   const weight={positional_xp:100,energy:2,win:0}[priority];
   for(const line of result.lines){
    assert.ok(Math.abs(line.valuation.positional_xp-line.positional_xp_gain*weight)<1e-7,'raw and weighted XP agree');
    assert.ok(Math.abs(Object.values(line.valuation).reduce((a,b)=>a+b,0)-line.score)<1e-7);
    if(line.complete&&line.steps.some(s=>['substitute','save_substitution'].includes(s.action))){
     assert.ok(line.steps.some(s=>s.action==='substitute_now')||line.opponent_reply?.substitution_applied_probability>0,'queued plans require a modeled application');
    }
    if(priority==='win'){
     assert.equal(line.valuation.energy,0);assert.equal(line.valuation.positional_xp,0);
     assert.equal(line.valuation.injuries,0);assert.equal(line.valuation.cards,0);
    }
   }
   await checkSteps();
   if(priority==='positional_xp')assert.ok(result.lines.some(l=>l.positional_xp_gain>0),'native awards are useful to training priority');
   assert.match(await page.locator('.calc-search-valuation').first().textContent(),/Positional XP/);
   if(priority==='win')assert.match(await page.locator('.calc-search-method').textContent(),/not full-match win probability/);
   summaries.push({priority,lines:result.lines.map(l=>({score:l.score,xp:l.positional_xp_gain,actions:l.steps.map(s=>s.action)}))});
   await page.screenshot({path:`test-output/priority-${priority}.png`});
   await page.locator('[data-search-close]').click();
   assert.equal(await page.evaluate(()=>JSON.stringify(calc.contactContext)),JSON.stringify(capture.contact_context));
  }
  if(summaries.length)fs.writeFileSync('test-output/priority-ui-evaluations.json',JSON.stringify(summaries,null,2));
  assert.deepEqual(errors,[]);console.log('Turn evaluation and review-only preview passed.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
