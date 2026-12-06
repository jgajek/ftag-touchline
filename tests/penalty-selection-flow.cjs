const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const base=JSON.parse(fs.readFileSync('test-output/ordinary-shots-live.json','utf8'));

function backend(n,a){return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+n+'.exe'),[],{input:JSON.stringify(n==='calculate_play'?a.scene:a),encoding:'utf8',maxBuffer:30*1024*1024}));}

function fixture(defending=false){const live=structuredClone(base),s=live.scene,c=live.contact_context;
 s.actor=108;s.ball=108;s.target=[0,3];c.restarts[0].turns_remaining=0;c.restarts[1].turns_remaining=1;
 c.restarts[0].ball_slot=-1;c.restarts[1].ball_slot=7;
 for(const r of c.restarts)Object.assign(r,{first_move:false,free_kick:false,corner:false,throw_in:false,goal_kick:false,phase:null});
 c.ball_hand=false;c.ball_head=false;live.draw_snapshot.human=[false,true];
 for(const n of Object.values(c.players)){n.enhanced_control??=false;n.nice_lofted_pass_nation??=false;}
 const kick=defending?0:1,gate=kick===0?11:0;
 c.restarts[kick].phase={kind:'penalty',kick_team:kick,active_team:1,move_count:defending?2:1,throw_range:null,ball:c.ball_position,wall_position:null,penalty:{taker:defending?8:108,keeper:defending?101:1,kick_position:[kick===0?10:1,3],keeper_position:[gate,3],continue_mode:false,fw_select:defending?0:5,gk_select:null},victim_link_id:null};
 return live;}
(async()=>{const browser=await chromium.launch({...(process.env.FTAG_TEST_BROWSER?{executablePath:process.env.FTAG_TEST_BROWSER}:{channel:'msedge'}),headless:true});try{
 let live=fixture(),preview,evaluation;const errors=[];const page=await browser.newPage({viewport:{width:1366,height:768}});page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(n,a)=>{if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='read_live_match')return live;if(['calculate_play','forecast_play','forecast_draws','preview_restart','evaluate_turn'].includes(n)){const r=backend(n,a);if(n==='preview_restart')preview=r;if(n==='evaluate_turn')evaluation=r;return r;}throw Error(n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(()=>{state.page='calculator';render();});await page.evaluate(()=>document.querySelector('#calc-live').onclick());
 await page.waitForSelector('.calc-penalty-panel');assert.equal(await page.locator('[data-penalty-cell]:enabled').count(),6);
 assert.deepEqual(await page.locator('[data-penalty-cell]').evaluateAll(bs=>bs.map(b=>Number(b.dataset.penaltyCell))),[3,4,5,0,1,2]);
 const upper=await page.locator('[data-penalty-cell="3"]').boundingBox(),lower=await page.locator('[data-penalty-cell="0"]').boundingBox();assert.equal(upper.x,lower.x);assert.ok(upper.y<lower.y);
 assert.doesNotMatch(await page.locator('.calc-penalty-panel').textContent(),/Selected shooting target:/);
 const before=await page.evaluate(()=>JSON.stringify([calc.scene,calc.contactContext,calc.drawSnapshot]));
 await page.locator('#calc-analyze').click();await page.waitForSelector('.calc-search-dialog[open]');
 assert.ok(evaluation.lines.length);assert.ok(evaluation.lines.every(l=>l.complete&&l.stop==='Opponent restart decision'&&l.steps.length===1&&l.steps[0].action==='penalty_aim'&&l.steps[0].draws.length===0));
 assert.match(await page.locator('.calc-search-dialog').textContent(),/Aim penalty.*(Upper|Lower)/s);
 await page.locator('[data-search-preview="0"]').click();assert.equal(await page.evaluate(()=>JSON.stringify([calc.scene,calc.contactContext,calc.drawSnapshot])),before);
 assert.equal(await page.locator('[data-penalty-cell].calc-choice-preview').count(),1);
 await page.locator('[data-penalty-cell="0"]').click();await page.waitForFunction(()=>calc.contactContext.restarts[1].phase?.move_count===2);
 assert.equal(preview.contact_context.restarts[1].phase.penalty.fw_select,0);assert.equal(preview.contact_context.restarts[1].phase.penalty.gk_select,null);
 assert.equal(await page.locator('[data-penalty-cell]:enabled').count(),0);assert.match(await page.locator('.calc-penalty-panel').textContent(),/Opponent penalty decision/);
 assert.deepEqual(preview.scene,live.scene);assert.deepEqual(preview.contact_context.players,live.contact_context.players);assert.equal(preview.contact_context.game.duration,live.contact_context.game.duration);
 assert.deepEqual(await page.evaluate(()=>calc.drawSnapshot),live.draw_snapshot);
 await page.screenshot({path:'test-output/penalty-aim-opponent-boundary.png'});
 await page.locator('#calc-restart-undo').click();assert.equal(await page.locator('[data-penalty-cell]:enabled').count(),6);
 await page.screenshot({path:'test-output/penalty-aim-controls.png'});
 live=fixture(true);await page.evaluate(()=>document.querySelector('#calc-live').onclick());await page.waitForFunction(()=>calc.contactContext.restarts[0].phase?.kind==='penalty');
 assert.equal(await page.locator('[data-penalty-cell]:enabled').count(),0);assert.match(await page.locator('.calc-penalty-panel').textContent(),/Read the running game again to capture/);assert.match(await page.locator('.calc-penalty-panel').textContent(),/Selected shooting target: Lower left/);
 const panel=await page.locator('.calc-penalty-panel').boundingBox();assert.ok(panel.y+panel.height<=730,'penalty controls fit above footer at 768px height');
 assert.deepEqual(errors,[]);console.log('Native-backed penalty aiming passed: six cells, recommendation labels, review-only focus, zero-cell selection, no time/energy/RNG change, opponent boundary, undo and legacy-capture refresh guard.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
