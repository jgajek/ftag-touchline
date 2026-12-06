const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const live=JSON.parse(fs.readFileSync('test-output/substitution-controls-live.json','utf8')),c=live.contact_context;
c.manual_changes_allowed=true;c.penalty_manager_dispatch=false;c.game.duration=20;c.turn_state.terminated=false;c.ball_hand=false;c.ball_head=false;live.draw_snapshot.human=[false,true];
for(let i=0;i<2;i++)Object.assign(c.restarts[i],{phase:null,turns_remaining:i===1?1:0,goal_kick:false,free_kick:false,first_move:false,corner:false,throw_in:false});
c.restarts[1].phase={kind:'penalty',kick_team:1,active_team:1,move_count:1,throw_range:null,ball:c.ball_position,wall_position:null,victim_link_id:null,penalty:{taker:108,keeper:1,kick_position:[1,3],keeper_position:[0,3],continue_mode:false,fw_select:null,gk_select:null}};
function backend(n,a){return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+(['list_substitutions','preview_substitution'].includes(n)?'preview_substitution':n)+'.exe'),[],{input:JSON.stringify(n==='calculate_play'?a.scene:a),encoding:'utf8',maxBuffer:30*1024*1024}));}
(async()=>{const browser=await chromium.launch({executablePath:process.env.FTAG_TEST_BROWSER,headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];let result;
 page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(n,a)=>{if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='read_live_match')return live;if(['calculate_play','forecast_draws','forecast_play','list_substitutions','preview_substitution'].includes(n)){const r=backend(n,a);if(n==='preview_substitution')result=r;return r;}throw Error(n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(()=>{state.page='calculator';render();});await page.evaluate(()=>document.querySelector('#calc-live').onclick());await page.locator('[data-calc-panel="setup"]').click();await page.waitForSelector('#calc-sub-queue');
 assert.equal(await page.locator('#calc-sub-queue').textContent(),'Preview manager backup');assert.match(await page.locator('.calculator-player').textContent(),/without publishing or loading/);
 const before=await page.evaluate(()=>JSON.stringify({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot}));
 await page.locator('#calc-sub-queue').click();await page.waitForFunction(()=>calc.source.includes('does not publish or load'));
 const after=await page.evaluate(()=>({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot})),old=JSON.parse(before);
 assert.equal(result.saved_only,true);assert.equal(result.immediate,false);assert.deepEqual(after.scene,old.scene);assert.deepEqual(after.snapshot,old.snapshot);assert.deepEqual(after.context.players,old.context.players);assert.deepEqual(after.context.turn_state,old.context.turn_state);assert.deepEqual(after.context.campaign_generator,old.context.campaign_generator);
 for(let i=0;i<2;i++){assert.deepEqual(after.context.restarts[i].phase,old.context.restarts[i].phase);assert.deepEqual(after.context.restarts[i].roster.active,old.context.restarts[i].roster.active);}
 await page.screenshot({path:'test-output/penalty-substitution-ui.png'});
 await page.locator('#calc-restart-undo').click();assert.equal(await page.evaluate(()=>JSON.stringify({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot})),before);
 const phase=c.restarts[1].phase;c.restarts[1].phase=null;c.restarts[0].phase={...phase,kick_team:0,active_team:1,move_count:2,penalty:{...phase.penalty,taker:8,keeper:101,kick_position:[10,3],keeper_position:[11,3],fw_select:0}};
 await page.evaluate(()=>document.querySelector('#calc-live').onclick());await page.waitForSelector('#calc-sub-queue');assert.equal(await page.locator('#calc-sub-queue').textContent(),'Preview manager backup');
 await page.locator('#calc-sub-queue').click();await page.waitForFunction(()=>calc.source.includes('does not publish or load'));assert.equal(result.contact_context.restarts[0].phase.penalty.keeper,101);assert.equal(result.contact_context.restarts[0].phase.penalty.fw_select,0);assert.equal(result.saved_only,true);
 c.penalty_manager_dispatch=null;await page.evaluate(()=>document.querySelector('#calc-live').onclick());await page.waitForFunction(()=>document.querySelector('.calculator-player')?.textContent.includes('dispatch was not verified'));
 assert.equal(await page.locator('#calc-sub-queue').count(),0);assert.deepEqual(errors,[]);
 console.log('PASS: native saved-only penalty backup preview, unchanged participants/field/clock/RNG, undo and unverified-installation guard');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
