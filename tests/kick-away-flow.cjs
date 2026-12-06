const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const live=JSON.parse(fs.readFileSync('test-output/penalty-readout-live.json','utf8')),s=live.scene,c=live.contact_context;
const a=s.players.find(p=>p.id===2),tile=[4,5,6,7,3].flatMap(x=>[[x,2],[x,1]]).find(([x,y])=>!s.players.some(p=>p.id!==2&&p.x===x&&p.y===y));
assert(tile);a.x=tile[0];a.y=tile[1];s.actor=2;s.ball=2;s.action='kickaway';s.target=[a.x,0];s.receiver=null;
c.players[2].position=tile;c.players[2].attribute_model.position=tile;c.ball_position=tile;c.ball_hand=false;c.ball_head=false;c.ball_reflect=null;c.game.ball_team_turn=0;c.turn_state.ball_age=2;c.turn_state.terminated=false;c.turn_state.restart_active=false;c.use_wait=false;
for(let i=0;i<2;i++)Object.assign(c.restarts[i],{phase:null,turns_remaining:i===0?3:0,ball_slot:i===0?1:-1,first_move:false,free_kick:false,corner:false,throw_in:false,goal_kick:false});
live.penalty_readout=null;live.draw_snapshot.human=[true,false];live.source='Native waiting-mode fixture';
function backend(n,a){return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+n+'.exe'),[],{input:JSON.stringify(n==='calculate_play'?a.scene:a),encoding:'utf8',maxBuffer:30*1024*1024,stdio:['pipe','pipe','pipe']}));}
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];let result;
 page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(n,a)=>{if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='read_live_match')return live;if(['calculate_play','forecast_play'].includes(n)){const r=backend(n,a);if(n==='forecast_play')result=r;return r;}throw Error(n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(()=>{state.page='calculator';render();});await page.evaluate(()=>document.querySelector('#calc-live').onclick());
 await page.waitForFunction(()=>calc.analysis?.legal===false);assert.match(await page.locator('#calc-summary').textContent(),/disabled in this game mode/);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays(calc.scene.target).includes('kickaway')),false);
 c.use_wait=true;await page.evaluate(()=>document.querySelector('#calc-live').onclick());await page.waitForFunction(()=>calc.analysis?.legal===true);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays(calc.scene.target).includes('kickaway')),true);
 const before=await page.evaluate(()=>JSON.stringify({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot}));
 await page.locator('[data-calc-panel="draw"]').click();await page.waitForFunction(()=>calc.drawResult?.includes('Ball kicked out'));
 assert(result.stages.some(s=>s.kind==='kick-away'&&s.rolls===null));assert.equal(result.contact_context.restarts[1].phase.kind,'throw_in');assert.equal(result.contact_context.restarts[1].phase.active_team,1);
 assert.equal(await page.evaluate(()=>JSON.stringify({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot})),before);
 await page.screenshot({path:'test-output/kick-away-ui.png'});
 c.turn_state.ball_age=0;await page.evaluate(()=>document.querySelector('#calc-live').onclick());await page.waitForFunction(()=>calc.analysis?.legal===false);
 assert.match(await page.locator('#calc-summary').textContent(),/immediately after possession changes/);assert.deepEqual(errors,[]);
 console.log('PASS: native mode and age gates, contextual pitch target, full Rust kick-away/throw-in replay and immutable captured state');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
