const fs=require('node:fs'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
(async()=>{const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS);try{
 const page=browser.contexts()[0].pages()[0],errors=[],views=[];page.on('pageerror',e=>errors.push(e.message));assert.equal(await page.evaluate(()=>invoke('app_version')),'0.23.6');await page.locator('#welcome-calculator').click();
 const attack=read('test-output/corner-diagnostics-observed/prediction-7.json').data;
 const defending=read('test-output/corner-defense-fixed-capture.json'),defense=read('test-output/live-adviser-default-corner-result.json');
 const cases=[{role:'attack',input:attack.input,result:attack.output.Ok,title:'Attacking corner setup',button:'Recommend corner attack',heading:'Attacking setup'},
 {role:'defense',input:{scene:defending.scene,context:defending.contact_context,snapshot:defending.draw_snapshot,nativeAiSnapshot:defending.native_ai_snapshot},result:defense,title:'Corner defense',button:'Recommend corner defense',heading:'Defensive setup'}];
 for(const viewport of [{width:1050,height:720},{width:1366,height:900}]){await page.setViewportSize(viewport);
  for(const c of cases){
   await page.evaluate(i=>{state.page='calculator';calc.preparationMode=null;resetCalculatorRestart();Object.assign(calc,{scene:i.scene,selected:i.scene.actor,source:'Recorded corner setup',contactContext:i.context,drawSnapshot:i.snapshot,nativeAiSnapshot:i.nativeAiSnapshot,penaltyReadout:null,panel:'recommendations',recommendations:null,matchPlan:null,recommendationIndex:0,recommendationStep:null});render();},c.input);
   assert.equal(await page.locator('#calc-evaluate').innerText(),c.button);assert.equal(await page.locator('.calc-field-head strong').first().innerText(),c.title);
   assert((await page.locator('.calc-advice-empty h3').innerText()).includes(c.role==='attack'?'attacking corner':'corner defense'));
   const instructions=await page.locator('#calc-summary').innerText();assert(instructions.includes(c.role==='attack'?'taker and attacking placements':'defender positions and marking'));
   await page.evaluate(({input,result})=>{calc.recommendations={result,captured:{scene:input.scene,context:input.context}};render();},c);
   assert((await page.locator('.calc-advice-line>summary b').first().innerText()).includes(c.heading));
   if(c.role==='attack')assert((await page.locator('.calc-search-lines').innerText()).includes('Zielinski'));
   const layout=await page.locator('#main').evaluate(e=>({width:e.clientWidth,height:e.clientHeight,scrollWidth:e.scrollWidth,scrollHeight:e.scrollHeight}));assert(layout.scrollWidth<=layout.width+2&&layout.scrollHeight<=layout.height+2);views.push({role:c.role,viewport,...layout});
   await page.screenshot({path:`test-output/corner-role-native-${c.role}-${viewport.width}.png`});
   await page.evaluate(()=>{calc.recommendations.result={...calc.recommendations.result,match_policy:true,live_predictive:true};render();});assert((await page.locator('.calc-advice-line>summary b').first().innerText()).includes(c.heading));
  }
 }
 assert.deepEqual(errors,[]);const report={passed:true,version:'0.23.6',source_override:false,live_game_accessed:false,engine_changed:false,attacking_capture_verified:true,plan_labels_verified:true,views,errors};fs.writeFileSync('test-output/corner-role-native-result.json',JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
