const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const live=JSON.parse(fs.readFileSync('test-output/penalty-resolution-live.json','utf8'));
const c=live.contact_context;c.manual_changes_allowed=true;c.game.duration=20;c.turn_state.terminated=false;c.turn_state.restart_active=false;
for(let i=0;i<2;i++)Object.assign(c.restarts[i],{phase:null,turns_remaining:i===1?3:0});
live.draw_snapshot.human=[false,true];
function backend(n,a){return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+(['list_substitutions','preview_substitution'].includes(n)?'preview_substitution':n)+'.exe'),[],{input:JSON.stringify(n==='calculate_play'?a.scene:a),encoding:'utf8',maxBuffer:30*1024*1024}));}
(async()=>{const browser=await chromium.launch({executablePath:process.env.FTAG_TEST_BROWSER,headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];page.on('pageerror',e=>errors.push(e.message));let published,evaluation;
 await page.exposeFunction('backendCall',(n,a)=>{if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='read_live_match')return live;
 if(n==='evaluate_turn')return evaluation=backend(n,{...a,options:{beam_width:2,max_actions:2,replay_budget:1,results:1}});
 if(['calculate_play','forecast_play','forecast_draws','list_substitutions','preview_substitution'].includes(n)){const r=backend(n,a);if(n==='preview_substitution')published=r;return r;}throw Error(n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(()=>{state.page='calculator';render();});await page.evaluate(()=>document.querySelector('#calc-live').onclick());
 await page.locator('[data-calc-panel="setup"]').click();await page.waitForSelector('#calc-sub-queue');
 const before=await page.evaluate(()=>JSON.stringify({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot}));
 const names=await page.locator('#calc-sub-out option').allTextContents();assert(names.length>0);
 const lastOut=await page.locator('#calc-sub-out option').last().getAttribute('value');await page.locator('#calc-sub-out').selectOption(lastOut);
 const lastIn=await page.locator('#calc-sub-in option').last().getAttribute('value');await page.locator('#calc-sub-in').selectOption(lastIn);

 await page.locator('#calc-analyze').click();await page.waitForSelector('.calc-search-dialog[open]');
 assert.match(await page.locator('.calc-search-lines').textContent(),/Queue substitution/);
 assert.match(await page.locator('[data-search-preview]').textContent(),/Select first substitution/);
 await page.locator('[data-search-preview]').click();await page.waitForSelector('#calc-sub-queue.calc-choice-preview');
 const recommended=evaluation.lines[0].steps[0].substitution_choice;
 assert.equal(Number(await page.locator('#calc-sub-out').inputValue()),recommended.outgoing);assert.equal(Number(await page.locator('#calc-sub-in').inputValue()),recommended.incoming);

 assert.equal(await page.evaluate(()=>JSON.stringify({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot})),before,'Selecting a recommendation only selects the controls');

 await page.locator('#calc-sub-queue').click();await page.waitForFunction(()=>calc.source.includes('at the next native substitution stoppage'));
 assert(published);const after=await page.evaluate(()=>({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot})),old=JSON.parse(before);
 assert.deepEqual(after.scene,old.scene);assert.deepEqual(after.snapshot,old.snapshot);assert.deepEqual(after.context.players,old.context.players);
 assert.deepEqual(after.context.campaign_generator,old.context.campaign_generator);assert.equal(after.context.game.duration,old.context.game.duration);
 assert.match(await page.locator('#calc-restart-undo').textContent(),/Undo substitution/);
 const overflow=await page.locator('.calculator-player').evaluate(el=>({scroll:el.scrollHeight,client:el.clientHeight}));assert(overflow.scroll<=overflow.client+2,JSON.stringify(overflow));
 await page.screenshot({path:'test-output/substitution-controls-ui.png'});
 await page.locator('#calc-restart-undo').click();assert.equal(await page.evaluate(()=>JSON.stringify({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot})),before);
 await page.evaluate(()=>{calc.contactContext.manual_changes_allowed=null;render();});assert.match(await page.locator('.calc-setup').textContent(),/Read the running game again/);assert.equal(await page.locator('#calc-sub-queue').count(),0);
 assert.deepEqual(errors,[]);console.log('PASS: native option list, queue, pending field/RNG immutability, undo, recommendation selection, legacy guard and compact squad panel');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
