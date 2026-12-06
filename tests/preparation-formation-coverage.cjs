// Real product metadata plus budget/incomplete boundaries in the rendered app.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const prefix=process.env.FORMATION_COVERAGE_PROOF_PREFIX||'formation-coverage-ui-v2';
const source=process.env.FORMATION_COVERAGE_SOURCE_PREFIX||'fresh-oriented-v1';
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1050,height:900}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:async name=>name==='app_version'?'test':name==='discover_saves'?[]:Promise.reject(Error(name))}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  await page.waitForFunction(()=>typeof calculatorFollowRefinementControl==='function');
  for(const name of ['league_home','league_away','cup_home','cup_away_leg2']){
   const result=JSON.parse(fs.readFileSync(`test-output/${source}-${name}-result.json`,'utf8')),advice=result.advice;
   await page.evaluate(async ({advice,capture})=>{calculateScene=()=>{};readCalculatorPenaltyAdvice=async()=>{};state.page='calculator';await applyCalculatorLive({...capture,source:'Verified virtual fixture',notices:[]});calc.preparation={result:advice};calc.panel='preparation';render();},{advice,capture:result.state});
   const coverage=advice.follow.formation,diversity=coverage.diversity;
   const status=await page.locator('.calc-preparation p[role="status"]').last().textContent();
   assert.match(status,/Initial recommendation:/);
   for(const shape of diversity.completed_shapes){
    const label=shape.slice(1).join('–');assert(status.includes(label),`${name}: ${label}`);
   }
   assert.doesNotMatch(status,/No distinct legal formation change was available/);
   const expert=coverage.counterplay,chosen=expert?.trials.find(t=>t.selected&&t.complete);
   if(chosen){assert.match(status,/Expert screen selected/);assert(status.includes(chosen.proposal.name));for(const name of chosen.proposal.screened_shooters)assert(status.includes(name));}
   if(expert?.stop==='Insufficient reserved budget'&&!expert.trials.length)assert.match(status,/No comparison budget remained/);
   if(advice.selected.matchup){
    const details=page.locator('.calc-formation-matchup');assert.equal(await details.count(),1);
    await details.locator('summary').click();
    assert.match(await details.textContent(),/Opponent:/);
    for(const opening of advice.selected.matchup.opponent_openings.slice(0,1))
     for(const name of opening.players)assert((await details.textContent()).includes(name));
    if(advice.selected.matchup.ordinary_shots?.length){
     const text=await details.textContent();assert.match(text,/Our ordinary shooting matchups/);
     assert.match(text,/Assumes possession at the starting square/);
     assert.match(text,/not a prediction of the next roll/);
     for(const shot of advice.selected.matchup.ordinary_shots)assert(text.includes(shot.name));
    }
   }
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   const image=`test-output/${prefix}-${name}.png`;assert(!fs.existsSync(image));
   await page.screenshot({path:image,fullPage:true});
  }
  const limits=await page.evaluate(()=>{
   const base={initial_shape:[1,4,3,3],attempted:0,completed:0,diversity:{completed_shapes:[],attempted_shapes:[[1,5,2,3]],stop:'Insufficient reserved budget'}};
   return {
    budget:calculatorPreparationFormationCoverage(base),
    unavailable:calculatorPreparationFormationCoverage({...base,diversity:{...base.diversity,stop:'No unseen legal shape'}}),
    partial:calculatorPreparationShape([1,5,1,2]),
    missingGK:calculatorPreparationShape([0,5,3,2]),
    malformed:calculatorPreparationShape([1,'<script>',3,3]),
    legacy:calculatorPreparationFormationCoverage({attempted:0,completed:0}),
    completed:calculatorPreparationFormationCoverage({...base,diversity:{...base.diversity,completed_shapes:[[1,5,2,3]],stop:'Target reached'}})
   };
  });
  assert.match(limits.budget,/comparison limit/);assert.doesNotMatch(limits.budget,/No further distinct legal/);
  assert.doesNotMatch(limits.budget,/5–2–3/);assert.match(limits.unavailable,/No further distinct legal/);
  assert.equal(limits.partial,'5–1–2 (9 players)');assert.equal(limits.missingGK,'5–3–2 (0 GK; 10 players)');
  assert.equal(limits.malformed,'');assert.doesNotMatch(limits.legacy,/legal/);
  assert.match(limits.completed,/Alternative shapes with completed comparisons: 5–2–3/);
  const escaped=await page.evaluate(()=>{
   const box=document.createElement('div');box.innerHTML=calculatorPreparationMatchup({matchup:{
    shape:[1,4,3,3],opponent_shape:[1,5,2,3],attacking_openings:[],
    opponent_openings:[{route:'flank_run_l',players:['<img src=x onerror=alert(1)>']}],
    opponent_players:[{name:'<script>name</script>',class:'rf',skills:[['skill_cannon_kick',2]]}]
   }});
   return {text:box.textContent,injected:box.querySelectorAll('script,img').length};
  });
  assert.equal(escaped.injected,0);assert.match(escaped.text,/<script>name<\/script>/);
  assert.match(escaped.text,/<img src=x onerror=alert\(1\)>/);
  const expert=await page.evaluate(()=>{
   const box=document.createElement('div');box.innerHTML=calculatorFollowRefinementControl({human_side:1,follow:{scored:true,completed:1,
    formation:{counterplay:{trials:[{complete:true,selected:true,proposal:{name:'<script>defender</script>',to:[3,2],screened_shooters:['<img src=x>']}}]}}}});
   return {text:box.textContent,injected:box.querySelectorAll('script,img').length};
  });
  assert.equal(expert.injected,0);assert.match(expert.text,/<script>defender<\/script> at J4/);assert.match(expert.text,/<img src=x>/);
  assert.deepEqual(errors,[]);
  console.log('PASS: four real product reports render completed formation shapes, preserve short-squad counts, distinguish budget exhaustion from unavailable shapes, exclude unfinished shapes, and fit 1050px.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
