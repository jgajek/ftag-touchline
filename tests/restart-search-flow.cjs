const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const base=JSON.parse(fs.readFileSync('tests/fixtures/draw-snapshot.json','utf8'));base.human=[true,false];
function fixture(kind){
 const player=(id,team,x,y,cls,name)=>({id,team,x,y,class:cls,name,attributes:[10,50,30,20],giftedness:0,energy:100,max_energy:100,class_active:true,abilities:id===2?{skill_throw_in:2,skill_corner_maple:2}:{}});
 const scene={players:[player(1,0,0,3,'GK','Home keeper'),player(2,0,4,2,'M','Taker'),player(3,0,6,3,'F','Receiver'),player(101,1,11,3,'GK','Away keeper'),player(102,1,4,4,'D','Marker'),player(103,1,6,4,'M','Midfielder')],actor:2,ball:2,target:[6,3],action:'pass',rng:'normal',weather:'normal',genius_factor:3};
 const ball=kind==='throw_in'?[5,-1]:[11,0];
 const roster=side=>({human:side===0,profile:true,local:true,automatic:false,top_club:false,score:0,match_id:null,team_fields:[],players:[],replacement:{kind:'null'},active:scene.players.filter(p=>p.team===side).map((p,i)=>({field_id:p.id,manage_id:i,link_id:p.id,card:0,injured:false,energy:100,position:[p.x,p.y],start_position:[p.x,p.y],class_exp:[],success_count:0})),changed:[],disabled:[]});
 const context={campaign_generator:structuredClone(base.generator),game:{teams:[{},{}],duration:20,action_duration:2,ball_team_turn:-1,injuries_enabled:true,injury_limit:null,easy_start:false,difficult_start:false,objective:null,force_foul:false,force_injury:false,force_card:0,tutorial_foul:0,tutorial_injury:0},turn_state:{duration_base:0,max_duration:45,duration_extra:0,duration_extra_locked:false,period:1,actions_per_turn:3,ball_age:0,skip:[false,false],extra_points:[0,0],restart_active:true,terminated:false},players:Object.fromEntries(scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],start_position:[p.x,p.y],role:p.class==='GK'?'gk':'mf',energy:100}])),restarts:[{roster:roster(0),throw_in:false,corner:false,free_kick:false,turns_remaining:kind==='throw_in'?2:3,ball_slot:-1,phase:{kind,kick_team:0,active_team:0,move_count:0,throw_range:null,ball,wall_position:null,penalty:null},corner_cover:[]},{roster:roster(1),throw_in:false,corner:false,free_kick:false,turns_remaining:0,ball_slot:-1,phase:null,corner_cover:[]}],ball_hand:false,ball_head:false,ball_position:ball};
 return {scene,contact_context:context,draw_snapshot:structuredClone(base),source:'Captured restart fixture',notices:[]};
}
function backend(name,args){return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+name+'.exe'),[],{input:JSON.stringify(name==='calculate_play'?args.scene:args),encoding:'utf8',maxBuffer:20*1024*1024}));}
function apply(live,choice){const r=backend('preview_restart',{scene:live.scene,context:live.contact_context,choice});return {...live,scene:r.scene,contact_context:r.contact_context};}
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];let live,result,calls=[];
 page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(n,a)=>{
  calls.push(n);if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='read_live_match')return live;
  if(n==='evaluate_turn')return result=backend(n,a);
  if(['preview_restart','calculate_play','forecast_play','forecast_cross','forecast_draws'].includes(n))return backend(n,a);
  throw Error(n);
 });
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);await page.evaluate(()=>{state.page='calculator';render();});
 const read=async()=>{await page.locator('#calc-live').click();await page.waitForFunction(()=>!!calculatorRestartPhase());};
 const state=()=>page.evaluate(()=>JSON.stringify([calc.scene,calc.contactContext,calc.drawSnapshot]));
 const evaluate=async()=>{await page.locator('#calc-analyze').click();await page.locator('.calc-search-dialog[open]').waitFor({timeout:60000});};
 for(const kind of ['throw_in','corner']){
  live=fixture(kind);await read();const before=await state(),prior=calls.filter(n=>n==='preview_restart').length;
  await evaluate();assert.equal(result.initial_phase,kind);assert.ok(result.lines.every(l=>l.complete&&l.stop==='Opponent restart decision'));
  assert.ok(result.lines.every(l=>l.steps.every(s=>s.draws.length===0&&s.restart_choice)));
  assert.match(await page.locator('.calc-search-dialog').textContent(),/placements/);
  assert.equal(await state(),before);
  for(const [width,height] of [[1366,768],[1050,720]]){
   await page.setViewportSize({width,height});assert.ok(await page.locator('.calc-search-dialog').evaluate(e=>e.scrollHeight<=e.clientHeight+2&&e.scrollWidth<=e.clientWidth+2));
   await page.screenshot({path:`test-output/restart-search-${kind}-${width}.png`});
  }
  const first=result.lines[0].steps[0];assert.equal(first.restart_choice.kind,'place');assert.equal(first.actor,2);
  await page.locator('[data-search-preview="0"]').click();await page.locator('.calc-search-dialog').waitFor({state:'detached'});
  assert.equal(await state(),before,'preview selects a control without applying the choice');
  assert.equal(calls.filter(n=>n==='preview_restart').length,prior);
  assert.equal(await page.locator('#calc-restart-player').inputValue(),String(first.actor));
  assert.equal(await page.locator('#calc-restart-place.calc-choice-preview').count(),1);
  await page.locator('#calc-restart-place').click();await page.waitForFunction(()=>calculatorRestartPhase()?.move_count===1);
  assert.equal(await page.evaluate(()=>calc.contactContext.game.duration),20);
  assert.deepEqual(await page.evaluate(()=>calc.drawSnapshot),live.draw_snapshot);
 }
 live=fixture('corner');live=apply(live,{kind:'place',player:2,position:[11,0]});live=apply(live,{kind:'place',player:3,position:[10,3]});live=apply(live,{kind:'skip'});live.draw_snapshot.human=[false,true];
 await read();let before=await state();await evaluate();assert.equal(result.human_team,1);assert.ok(result.lines[0].steps.some(s=>s.restart_choice.kind==='cover'));
 assert.equal(result.lines[0].stop,'Opponent turn');const choice=result.lines[0].steps[0].restart_choice;assert.equal(choice.kind,'cover');
 await page.locator('[data-search-preview="0"]').click();await page.locator('.calc-search-dialog').waitFor({state:'detached'});
 assert.equal(await state(),before);assert.equal(await page.locator('#calc-restart-cover').inputValue(),String(choice.target));
 await page.locator('#calc-restart-place').click();await page.waitForFunction(()=>calculatorRestartPhase()?.move_count===4);
 assert.ok((await page.evaluate(()=>calc.contactContext.restarts[1].corner_cover)).some(r=>r.source===choice.player&&r.target===choice.target));
 // A reachable final defensive step with both outfield players already used.
 live=apply(live,{kind:'cover',player:102,position:[9,2],target:3});live=apply(live,{kind:'place',player:103,position:[8,5]});
 await read();before=await state();await evaluate();assert.equal(result.lines[0].steps[0].actor,null);assert.equal(result.lines[0].steps[0].restart_choice.kind,'skip');
 assert.match(await page.locator('.calc-search-dialog').textContent(),/Finish placements/);
 await page.locator('[data-search-preview="0"]').click();await page.locator('.calc-search-dialog').waitFor({state:'detached'});
 assert.equal(await state(),before);assert.equal(await page.locator('#calc-restart-skip.calc-choice-preview').count(),1);
 assert.deepEqual(errors,[]);console.log('Restart search UI passed with Rust: attacking and defensive setup, marking, final skip, immutable state/RNG, review-only preview and compact layouts.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
