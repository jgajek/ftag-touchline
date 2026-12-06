const fs=require('node:fs'),assert=require('node:assert/strict'),{chromium}=require('playwright');
(async()=>{const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS);try{
 const page=browser.contexts()[0].pages()[0],errors=[],views=[];page.on('pageerror',e=>errors.push(e.message));
 assert.equal(await page.evaluate(()=>invoke('app_version')),'0.23.10');
 const capture=JSON.parse(fs.readFileSync('tests/fixtures/keeper-reply-search.json','utf8'));
 const result=JSON.parse(fs.readFileSync('test-output/live-adviser-default-corner-result.json','utf8'));
 result.initial_phase=null;result.elapsed_ms=1;result.lines=result.lines.slice(0,1);
 result.lines[0].corner_attack=null;result.lines[0].goals=[0,0];result.lines[0].opponent_reply=null;
 result.lines[0].complete=false;result.lines[0].stop='Search replay budget reached';
 await page.evaluate(({capture,result})=>{state.page='calculator';calc.scene=capture.scene;calc.contactContext=capture.context;calc.drawSnapshot=capture.snapshot;calc.recommendations={result,captured:{scene:capture.scene,context:capture.context}};calc.panel='recommendations';render();},{capture,result});
 assert.match(await page.locator('.calc-advice-line summary').first().textContent(),/Partial turn · AI reply not predicted/);
 assert.match(await page.locator('.calc-advice-line[open] .calc-forecast-scope').textContent(),/before finishing your turn/);
 for(const width of [1050,1366]){await page.setViewportSize({width,height:768});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));await page.screenshot({path:`test-output/forecast-status-native-${width}.png`});views.push({width,height:768});}
 await page.evaluate(()=>{calc.panel='draw';render();});
 assert.match(await page.locator('.calc-draw-container .calc-native-reply').textContent(),/Partial turn/);
 assert.doesNotMatch(await page.locator('.calc-draw-container .calc-native-reply').textContent(),/next setup decision/);
 await page.evaluate(()=>{const l=calc.recommendations.result.lines[0];l.complete=true;l.stop='Period ended';render();});
 assert.match(await page.locator('.calc-draw-container .calc-native-reply').textContent(),/Period ends · No AI reply needed/);
 await page.evaluate(()=>{calc.recommendations.result.lines[0].opponent_reply={native_ai:{available:false,opponent_scores:null,reason:'Native reply could not be completed: test <img src=x>'},example:[],replays:0};render();});
 const forecast=page.locator('.calc-draw-container .calc-native-reply');
 assert.match(await forecast.textContent(),/Native reply could not be completed: test <img src=x>/);
 assert(await forecast.locator('p').first().isVisible());assert.equal(await forecast.locator('img').count(),0);
 await page.evaluate(()=>{const r=calc.recommendations.result.lines[0].opponent_reply;r.ending={kind:'corner',title:'Corner kick · Opponent',detail:'Your setup decision is next.'};r.native_ai.reason='Native reply reaches your restart placement; subsequent opponent play depends on your choice';render();});
 assert.match(await forecast.textContent(),/Setup decision next/);
 const live=JSON.parse(fs.readFileSync('test-output/wojtyra-halftime-live.json','utf8').replace(/^\uFEFF/,''));
 for(const priority of ['balanced','energy']){
  const advice=JSON.parse(fs.readFileSync(`test-output/wojtyra-halftime-${priority}-final.json`,'utf8'));
  await page.evaluate(({live,advice,priority})=>{calc.scene=live.scene;calc.contactContext=live.contact_context;calc.drawSnapshot=live.draw_snapshot;calc.recommendations=null;calc.halftimeAdvice={...advice,manager_options:live.halftime_advice.manager_options,manager_note:live.halftime_advice.manager_note};calc.searchPriority=priority;render();},{live,advice,priority});
  if(priority==='balanced'){assert(await page.getByText('Wojtyra · 48 energy',{exact:true}).isVisible());assert(await page.getByText(advice.fatigue.find(p=>p.name==='Wojtyra').reason,{exact:true}).isVisible());}
  else assert(await page.getByText('Wojtyra → Andrzejczak',{exact:true}).isVisible());
  for(const width of [1050,1366]){await page.setViewportSize({width,height:720});const layout=await page.locator('#main').evaluate(e=>({width:e.clientWidth,height:e.clientHeight,scrollWidth:e.scrollWidth,scrollHeight:e.scrollHeight}));assert(layout.scrollWidth<=layout.width+2&&layout.scrollHeight<=layout.height+2,JSON.stringify(layout));await page.screenshot({path:`test-output/halftime-fatigue-native-${priority}-${width}.png`});views.push({priority,width,height:720,...layout});}
 }
 assert.deepEqual(errors,[]);const report={passed:true,version:'0.23.10',compiled_ui:true,fixture_only:true,game_accessed:false,source_override:false,views,errors};fs.writeFileSync('test-output/forecast-status-native-result.json',JSON.stringify(report,null,2));console.log(JSON.stringify(report));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
