const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const base=JSON.parse(fs.readFileSync('test-output/penalty-resolution-live.json','utf8'));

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

function resolveFixture(kind,ended=false){const l=fixture(true),s=l.scene,c=l.contact_context,p=c.restarts[0].phase.penalty;
 s.ball=8;s.actor=108;s.action='precision';s.target=[11,3];c.restarts[0].ball_slot=7;c.restarts[1].ball_slot=-1;c.ball_position=s.players.filter(p=>p.id===8).map(p=>[p.x,p.y])[0];
 p.fw_select=3;p.gk_select=5;const shooter=s.players.find(p=>p.id===8);shooter.attributes[0]=1;if(shooter.post_condition_attributes)shooter.post_condition_attributes[0]=0;c.players[8].attribute_model.base[0]=1;c.game.duration=ended?c.turn_state.max_duration:20;c.turn_state.terminated=false;
 for(const r of c.restarts){if(!r.penalty_statistics_known){r.penalty_statistics_known=true;r.penalty_statistics=null;}}
 const word=y=>{let x=y>>>0;for(let i=0;i<2;i++)x=(y^(x>>>18))>>>0;y=x;for(let i=0;i<3;i++)x=(y^((x<<15)&0xefc60000))>>>0;y=x;for(let i=0;i<5;i++)x=(y^((x<<7)&0x9d2c5680))>>>0;y=x;for(let i=0;i<3;i++)x=(y^(x>>>11))>>>0;return x;};
 l.draw_snapshot.generator.words.fill(0);l.draw_snapshot.generator.cursor=0;l.draw_snapshot.generator.words[0]=word(kind==='miss'?0xffffffff:0);l.draw_snapshot.balanced=false;return l;}
(async()=>{const browser=await chromium.launch({...(process.env.FTAG_TEST_BROWSER?{executablePath:process.env.FTAG_TEST_BROWSER}:{channel:'msedge'}),headless:true});try{
 let live=resolveFixture('save'),result,evaluation;const errors=[];const page=await browser.newPage({viewport:{width:1366,height:768}});page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(n,a)=>{if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='read_live_match')return live;if(['calculate_play','forecast_play','forecast_draws','preview_restart','evaluate_turn'].includes(n)){const r=backend(n,a);if(n==='preview_restart')result=r;if(n==='evaluate_turn')evaluation=r;return r;}throw Error(n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);await page.evaluate(()=>{state.page='calculator';render();});
 for(const kind of ['save','miss','goal']){
  live=resolveFixture(kind);result=null;await page.evaluate(()=>document.querySelector('#calc-live').onclick());await page.waitForSelector('.calc-penalty-panel');assert.equal(await page.locator('[data-penalty-cell]:enabled').count(),6);
  assert.match(await page.locator('.calc-penalty-panel').textContent(),/Selected shooting target: Upper left/);
  await page.evaluate(()=>{calc.panel='draw';render();});
  await page.locator('[data-penalty-cell="'+(kind==='save'?3:0)+'"]').click();await page.waitForFunction(()=>calc.contactContext.restarts.every(r=>!r.phase));
  assert.equal(result.penalty_result.outcome,kind==='save'?'Penalty saved':kind==='miss'?'Penalty missed':'Penalty scored');
  assert.equal(result.penalty_result.accuracy_roll,kind==='miss'?99:0);assert.equal(result.contact_context.game.duration,live.contact_context.game.duration);
  assert.equal(result.contact_context.restarts[1].turns_remaining,3);assert.equal(result.contact_context.restarts[1].goal_kick,kind==='miss');assert.equal(result.contact_context.restarts[1].first_move,kind!=='save');assert.equal(result.contact_context.ball_hand,kind==='save');
  assert.deepEqual(await page.evaluate(()=>calc.drawSnapshot),result.draw_snapshot);assert.equal(result.draw_snapshot.generator.index,live.draw_snapshot.generator.index+result.raw.length);
  assert.match(await page.locator('#calc-source').textContent(),new RegExp(result.penalty_result.outcome));
  if(kind==='save')for(const p of result.scene.players)assert.equal(p.energy,live.scene.players.find(q=>q.id===p.id).energy,'saving does not spend field energy');
  await page.waitForSelector('#calc-draw-result .calc-cross-replay strong',{timeout:30000});
  assert.match(await page.locator('#calc-restart-undo').textContent(),/Undo penalty choice/);
  await page.screenshot({path:'test-output/penalty-resolution-'+kind+'-ui.png'});
  await page.locator('#calc-restart-undo').click();assert.equal(await page.locator('[data-penalty-cell]:enabled').count(),6);assert.deepEqual(await page.evaluate(()=>calc.drawSnapshot),live.draw_snapshot);
 }
 live=resolveFixture('save',true);await page.evaluate(()=>document.querySelector('#calc-live').onclick());await page.locator('#calc-analyze').click();await page.waitForSelector('.calc-search-dialog[open]');
 assert.equal(evaluation.lines[0].steps[0].action,'penalty_defend');assert.equal(evaluation.lines[0].steps[0].restart_choice.cell,3);assert.match(evaluation.lines[0].steps[0].outcome,/Penalty saved/);assert.ok(evaluation.lines.every(l=>l.complete&&l.stop==='Period ended'));
 const before=await page.evaluate(()=>JSON.stringify([calc.scene,calc.contactContext,calc.drawSnapshot]));await page.locator('[data-search-preview="0"]').click();assert.equal(await page.evaluate(()=>JSON.stringify([calc.scene,calc.contactContext,calc.drawSnapshot])),before);assert.equal(await page.locator('[data-penalty-cell="3"].calc-choice-preview').count(),1);
 assert.deepEqual(errors,[]);console.log('Native-backed goalkeeper penalty UI passed: save, miss, goal, native restarts, unchanged energy/time, RNG chaining, undo and deterministic save recommendation at period end.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
