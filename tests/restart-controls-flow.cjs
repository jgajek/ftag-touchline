const fs=require('node:fs'),path=require('node:path'),{pathToFileURL}=require('node:url'),{execFileSync}=require('node:child_process'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const snapshot=JSON.parse(fs.readFileSync('tests/fixtures/draw-snapshot.json','utf8'));
function fixture(kind){
 const p=(id,team,x,y,cls,name)=>({id,team,x,y,class:cls,name,attributes:[10,50,30,20],giftedness:0,energy:100,max_energy:100,class_active:true,abilities:id===2?{skill_throw_in:2}:{}});
 const scene={players:[p(1,0,0,3,'GK','Home keeper'),p(2,0,4,2,'M','Thrower'),p(3,0,6,3,'F','Receiver'),p(101,1,11,3,'GK','Away keeper'),p(102,1,4,4,'D','Marker'),p(103,1,6,4,'M','Midfielder')],actor:2,ball:2,target:[6,3],action:'pass',rng:'normal',weather:'normal',genius_factor:3};
 const ball=kind==='throw_in'?[5,-1]:[11,0],phase={kind,kick_team:0,active_team:0,move_count:0,throw_range:null,ball,wall_position:null,penalty:null,victim_link_id:null};
 const context={campaign_generator:structuredClone(snapshot.generator),game:{teams:[{},{}],duration:20,action_duration:2,ball_team_turn:-1,injuries_enabled:true,injury_limit:null,easy_start:false,difficult_start:false,objective:null,force_foul:false,force_injury:false,force_card:0,tutorial_foul:0,tutorial_injury:0},turn_state:{duration_base:0,max_duration:45,duration_extra:0,duration_extra_locked:false,period:1,actions_per_turn:3,ball_age:0,skip:[false,false],extra_points:[0,0],restart_active:true,terminated:false},players:Object.fromEntries(scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],start_position:[p.x,p.y],role:p.class==='GK'?'gk':p.class==='D'?'df':'mf',energy:100}])),restarts:[{throw_in:false,corner:false,free_kick:false,turns_remaining:kind==='throw_in'?2:3,ball_slot:-1,phase,corner_cover:[]},{throw_in:false,corner:false,free_kick:false,turns_remaining:0,ball_slot:-1,phase:null,corner_cover:[]}],ball_hand:false,ball_head:false,ball_position:ball};
 return {scene,contact_context:context,draw_snapshot:structuredClone(snapshot),source:'Live match · restart fixture',notices:[]};
}
const invoke=(name,args)=>JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+name+'.exe'),[],{input:JSON.stringify(name==='calculate_play'?args.scene:args),encoding:'utf8'}));
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 let live=fixture('throw_in'),calls=[];
 const page=await browser.newPage({viewport:{width:1440,height:900}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(name,args)=>{calls.push(name);if(name==='app_version')return '0.14.0';if(name==='discover_saves')return [];if(name==='read_live_match')return structuredClone(live);if(['calculate_play','preview_restart','forecast_play','forecast_cross','forecast_draws'].includes(name))return invoke(name,args);throw Error(name);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(name,args)=>window.backendCall(name,args)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);await page.evaluate(()=>{state.page='calculator';render();});
 const read=async()=>{await page.locator('#calc-live').click();await page.waitForFunction(()=>!!calculatorRestartPhase());};
 const count=async n=>page.waitForFunction(n=>calculatorRestartPhase()?.move_count===n,n);
 const place=async(player,x,y,n)=>{await page.locator('#calc-restart-player').selectOption(String(player));await page.locator(`[data-calc-tile="${x},${y}"]`).click();await page.locator('#calc-restart-place').click();await count(n);};
 for(const kind of ['throw_in','corner']){
  live=fixture(kind);await read();
  const original=await page.evaluate(()=>JSON.stringify([calc.scene,calc.contactContext,calc.drawSnapshot]));
  assert.equal(await page.locator('#calc-restart-skip').isDisabled(),true,'initial taker selection cannot be skipped');
  assert.equal(await page.locator('#calculator-svg .ball-owner').count(),0,'loose restart has no fictitious carrier');
  assert.equal(await page.locator('.calc-play-arrow').count(),0);
  assert.equal(await page.locator('#calc-restart-player option[value="1"]').count(),0,'keeper excluded from selection');
  await page.locator('[data-calc-panel="draw"]').click();assert.match(await page.locator('#calc-turn-status').textContent(),/Home placements/);assert.match(await page.locator('#calc-draw-result').textContent(),/placements do not consume RNG/);await page.locator('[data-calc-panel="player"]').click();
  const ordinary=calls.filter(n=>n==='calculate_play').length;
  await page.locator('#calc-restart-player').selectOption('2');await page.locator('#calc-restart-place').click();await count(1);
  assert.equal(await page.locator('#calculator-svg .ball-owner').count(),1);
  if(kind==='throw_in'){
   await page.locator('#calc-restart-player').selectOption('3');await page.locator('[data-calc-tile="1,6"]').click();assert.equal(await page.locator('#calc-restart-place').isDisabled(),true,'outside throw range disabled');
   await place(3,5,1,2);await place(102,6,2,3);
  }else{
   await place(3,10,3,2);await page.locator('#calc-restart-skip').click();await count(3);
   await page.locator('#calc-restart-player').selectOption('102');await page.locator('[data-calc-tile="9,2"]').click();
   assert.equal(await page.locator('#calc-restart-cover').count(),1);assert.match(await page.locator('#calc-restart-place').textContent(),/Confirm marking/);
   for(const [width,height] of [[1440,900],[1366,768],[1050,720]]){await page.setViewportSize({width,height});await page.screenshot({path:`test-output/restart-controls-marking-${width}.png`});assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'marking controls fit '+width);assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));}
   await page.locator('#calc-restart-place').click();await count(4);
   assert.deepEqual(await page.evaluate(()=>calc.contactContext.restarts[1].corner_cover),[{source:102,target:3,p0:[9,2],p1:[10,3]}]);
  }
  assert.equal(calls.filter(n=>n==='calculate_play').length,ordinary,'placements do not request ordinary action forecasts');
  for(const [width,height] of [[1440,900],[1366,768],[1050,720]]){await page.setViewportSize({width,height});await page.screenshot({path:`test-output/restart-controls-${kind}-${width}.png`});assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'restart fits '+kind+' '+width);assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),'no horizontal overflow');}
  await page.locator('#calc-restart-skip').click();await page.waitForFunction(()=>!calculatorRestartPhase());await page.waitForFunction(()=>!!calc.analysis);
  assert.equal(await page.evaluate(()=>calc.contactContext.restarts[0].turns_remaining),kind==='throw_in'?3:2);
  assert.equal(await page.evaluate(()=>calc.contactContext.game.duration),20);
  assert.deepEqual(await page.evaluate(()=>calc.drawSnapshot),live.draw_snapshot,'placements preserve full RNG snapshot');
  while(await page.evaluate(()=>calc.restartHistory?.length||0)){const length=await page.evaluate(()=>calc.restartHistory.length);await page.locator('#calc-restart-undo').click();await page.waitForFunction(n=>calc.restartHistory.length===n-1,length);}
  assert.equal(await page.evaluate(()=>JSON.stringify([calc.scene,calc.contactContext,calc.drawSnapshot])),original,'undo restores original capture exactly');
  assert.equal(await page.evaluate(()=>localStorage.getItem('touchline.play-lab.v2')?.includes('generator')),false);
 }
 live=fixture('free_kick');
 Object.assign(live.contact_context.restarts[0].phase,{ball:[6,3],wall_position:[7,3],active_team:1});
 live.contact_context.restarts[0].turns_remaining=0;live.contact_context.restarts[1].turns_remaining=4;
 live.scene.ball=0;live.contact_context.ball_position=[6,3];
 await read();assert.match(await page.locator('.calc-restart-heading').textContent(),/Free-kick setup/);
 const freeBefore=await page.evaluate(()=>JSON.stringify([calc.scene,calc.contactContext,calc.drawSnapshot]));
 assert.equal(await page.locator('#calc-restart-skip').isDisabled(),false,'defenders can skip all wall placements');
 await place(102,7,3,1);await page.locator('#calc-restart-player').selectOption('103');await page.locator('[data-calc-player="102"]').click();await page.locator('#calc-restart-place').click();await count(2);
 assert.equal(await page.evaluate(()=>calc.contactContext.wall_members[1].length),2,'multiple players share the wall square');
 await page.locator('#calc-restart-skip').click();await count(4);
 assert.equal(await page.locator('#calc-restart-skip').isDisabled(),true,'free-kick taker selection mandatory');
 assert.match(await page.locator('#calc-restart-place').textContent(),/Set free-kick taker/);
 await page.locator('#calc-restart-player').selectOption('2');await page.locator('#calc-restart-place').click();await count(5);
 await page.locator('#calc-restart-player').selectOption('3');await page.locator('[data-calc-player="102"]').click();
 assert.equal(await page.locator('#calc-restart-place').isDisabled(),true,'attackers cannot overlap the wall');
 for(const [width,height] of [[1440,900],[1366,768],[1050,720]]){await page.setViewportSize({width,height});await page.screenshot({path:`test-output/restart-controls-free-kick-${width}.png`});assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'free kick controls fit '+width);}
 await page.locator('#calc-restart-skip').click();await page.waitForFunction(()=>!calculatorRestartPhase());
 assert.deepEqual(await page.evaluate(()=>[calc.scene.actor,calc.scene.action,calc.scene.target]),[2,'precision',[11,3]]);
 assert.equal(await page.evaluate(()=>calc.contactContext.restarts[0].turns_remaining),2);
 assert.deepEqual(await page.evaluate(()=>calc.drawSnapshot),live.draw_snapshot);
 while(await page.evaluate(()=>calc.restartHistory?.length||0)){const n=await page.evaluate(()=>calc.restartHistory.length);await page.locator('#calc-restart-undo').click();await page.waitForFunction(n=>calc.restartHistory.length===n-1,n);}
 assert.equal(await page.evaluate(()=>JSON.stringify([calc.scene,calc.contactContext,calc.drawSnapshot])),freeBefore);
 assert.deepEqual(errors,[]);console.log('Restart controls passed with real Rust backend: taker/receiver/defender selection, marking, initial skip restriction, exact undo and RNG isolation, compact layouts.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exit(1);});
