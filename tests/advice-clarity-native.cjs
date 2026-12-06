const fs=require('node:fs'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
(async()=>{const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS);try{
 const page=browser.contexts()[0].pages()[0],errors=[],views=[];page.on('pageerror',e=>errors.push(e.message));assert.equal(await page.evaluate(()=>invoke('app_version')),'0.23.7');await page.locator('#welcome-calculator').click();
 const attack=read('tests/fixtures/attacking-corner-live.json');const before=JSON.stringify(attack);
 const started=Date.now(),r=await page.evaluate(i=>invoke('evaluate_turn',i),{...attack,options:null});const ms=Date.now()-started;
 assert(r.lines.length);assert(r.lines[0].corner_attack.delivery_evaluated);assert(r.continuation_reviews>6);assert(r.lines[0].steps.some(s=>s.action==='restart_place'));assert(r.lines[0].goals[r.human_team]>0);assert.equal(JSON.stringify(attack),before);
 const warm=await page.evaluate(i=>invoke('evaluate_turn',i),{...attack,options:null});assert(warm.cache_hit);assert.deepEqual(warm.lines,r.lines);
 fs.writeFileSync('test-output/corner-attack-native-advice.json',JSON.stringify(r,null,2));
 const defending=read('test-output/corner-defense-fixed-capture.json'),defense=read('test-output/live-adviser-default-corner-result.json');
 const ordinary=read('tests/fixtures/search-defensive-efficiency.json');const normal=await page.evaluate(i=>invoke('evaluate_turn',i),{scene:ordinary.scene,context:ordinary.context,snapshot:ordinary.snapshot,nativeAiSnapshot:ordinary.native_ai_snapshot,options:null});assert(normal.lines[0].opponent_reply.native_ai.available);assert.equal(normal.lines[0].opponent_reply.native_ai.opponent_scores,false);
 const cases=[{role:'attack',input:attack,result:r,title:'Attacking corner setup',button:'Recommend corner attack'},
 {role:'defense',input:{scene:defending.scene,context:defending.contact_context,snapshot:defending.draw_snapshot,nativeAiSnapshot:defending.native_ai_snapshot},result:defense,title:'Corner defense',button:'Recommend corner defense'},
 {role:'ordinary',input:ordinary,result:normal,title:'Match board',button:'Recommend moves'}];
 for(const viewport of [{width:1050,height:720},{width:1366,height:900}]){await page.setViewportSize(viewport);
  for(const c of cases){
   await page.evaluate(({input:i,result})=>{state.page='calculator';calc.preparationMode=null;resetCalculatorRestart();Object.assign(calc,{scene:i.scene,selected:i.scene.actor,source:'Recorded regression position',contactContext:i.context,drawSnapshot:i.snapshot,nativeAiSnapshot:i.nativeAiSnapshot,penaltyReadout:null,panel:'recommendations',recommendations:{result,captured:{scene:i.scene,context:i.context}},matchPlan:null,recommendationIndex:0,recommendationStep:null});render();},c);
   assert.equal(await page.locator('#calc-evaluate').innerText(),c.button);assert.equal(await page.locator('.calc-field-head strong').first().innerText(),c.title);
   const content=await page.locator('.calc-search-lines').innerText();assert(content.includes('Recommended'));if(c.role==='ordinary'){assert((await page.locator('#calc-field-status').innerText()).includes('Recommended sequence'));assert((await page.locator('#calc-summary').innerText()).includes('Recommended move'));assert.equal(await page.locator('.calc-effects-layer').count(),0);}assert(!content.includes('conditional replays'));assert(!content.includes('Utility'));
   assert(await page.getByRole('button',{name:'Forecast',exact:true}).isVisible());assert.equal(await page.locator('.calc-search-valuation[open]').count(),0);
   if(c.role==='attack'){assert(content.includes('Arak'));assert(content.includes('B4'));assert(await page.locator('.calc-consequence-goal-scored').first().isVisible());assert(content.includes('Keep remaining positions'));assert.equal(await page.locator('.calc-corner-preview[open]').count(),0);}
   const layout=await page.locator('#main').evaluate(e=>({width:e.clientWidth,height:e.clientHeight,scrollWidth:e.scrollWidth,scrollHeight:e.scrollHeight}));assert(layout.scrollWidth<=layout.width+2&&layout.scrollHeight<=layout.height+2);views.push({role:c.role,viewport,...layout});await page.screenshot({path:`test-output/advice-clarity-native-${c.role}-${viewport.width}.png`});
   if(c.role==='attack'){
    await page.locator('.calc-corner-preview>summary').first().click();assert((await page.locator('.calc-corner-preview').first().innerText()).includes('Ground pass'));await page.screenshot({path:`test-output/advice-clarity-native-kick-${viewport.width}.png`});
   }
   await page.getByRole('button',{name:'Forecast',exact:true}).click();assert.equal(await page.locator('.calc-play-inspector[open]').count(),0);assert(!await page.locator('.calc-draw-container').innerText().then(s=>s.includes('The acting player does not belong')));await page.screenshot({path:`test-output/advice-clarity-native-forecast-${c.role}-${viewport.width}.png`});
  }
 }
 // A dangerous reply's cards/injuries remain visible on Advice, even while Forecast is closed.
 await page.evaluate(()=>{calc.panel='recommendations';const line=calc.recommendations.result.lines[0];line.opponent_reply.example=[{action:'hold',name:'Opponent',outcome:'Foul',contacts:[{offender_name:'Marker',victim_name:'Forward',resolution:{card:1,injured:true}}]}];render();});assert(await page.getByText('Yellow card: Marker',{exact:true}).first().isVisible());assert(await page.getByText('Injury: Forward',{exact:true}).first().isVisible());
 assert.deepEqual(errors,[]);const report={passed:true,version:'0.23.7',source_override:false,live_game_accessed:false,setups_tested:r.continuation_reviews,replays:r.replays,elapsed_ms:ms,cache_verified:true,conditional_goal:true,views,errors};fs.writeFileSync('test-output/advice-clarity-native-result.json',JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
