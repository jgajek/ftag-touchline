const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const clone=x=>JSON.parse(JSON.stringify(x));
const live=JSON.parse(fs.readFileSync('tests/fixtures/native-continuous-kickoff-before.json','utf8'));
live.source='Recorded kickoff';live.notices=[];
const homeAdvice=JSON.parse(fs.readFileSync('test-output/advisor-preparation-native-result.json','utf8'));
const awayAdvice=JSON.parse(fs.readFileSync('test-output/advisor-away-preparation-native-result.json','utf8'));
const awayLive=JSON.parse(fs.readFileSync('tests/fixtures/constructed-away-kickoff.json','utf8'));awayLive.source='Constructed away kickoff';awayLive.notices=[];
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  for(const mode of ['normal','empty entry','away','private RNG changes','priority changes']){
   const page=await browser.newPage({viewport:{width:1366,height:900}}),errors=[],calls=[];
   const caseLive=mode==='away'?awayLive:live,advice=mode==='away'?awayAdvice:homeAdvice;
   let active=clone(caseLive),requests=0;
   page.on('pageerror',e=>errors.push(e.message));
   await page.exposeFunction('backendCall',async(name,args)=>{
    calls.push(name);
    if(name==='app_version')return 'test';if(name==='discover_saves')return [];
    if(name==='read_live_match')return clone(active);
    if(name==='advise_match_preparation'){
     requests++;assert.deepEqual(args.state.native_ai_snapshot,active.native_ai_snapshot);
     assert.equal(args.priority,'balanced');
     if(mode==='private RNG changes'){active.native_ai_snapshot.generator.index++;active.native_ai_snapshot.generator.cursor=(active.native_ai_snapshot.generator.cursor+1)%625;}
     await new Promise(resolve=>setTimeout(resolve,120));
     const out=clone(advice);out.cache_hit=requests>1;
     out.lineup[0].name='<script>unsafe & name</script>';
     out.lineup[0].previous_placement=[0,-1];
     return out;
    }
    throw Error('Unexpected backend call: '+name);
   });
   await page.addInitScript(()=>window.__TAURI__={core:{invoke:(name,args)=>window.backendCall(name,args)}});
   await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
   await page.evaluate(async ({capture,mode})=>{
    calculateScene=()=>{};readCalculatorPenaltyAdvice=async()=>{};
    state.page='calculator';if(mode!=='empty entry'){await applyCalculatorLive(capture);calc.panel='preparation';}render();
   },{capture:clone(caseLive),mode});
   assert(await page.locator('#calc-prepare').isEnabled());
   await page.locator('#calc-prepare').click();
   if(mode==='priority changes')await page.locator('#calc-search-priority').selectOption('energy');
   await page.waitForFunction(()=>!calc.searchBusy);
   if(mode==='normal'||mode==='empty entry'||mode==='away'){
    assert.equal(await page.locator('.calc-preparation-lineup li').count(),11);
    assert.match(await page.locator('.calc-preparation-lineup').textContent(),/<script>unsafe & name<\/script>/);
    assert.equal(await page.locator('.calc-preparation script').count(),0);
    assert(await page.locator('.calc-preparation-lineup .changed').count()>0);
    for(const label of ['Goals','Assists','Saves','Tackles','Positional XP','Energy used','Red cards','Injury days','Opponent shots'])
     assert(await page.locator('.calc-preparation-comparison').getByRole('rowheader',{name:label,exact:true}).isVisible());
    await page.evaluate(original=>{calc.preparation.result.lineup[0]=original;render();},clone(advice.lineup[0]));
    assert.match(await page.locator('.calc-preparation-lineup li').first().textContent(),/GK/);
    assert.equal(await page.locator('.calc-preparation-lineup li b').first().textContent(),mode==='away'?'L4':'A4');
    if(mode==='away')assert.equal(await page.locator('.calc-preparation-lineup li').filter({hasText:'Kargol'}).locator('b').textContent(),'G1');
    for(const width of [1366,1050]){
     await page.setViewportSize({width,height:900});
     assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));
     assert(await page.locator('.calc-adviser-sidebar').evaluate(e=>e.scrollWidth<=e.clientWidth+2));
     await page.screenshot({path:`test-output/preparation-adviser-${mode==='away'?'away-':''}${width}.png`,fullPage:true});
    }
    await page.locator('#calc-prepare').click();await page.waitForFunction(()=>!calc.searchBusy);
    assert.match(await page.locator('.calc-preparation').textContent(),/Reused the same captured position/);
    if(advice.selected.strategy.policy.priority!=='balanced'){
     await page.locator('#calc-use-preparation-priority').click();
     assert.equal(await page.locator('#calc-search-priority').inputValue(),advice.selected.strategy.policy.priority);
     assert(await page.evaluate(()=>!!calc.preparation));
    }
    await page.evaluate(()=>{calc.preparation=null;calc.drawSnapshot.human=[true,true];render();});
    assert(await page.locator('#calc-prepare').isDisabled());
    assert.match(await page.locator('.calc-preparation').textContent(),/exactly one human/);
   }else{
    assert.equal(await page.evaluate(()=>calc.preparation||null),null,'stale results must be discarded');
    if(mode==='private RNG changes')assert.match(await page.locator('#toast').textContent(),/match changed/i);
   }
   assert(!calls.some(n=>/write_save|preview_edits|preview_player_action/.test(n)));
   assert.deepEqual(errors,[]);await page.close();
  }
  console.log('PASS: preparation XI, metrics, escaped names, home/away pitch coordinates, applying learned priority, responsive layout, read-only commands, cache presentation and stale AI/priority rejection.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
