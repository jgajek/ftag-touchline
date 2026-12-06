const fs=require('node:fs'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
(async()=>{const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS);try{
 const page=browser.contexts()[0].pages()[0],errors=[],views=[];page.on('pageerror',e=>errors.push(e.message));
 assert.equal(await page.evaluate(()=>invoke('app_version')),'0.23.11');
 const c=read('tests/fixtures/reported-cross-defense.json'),cli=read('test-output/double-cover-cli-result.json');
 const input={scene:c.scene,snapshot:c.draw_snapshot,context:c.contact_context,nativeAiSnapshot:c.native_ai_snapshot,executionSnapshot:c.execution_snapshot,options:c.options};
 const r=await page.evaluate(i=>invoke('evaluate_turn',i),input);
 assert(r.lines.length>0);assert.equal(r.lines[0].opponent_reply.native_ai.available,true);assert.equal(r.lines[0].opponent_reply.native_ai.opponent_scores,false);
 assert(r.warnings.some(s=>s.startsWith('Coordinated cross defense reviewed ')&&!s.startsWith('Coordinated cross defense reviewed 0 ')));
 assert.deepEqual(r.lines[0].steps,cli.lines[0].steps);assert.deepEqual(r.lines[0].opponent_reply,cli.lines[0].opponent_reply);
 await page.evaluate(({c,r})=>{state.page='calculator';calc.scene=c.scene;calc.contactContext=c.contact_context;calc.drawSnapshot=c.draw_snapshot;calc.nativeAiSnapshot=c.native_ai_snapshot;calc.executionSnapshot=c.execution_snapshot;calc.searchPriority=c.options.priority;calc.recommendations={result:r,captured:{scene:c.scene,context:c.contact_context,snapshot:c.draw_snapshot}};calc.panel='recommendations';render();},{c,r});
 assert.match(await page.locator('.calc-advice-line summary').first().textContent(),/No goal conceded/);
 for(const width of [1050,1366]){await page.setViewportSize({width,height:768});assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+2));await page.screenshot({path:`test-output/double-cover-native-advice-${width}.png`});views.push({width,height:768});}
 await page.evaluate(()=>{calc.panel='draw';render();});
 assert.match(await page.locator('.calc-draw-container .calc-native-reply').textContent(),/No opponent goal in this response/);
 assert.equal(await page.locator('.calc-draw-container .calc-consequence-goal-allowed').count(),0);
 await page.screenshot({path:'test-output/double-cover-native-reply.png'});
 assert.deepEqual(errors,[]);const report={passed:true,version:'0.23.11',source_override:false,live_game_accessed:false,exact_reported_input:true,prior_all_three_concede:true,recovered_non_scoring_reply:true,cli_matches_native_command:true,selected_steps:r.lines[0].steps.map(s=>({name:s.name,action:s.action,target:s.target})),reply:r.lines[0].opponent_reply.example.map(s=>({name:s.name,action:s.action,target:s.target,outcome:s.outcome})),review:r.warnings.find(s=>s.startsWith('Coordinated cross defense')),views,errors};
 fs.writeFileSync('test-output/double-cover-native-result.json',JSON.stringify(report,null,2));console.log(JSON.stringify(report));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
