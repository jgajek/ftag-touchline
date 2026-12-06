const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const prefix='power-matchup-display-v1';
(async()=>{
 const proof=JSON.parse(fs.readFileSync(`test-output/${prefix}-verification.json`,'utf8'));
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  for(const row of proof.rows){
   const result=JSON.parse(fs.readFileSync(`test-output/${row.output}`,'utf8'));
   const old=JSON.parse(fs.readFileSync(`test-output/${row.reference}`,'utf8'));
   const page=await browser.newPage({viewport:{width:1050,height:1000}}),errors=[];
   page.on('pageerror',e=>errors.push(e.message));
   await page.addInitScript(()=>window.__TAURI__={core:{invoke:async n=>n==='discover_saves'?[]:'test'}});
   await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
   await page.waitForFunction(()=>typeof calculatorPreparationMatchup==='function');
   await page.evaluate(async({old,matchup})=>{
    calculateScene=()=>{};readCalculatorPenaltyAdvice=async()=>{};state.page='calculator';
    await applyCalculatorLive({...old.state,source:'Recorded source-backed matchup',notices:[]});
    old.coordinated.selected.matchup=matchup;calc.preparation={result:old.coordinated};calc.panel='preparation';render();
   },{old,matchup:result.matchup});
   const detail=page.locator('.calc-formation-matchup');await detail.locator('summary').click();
   const text=await detail.textContent();
   for(const title of ['Our precision-shot matchups','Our power-shot matchups','Opponent precision-shot matchups','Opponent power-shot matchups'])assert(text.includes(title));
   for(const key of ['ordinary_power_shots','opponent_ordinary_power_shots'])for(const shot of result.matchup[key]||[]){
    assert(text.includes(shot.name));for(const blocker of shot.blockers)assert(text.includes(blocker.name));
   }
   assert.match(text,/starting-square range does not establish future finishing value/);
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   if(row===proof.rows[0]){
    // The app uses an internally scrolling panel; reveal it for a complete capture.
    await page.addStyleTag({content:'.calc-formation-matchup{position:relative} .calc-main,.calc-results,.page,.app-main,main{overflow:visible!important;height:auto!important;max-height:none!important}'});
    await detail.screenshot({path:`test-output/${prefix}-ui.png`});
   }
   await page.setViewportSize({width:600,height:1000});
   assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
   const boundaries=await page.evaluate(matchup=>{
    const old={...matchup};delete old.ordinary_power_shots;delete old.opponent_ordinary_power_shots;
    const legacy=calculatorPreparationMatchup({matchup:old});
    const r={objective:'Defend',route:'head_play_l',players:['A','B'],advice:'Check aerial coverage.'};
    const repeated=calculatorPreparationMatchup({matchup:{...old,reasoning:[r,{...r,route:'head_play_r'}]}});
    const shot={...matchup.ordinary_power_shots[0],name:'<img src=x onerror=alert(1)>',wall:[1,2],blockers:[]};
    const box=document.createElement('div');box.innerHTML=calculatorPreparationMatchup({matchup:{...matchup,ordinary_power_shots:[shot]}});
    return {legacy,repeated,text:box.textContent,injections:box.querySelectorAll('img,script').length};
   },result.matchup);
   assert.doesNotMatch(boundaries.legacy,/power-shot matchups/);assert.match(boundaries.legacy,/precision-shot matchups/);
   assert.equal(boundaries.injections,0);assert.match(boundaries.text,/<img src=x/);
   assert.equal(boundaries.repeated.split('Check aerial coverage.').length-1,1);
   assert.match(boundaries.text,/collective wall contest not included here/);assert.deepEqual(errors,[]);await page.close();
  }
  console.log('PASS: three actual source-backed deployments, both orientations, four named shot tables, legacy DTOs, escaped names, wall uncertainty and 1050/600px layout.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
