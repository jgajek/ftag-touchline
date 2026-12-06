const fs=require('fs'),path=require('path'),{pathToFileURL}=require('url'),{execFileSync}=require('child_process'),{chromium}=require('playwright'),assert=require('assert/strict');
const cli=n=>path.resolve('src-tauri/target/release/examples/'+n+'.exe');
const snapshot=JSON.parse(fs.readFileSync('tests/fixtures/draw-snapshot.json','utf8'));
snapshot.balanced=false;snapshot.low_random=0;snapshot.generator.words=Array(624).fill(0);snapshot.generator.cursor=0;
const player=(id,team,x,y,cls,attributes)=>({id,team,x,y,class:cls,attributes,name:'Player '+id,giftedness:0,energy:100,max_energy:100,class_active:true,abilities:{}});
const scene={players:[player(1,0,4,1,'LM',[1,10,1,10]),player(2,1,6,2,'D',[1,10,100/3,1])],actor:1,ball:1,target:[8,1],action:'flankrun',rng:'normal',weather:'normal',genius_factor:3};
const context={campaign_generator:structuredClone(snapshot.generator),game:{teams:[{},{}],duration:20,action_duration:2,ball_team_turn:0,injuries_enabled:true,injury_limit:null,easy_start:false,difficult_start:false,objective:null,force_foul:false,force_injury:false,force_card:0,tutorial_foul:0,tutorial_injury:0},players:Object.fromEntries(scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}])),restarts:[{throw_in:false,corner:false,free_kick:false,turns_remaining:0,ball_slot:0},{throw_in:false,corner:false,free_kick:false,turns_remaining:0,ball_slot:0}],ball_hand:false,ball_head:false,ball_position:[4,1]};
const live={scene,source:'Live match · movement fixture',notices:[],draw_snapshot:snapshot,contact_context:context};
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 let latestReplay;
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(name,args)=>{
  if(name==='app_version')return '0.14.0';if(name==='discover_saves')return [];if(name==='read_live_match')return live;
  if(name==='calculate_play')return JSON.parse(execFileSync(cli(name),[],{input:JSON.stringify(args.scene),encoding:'utf8'}));
  if(name==='forecast_play'){latestReplay=JSON.parse(execFileSync(cli(name),[],{input:JSON.stringify(args),encoding:'utf8'}));return latestReplay;}
  throw Error(name);
 });
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(()=>{state.page='calculator';render()});await page.locator('#calc-live').click();
 await page.waitForFunction(()=>calc.contactContext&&calc.analysis?.legal);
 await page.locator('[data-calc-panel=draw]').click();
 await page.waitForFunction(()=>calc.drawResult?.includes('Run rerouted'));
 assert.match(await page.locator('#calc-summary').textContent(),/seeded play/);
 assert.doesNotMatch(await page.locator('#calc-summary').textContent(),/0.0%/);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([8,1]).includes('flankrun')),true);
 assert.equal(await page.evaluate(()=>calc.drawSnapshot.generator.index),5);
 assert.equal(await page.evaluate(()=>calc.contactContext.campaign_generator.index),5);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'movement fits 1366×768');
 await page.screenshot({path:'test-output/movement-reroute.png'});
 await page.evaluate(()=>{calc.scene.players.push({id:3,team:0,x:7,y:0,class:'M',attributes:[1,1,1,1],name:'Blocker',giftedness:0,energy:100,max_energy:100,class_active:true,abilities:{}});render()});
 await page.waitForFunction(()=>calc.drawResult?.includes('Free kick'));
 assert.doesNotMatch(await page.locator('#calc-draw-result').textContent(),/Contact checks/,'automatic no-roll foul omits empty contact details');
 await page.evaluate(()=>{
  const p=(id,team,x,y,cls,abilities={})=>({id,team,x,y,class:cls,name:'Player '+id,attributes:[1,10,1,1],giftedness:0,energy:100,max_energy:100,class_active:true,abilities});
  calc.scene={players:[p(1,0,11,0,'M',{skill_corner_maple:3}),p(2,1,10,1,'D'),p(3,1,10,2,'D'),p(4,1,11,3,'GK')],actor:1,ball:1,target:[11,3],action:'olympic',rng:'normal',weather:'normal',genius_factor:3};
  calc.selected=1;calc.contactContext.restarts[0].corner=true;calc.contactContext.restarts[0].throw_in=false;
  calc.contactContext.players=Object.fromEntries(calc.scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));render();
 });
 await page.waitForFunction(()=>calc.drawResult?.includes('Goal · Olympic kick'));
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([11,3]).includes('olympic')),true);
 assert.match(await page.locator('#calc-draw-result').textContent(),/6 match draws/);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'Olympic replay fits 1366×768');
 await page.screenshot({path:'test-output/olympic-replay.png'});
 await page.evaluate(()=>{
  const p=(id,team,x,y,cls,abilities={})=>({id,team,x,y,class:cls,name:'Player '+id,attributes:[1,10,1,1],giftedness:0,energy:100,max_energy:100,class_active:true,abilities});
  calc.scene={players:[p(1,0,5,-1,'LM',{skill_throw_in:2}),p(2,0,5,2,'M')],actor:1,ball:1,target:[5,2],action:'throwin',rng:'normal',weather:'normal',genius_factor:3};
  calc.selected=1;calc.contactContext.restarts[0].corner=false;calc.contactContext.restarts[0].throw_in=true;
  calc.contactContext.players=Object.fromEntries(calc.scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));render();
 });
 await page.waitForFunction(()=>calc.drawResult?.includes('Throw received'));
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([5,2]).includes('throwin')),true);
 assert.match(await page.locator('#calc-draw-result').textContent(),/0 match draws/);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'off-pitch thrower fits 1366×768');
 assert.equal(await page.locator('#calculator-svg').getAttribute('viewBox'),'0 -32 744 368');
 await page.screenshot({path:'test-output/throwin-replay.png'});
 await page.evaluate(()=>{
  const p=(id,team,x,cls,abilities={})=>({id,team,x,y:3,class:cls,name:'Player '+id,attributes:[1,10,1,1],giftedness:0,energy:100,max_energy:100,class_active:true,abilities});
  calc.scene={players:[p(1,0,5,'M',{skill_roll_up:1}),p(2,1,6,'D')],actor:1,ball:2,target:[6,3],action:'rollup',rng:'normal',weather:'normal',genius_factor:3};
  calc.selected=1;calc.contactContext.restarts[0].throw_in=false;
  Object.assign(calc.contactContext.game,{force_foul:true,force_injury:true,force_card:2,duration:20});
  calc.contactContext.players=Object.fromEntries(calc.scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));
  calc.drawSnapshot.generator.words=Array(624).fill(4294967295);calc.drawSnapshot.generator.words[0]=0;render();
 });
 await page.waitForFunction(()=>calc.drawResult?.includes('Red card'));
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([6,3]).includes('rollup')),true);
 assert.match(await page.locator('#calc-draw-result').textContent(),/Injury/);
 assert.match(await page.locator('#calc-draw-result').textContent(),/Contact checks/,'actual injury and card draws retain their details');
 assert.match(await page.locator('#calc-draw-result').textContent(),/1 injury-duration draw/);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'skill foul and injury fit 1366×768');
 await page.screenshot({path:'test-output/slide-tackle-injury-replay.png'});
 await page.evaluate(()=>{
  const p=(id,team,x,cls,abilities={})=>({id,team,x,y:3,class:cls,name:'Player '+id,attributes:[10,10,1,10],giftedness:0,energy:100,max_energy:100,class_active:true,abilities});
  calc.scene={players:[p(1,0,5,'M',{skill_avoid_trick:1}),p(2,1,6,'D',{skill_reaction:1})],actor:1,ball:1,target:[6,3],action:'feint',rng:'normal',weather:'normal',genius_factor:3};
  calc.selected=1;Object.assign(calc.contactContext.game,{force_foul:false,force_injury:false,force_card:0});
  calc.contactContext.players=Object.fromEntries(calc.scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));
  calc.drawSnapshot.generator.words=Array(624).fill(0);render();
 });
 await page.waitForFunction(()=>calc.drawResult?.includes('Rainbow Feint failed'));
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([6,3]).includes('feint')),true);
 assert.match(await page.locator('#calc-draw-result').textContent(),/0 match draws/);
 await page.evaluate(()=>{calc.scene.action='nutmeg';calc.scene.target=[7,3];calc.scene.players[0].abilities={skill_kick_forward:1};calc.scene.players[1].abilities={};calc.contactContext.players[1].base_attributes=[20,10,1,10];render();});
 await page.waitForFunction(()=>calc.drawResult?.includes('Nutmeg completed'));
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([7,3]).includes('nutmeg')),true);
 assert.match(await page.locator('#calc-draw-result').textContent(),/50% of base values/);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'Nutmeg replay fits 1366×768');
 await page.screenshot({path:'test-output/nutmeg-replay.png'});
 await page.evaluate(()=>{calc.scene.action='cannon';calc.scene.target=[11,3];calc.scene.players[0].x=8;calc.scene.players[0].abilities={skill_cannon_kick:1};calc.scene.players[1].x=11;calc.scene.players[1].goalkeeper=true;calc.scene.players[1].abilities={skill_strong_gk:1};render();});
 await page.waitForFunction(()=>calc.drawResult?.includes('Goalkeeper deflects Cannon Shot'));
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([11,3]).includes('cannon')),true);
 assert.match(await page.locator('#calc-draw-result').textContent(),/1 match draws/);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'Cannon replay fits 1366×768');
 await page.screenshot({path:'test-output/cannon-replay.png'});
 await page.evaluate(()=>{calc.scene.players.push({id:3,team:1,x:9,y:3,class:'D',name:'Blocker',attributes:[1,1,1,1],giftedness:0,energy:100,max_energy:100,class_active:true,abilities:{}});render();});
 await page.waitForFunction(()=>calc.analysis&&!calc.analysis.legal);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([11,3]).includes('cannon')),false,'blocked Cannon Shot is not offered');
 await page.evaluate(()=>{
  const p=(id,team,x,y,abilities={})=>({id,team,x,y,class:'M',name:'Player '+id,attributes:[1,10,1,1],giftedness:0,energy:100,max_energy:100,class_active:true,abilities});
  calc.scene={players:[p(1,0,2,3,{skill_far_pass:2}),p(2,0,7,3),p(3,1,4,3),p(4,1,6,3),p(5,1,10,5)],actor:1,ball:1,target:[7,3],action:'longpass',rng:'normal',weather:'normal',genius_factor:3};
  calc.selected=1;calc.contactContext.ball_head=false;calc.contactContext.restarts.forEach(r=>{r.corner=false;r.free_kick=false;r.throw_in=false});
  calc.contactContext.players=Object.fromEntries(calc.scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));render();
 });
 await page.waitForFunction(()=>calc.analysis?.legal&&calc.drawResult?.includes('4 match draws'));
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([7,3]).includes('longpass')),true);
 await page.evaluate(()=>{calc.scene.players[0].x=3;calc.scene.players[0].abilities={skill_pass_forward:1};calc.scene.players[1].x=6;calc.scene.players[1].y=2;calc.scene.players=calc.scene.players.filter(p=>p.id!==4);calc.scene.action='layoff';calc.scene.receiver=null;calc.scene.target=[6,3];render();});
 await page.waitForFunction(()=>calc.analysis&&!calc.analysis.legal);
 assert.equal(await page.locator('#calc-receiver').inputValue(),'');
 await page.locator('#calc-receiver').selectOption('2');
 await page.waitForFunction(()=>calc.analysis?.legal&&calc.drawResult?.includes('2 match draws'));
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([6,3]).includes('layoff')),true);
 assert.equal(await page.locator('[aria-label="Layoff receiver movement"]').count(),1);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'Layoff replay fits 1366×768');
 await page.screenshot({path:'test-output/layoff-replay.png'});
 await page.evaluate(()=>{calc.scene.receiver=null;render();});
 await page.locator('[data-calc-player="2"]').click();
 assert.equal(await page.locator('#calc-receiver').inputValue(),'2','click selects explicit Layoff receiver');
 await page.evaluate(()=>{calc.scene.players.push({...structuredClone(calc.scene.players[2]),id:6,name:'Wall two',wall:true});calc.scene.players[2].wall=true;render();});
 assert.equal(await page.locator('.calc-footballer').count(),4,'co-located wall is drawn as one group');
 assert.match(await page.locator('#calculator-svg').textContent(),/W2/);
 await page.evaluate(()=>{
  const p=(id,team,x,y,cls)=>({id,team,x,y,class:cls,name:'Player '+id,attributes:[1,10,1,10],giftedness:0,energy:100,max_energy:100,class_active:true,abilities:{}});
  calc.scene={players:[p(1,0,4,1,'LM'),p(2,1,10,3,'SW')],actor:1,ball:1,target:[8,1],action:'flankrun',rng:'normal',weather:'normal',genius_factor:3};calc.selected=1;
  calc.contactContext.players=Object.fromEntries(calc.scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));
  calc.contactContext.walls=[[],[]];calc.contactContext.wall_members=[[],[]];calc.contactContext.ball_head=false;calc.contactContext.ball_hand=false;
  calc.contactContext.restarts.forEach(r=>{r.corner=false;r.free_kick=false;r.throw_in=false});render();
 });
 await page.waitForFunction(()=>calc.drawResult?.includes('Sweeper shifts toward the ball'));
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'sweeper completion fits 1366×768');
 await page.screenshot({path:'test-output/sweeper-completion-replay.png'});
 await page.evaluate(()=>{
  const p=(id,team,x,y,cls)=>({id,team,x,y,class:cls,name:'Player '+id,attributes:[1,10,1,10],giftedness:0,energy:100,max_energy:100,class_active:true,abilities:{}});
  calc.scene.players.push(p(3,0,2,5,'D'),p(4,1,3,3,'CF'));
  calc.contactContext.players=Object.fromEntries(calc.scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));
  Object.assign(calc.contactContext.game,{duration:20,action_duration:2,ball_team_turn:0});
  calc.contactContext.restarts[0].turns_remaining=1;calc.contactContext.restarts[1].turns_remaining=0;
  calc.contactContext.turn_state={duration_base:0,max_duration:45,duration_extra:0,duration_extra_locked:false,period:1,actions_per_turn:3,ball_age:0,skip:[false,false],extra_points:[0,0],restart_active:false,terminated:false};render();
 });
 await page.waitForFunction(()=>calc.drawResult?.includes('Centre forward advances before the next turn'));
 assert.match(await page.locator('#calc-draw-result').textContent(),/4 match draws/);
 assert.match(await page.locator('#calc-draw-result').textContent(),/other team receives its action points/);
 assert.equal(await page.evaluate(()=>calc.contactContext.restarts[0].turns_remaining),1);
 assert.equal(await page.evaluate(()=>calc.contactContext.game.duration),20);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'full turn boundary fits 1366×768');
 await page.screenshot({path:'test-output/turn-boundary-replay.png'});

 const pressScene={players:[player(1,0,4,0,'LM',[10,20,1,40]),player(101,1,5,1,'M',[10,20,30,40])],actor:1,ball:101,target:[5,1],action:'tackle',rng:'normal',weather:'normal',genius_factor:3};
 pressScene.players[0].energy=55;pressScene.players[1].energy=25;
 for(const p of pressScene.players)p.skill_modifiers={base:11,before_weather:0,after_weather:0,initial_only:0};
 const pressContext=structuredClone(context);pressContext.game.tutorial_foul=-1;
 pressContext.players=Object.fromEntries(pressScene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:p.energy,base_attributes:p.attributes,native_patches:[],attribute_model:{base:p.attributes,class:p.id===1?'lm':'mf',tier:p.id===1?2:1,team:p.team,position:[p.x,p.y],team_turn:p.team===0,has_ball:p.id===101}}]));
 pressContext.restarts[0].turns_remaining=1;
 pressContext.turn_state={duration_base:0,max_duration:45,duration_extra:0,duration_extra_locked:false,period:1,actions_per_turn:3,ball_age:0,skip:[false,false],extra_points:[0,0],restart_active:false,terminated:false};
 const pressSnapshot=structuredClone(snapshot);pressSnapshot.generator.words.fill(0xffffffff);
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.panel='draw';calc.drawCustom=false;render();},{s:pressScene,c:pressContext,r:pressSnapshot});
 await page.waitForFunction(()=>calc.drawResult?.includes('cannot act again this turn'));
 assert.match(await page.locator('#calc-draw-result').textContent(),/Tackle failed/);
 assert.doesNotMatch(await page.locator('#calc-draw-result').textContent(),/Automatic pressing/);
 assert.equal(await page.evaluate(()=>calc.scene.players[0].energy),55,'failed action forecast does not spend live energy');
 assert.deepEqual(await page.evaluate(()=>calc.contactContext.players[101].native_patches),[],'forecast keeps capture immutable');
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'failed action trace fits 1366×768');
 await page.screenshot({path:'test-output/failed-action-availability.png'});

 const angerScene=structuredClone(pressScene),angerContext=structuredClone(pressContext);
 angerScene.players[0].attributes=[13,26,1.3,52];angerScene.players[0].skill_modifiers.after_weather=6;
 const anger=angerContext.players[1];anger.attribute_model.base=[10,20,1,40];anger.base_attributes=[10,20,1,40];
 anger.luck_bonus=1;anger.action_energy=2;
 anger.native_patches=[{id:'luck',action_age:1,attribute_delta:[3,6,.3,12],initial_skill_delta:6,passive_skill_delta:6,luck_delta:1,action_energy_delta:2,modeled:true}];
 angerContext.restarts[0].turns_remaining=2;
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.panel='draw';calc.drawCustom=false;render();},{s:angerScene,c:angerContext,r:pressSnapshot});
 await page.waitForFunction(()=>calc.drawResult?.includes('Motivation effect expires'));
 assert.match(await page.locator('#calc-draw-result').textContent(),/Tackle failed/);
 assert.match(await page.locator('#calc-draw-result').textContent(),/1 action points remain/);
 assert.equal(await page.evaluate(()=>calc.contactContext.players[1].native_patches[0].action_age),1,'forecast cannot consume captured Motivation duration');
 assert.equal(await page.evaluate(()=>calc.contactContext.players[1].action_energy),2,'forecast cannot change captured energy modifiers');
 await page.screenshot({path:'test-output/expiry-layout-before.png'});
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'Motivation expiry fits 1366×768');
 await page.screenshot({path:'test-output/sporting-anger-expiry-replay.png'});
 assert.match(await page.locator('#calc-draw-result').textContent(),/cannot act again this turn/);
 angerContext.players[1].native_patches[0].action_age=2;
 angerContext.restarts[0].turns_remaining=1;
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.panel='draw';render();},{s:angerScene,c:angerContext,r:pressSnapshot});
 await page.waitForFunction(()=>calc.drawResult?.includes('Automatic pressing'));
 assert.match(await page.locator('#calc-draw-result').textContent(),/−15 Accuracy, Passing and Control/);
 assert.doesNotMatch(await page.locator('#calc-draw-result').textContent(),/cannot act again this turn/);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'anger exception and pressing fit 1366×768');
 await page.screenshot({path:'test-output/automatic-pressing-replay.png'});



 const gainScene=structuredClone(pressScene),gainContext=structuredClone(pressContext);
 gainScene.players[0].attributes=[10,20,4,40];
 const gain=gainContext.players[1];gain.attribute_model.base=[10,20,4,40];gain.base_attributes=[10,20,4,40];gain.action_energy=0;
 gain.sporting_anger={progress:80,factor:1,rate:100,duration_bonus:1,energy_loss:2};
 gainContext.restarts[0].turns_remaining=2;
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.panel='draw';render();},{s:gainScene,c:gainContext,r:pressSnapshot});
 await page.waitForFunction(()=>calc.drawResult?.includes('Motivation begins for 7 actions'));
 assert.doesNotMatch(await page.locator('#calc-draw-result').textContent(),/cannot act again this turn/);
 assert.equal(await page.evaluate(()=>calc.contactContext.players[1].sporting_anger.progress),80,'forecast keeps captured anger meter immutable');
 assert.equal(await page.evaluate(()=>calc.scene.players[0].energy),55,'forecast keeps captured energy immutable');
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'anger generation fits 1366×768');
 await page.screenshot({path:'test-output/sporting-anger-generation.png'});

 const breakScene={players:[player(1,0,10,6,'RF',[1,10,1,10]),player(2,1,4,3,'M',[1,1,1,1])],actor:1,ball:1,target:[10,4],action:'breakin',rng:'normal',weather:'normal',genius_factor:3};
 const breakContext=structuredClone(context);
 breakContext.game.duration=42;
 breakContext.players=Object.fromEntries(breakScene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100,native_patches:[]} ]));
 breakContext.restarts[0].turns_remaining=1;
 breakContext.turn_state=structuredClone(pressContext.turn_state);
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.panel='draw';calc.selected=1;render();},{s:breakScene,c:breakContext,r:pressSnapshot});
 await page.waitForFunction(()=>calc.drawResult?.includes('Inside break-in uses no action point or match time'));
 assert.match(await page.locator('#calc-draw-result').textContent(),/1 action points remain/);
 assert.equal(await page.evaluate(()=>calc.contactContext.game.duration),42,'free break-in keeps captured clock immutable');
 assert.equal(await page.evaluate(()=>calc.contactContext.restarts[0].turns_remaining),1,'free break-in keeps captured points immutable');
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'free break-in trace fits 1366×768');
 await page.screenshot({path:'test-output/inside-breakin-free-action.png'});

 // Goal completion uses captured kickoff/formation metadata without modifying the input.
 const resetScene={players:[
  {id:1,team:0,x:0,y:3,class:'GK',name:'Keeper A',attributes:[10,20,30,40],giftedness:0,energy:100},
  {id:2,team:0,x:8,y:3,class:'M',name:'Scorer',attributes:[10,20,30,40],giftedness:0,energy:100,abilities:{skill_cannon_kick:1}},
  {id:101,team:1,x:11,y:3,class:'GK',name:'Keeper B',attributes:[10,20,30,40],giftedness:0,energy:100},
  {id:102,team:1,x:9,y:5,class:'F',name:'Kickoff player',attributes:[10,20,30,40],giftedness:0,energy:100}
 ],actor:2,ball:2,target:[11,3],action:'cannon',rng:'normal',weather:'normal',genius_factor:3};
 const resetContext=structuredClone(context);
 resetContext.players=Object.fromEntries(resetScene.players.map((p,i)=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100,
  action_energy:0,start_position:[[0,3],[4,3],[11,3],[7,5]][i],native_patches:[],skill_baseline:{before_weather:0,potential_bonus:0},
  attribute_model:{base:p.attributes,class:p.class==='GK'?'gk':p.class==='M'?'mf':'fw',tier:p.class==='GK'?2:1,goalkeeper:p.class==='GK',team:p.team,position:[p.x,p.y],team_turn:p.team===0,has_ball:p.id===2}}]));
 resetContext.restarts=[0,1].map(t=>({throw_in:false,corner:false,free_kick:false,turns_remaining:t===0?2:0,ball_slot:t===0?1:-1,setup:{kickoff_slot:1,initial_team:0}}));
 resetContext.turn_state={duration_base:0,max_duration:45,duration_extra:0,duration_extra_locked:false,period:1,actions_per_turn:3,ball_age:8,skip:[false,false],extra_points:[0,0],restart_active:false,terminated:false};
 const resetRng=structuredClone(snapshot);resetRng.balanced=false;resetRng.generator.words.fill(0);resetRng.generator.cursor=0;
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.selected=2;calc.panel='draw';render();},{s:resetScene,c:resetContext,r:resetRng});
 await page.waitForFunction(()=>calc.drawResult?.includes('Kickoff formation restored'));
 assert.match(await page.locator('#calc-draw-result').textContent(),/Goal.*Cannon Shot/);
 assert.equal(await page.evaluate(()=>calc.contactContext.game.duration),20);
 assert.equal(await page.evaluate(()=>calc.scene.players.find(p=>p.id===2).x),8);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'kickoff replay fits 1366x768');
 await page.screenshot({path:'test-output/native-kickoff-reset.png'});

 // A scored shot ending the period does not run another kickoff reset.
 const endGoalContext=structuredClone(resetContext);
 endGoalContext.game.duration=43;endGoalContext.ball_position=[8,3];
 endGoalContext.restarts[0].support={help:{source:2,target:1,p0:[0,3],p1:[1,2]},block_view:[{source:2,target:101,p0:[8,3],p1:[11,3],ball:[8,3]}]};
 endGoalContext.players[2].native_patches=[{id:'control',attribute_delta:[0,0,0,10],modeled:true}];
 endGoalContext.players[101].native_patches=[{id:'block_view',source:2,boost_param:-0.5,modeled:true}];
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.selected=2;calc.panel='draw';render();},{s:resetScene,c:endGoalContext,r:resetRng});
 await page.waitForFunction(()=>calc.drawResult?.includes('Goal recorded; period ends before another kickoff'));
 assert.equal(latestReplay.ball_owner,2);
 assert.deepEqual(latestReplay.ball_position,[8,3]);
 assert.equal(latestReplay.contact_context.turn_state.terminated,true);
 assert.equal(latestReplay.contact_context.restarts[0].ball_slot,1);
 assert.ok(latestReplay.contact_context.restarts[0].support.help);
 assert.equal(latestReplay.contact_context.restarts[0].support.block_view.length,1);
 assert.ok(latestReplay.contact_context.players[2].native_patches.some(p=>p.id==='control'));
 assert.equal(await page.evaluate(()=>calc.contactContext.game.duration),43);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'period-ending goal replay fits 1366x768');
 await page.screenshot({path:'test-output/native-period-goal.png'});

 // Full native metadata enables automatic free-kick setup after a foul.
 for(const near of [false,true,'penalty']){
  const penalty=near==='penalty';
  const foulScene=structuredClone(resetScene);foulScene.action='tackle';foulScene.ball=102;
  const actor=foulScene.players.find(p=>p.id===2),victim=foulScene.players.find(p=>p.id===102);
  actor.x=penalty?2:6;actor.y=3;victim.x=penalty?1:near?5:7;victim.y=3;foulScene.target=[victim.x,victim.y];
  const foulContext=structuredClone(resetContext);foulContext.game.force_foul=true;foulContext.game.injuries_enabled=false;
  foulContext.ball_position=[victim.x,victim.y];foulContext.restarts[0].ball_slot=-1;foulContext.restarts[1].ball_slot=1;
  for(const p of foulScene.players){const n=foulContext.players[p.id];n.position=[p.x,p.y];n.role=p.class==='GK'?'gk':'mf';n.attribute_model.position=[p.x,p.y];n.attribute_model.has_ball=p.id===102;}
  const foulRng=structuredClone(resetRng);foulRng.generator.words.fill(0xffffffff);foulRng.generator.words[0]=0;foulRng.generator.words[2]=0;
  await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.selected=2;calc.panel='draw';render();},{s:foulScene,c:foulContext,r:foulRng});
  await page.waitForFunction(mode=>calc.drawResult?.includes(mode==='penalty'?'Penalty setup':mode?'defending side chooses its wall':'Free-kick taker selected'),near);
  assert.equal(await page.evaluate(()=>calc.contactContext.game.duration),20);
  assert.equal(latestReplay.contact_context.turn_state.ball_age,9);
  if(penalty){
   assert.equal(latestReplay.ball_owner,102);
   const phase=latestReplay.contact_context.restarts[1].phase;
   assert.equal(phase.kind,'penalty');assert.equal(phase.active_team,1);
   assert.deepEqual(phase.penalty,{taker:102,keeper:1,kick_position:[1,3],keeper_position:[0,3],continue_mode:false,fw_select:null,gk_select:null});
   assert.equal(latestReplay.contact_context.restarts[1].turns_remaining,1);
   assert.equal(latestReplay.contact_context.restarts[0].turns_remaining,0);
   assert.deepEqual(latestReplay.contact_context.players['2'].position,[2,3]);
   assert.deepEqual(latestReplay.contact_context.players['102'].position,[1,3]);
  }else{
   assert.equal(latestReplay.ball_owner,near?null:102);
   assert.equal(latestReplay.contact_context.restarts[near?0:1].turns_remaining,near?4:3);
   assert.deepEqual(latestReplay.contact_context.players['2'].position,near?[3,3]:[4,3]);
   assert.deepEqual(latestReplay.contact_context.players['102'].position,near?[7,5]:[7,3]);
   if(near)assert.deepEqual(latestReplay.contact_context.restarts[1].phase.wall_position,[4,3]);
   else assert.equal(latestReplay.contact_context.restarts[1].free_kick,true);
  }
  await page.screenshot({path:`test-output/native-${penalty?'penalty-setup':near?'free-kick-near':'free-kick-far'}.png`});
  assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'restart setup fits 1366x768');
 }

 const catchThrowScene={players:[
  player(1,0,1,0,'LM',[1,10,1,1]),player(2,0,1,4,'M',[1,10,1,1]),
  player(3,1,1,3,'D',[1,10,1,1]),player(4,0,1,2,'GK',[1,10,1,1])
 ],actor:1,ball:1,target:[1,4],action:'throwin',rng:'normal',weather:'normal',genius_factor:3};
 catchThrowScene.players[0].abilities={skill_throw_in:3};catchThrowScene.players[2].abilities={skill_head_play:3};
 const catchThrowContext=structuredClone(context);catchThrowContext.ball_position=[1,0];
 catchThrowContext.players=Object.fromEntries(catchThrowScene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));
 catchThrowContext.restarts[0].throw_in=true;catchThrowContext.restarts[0].turns_remaining=1;catchThrowContext.restarts[1].turns_remaining=0;
 catchThrowContext.turn_state=structuredClone(resetContext.turn_state);
 const catchThrowRng=structuredClone(snapshot);catchThrowRng.balanced=false;catchThrowRng.generator.words.fill(0);catchThrowRng.generator.words[1]=4294967295;catchThrowRng.generator.cursor=0;
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.selected=1;calc.panel='draw';render();},{s:catchThrowScene,c:catchThrowContext,r:catchThrowRng});
 await page.waitForFunction(()=>calc.drawResult?.includes('Throw intercepted'));
 assert.equal(latestReplay.ball_owner,4);
 assert.deepEqual(latestReplay.ball_position,[1,2]);
 assert.equal(latestReplay.contact_context.ball_hand,true);
 assert.match(await page.locator('#calc-draw-result').textContent(),/goalkeeper catches the rebound/);
 assert.equal(latestReplay.contact_context.restarts[0].turns_remaining,1);
 assert.equal(latestReplay.raw.length,4);
 assert.equal(latestReplay.stages.some(s=>s.kind==='acquisition'),false,'keeper catches the rebound before regular team update');
 assert.equal(await page.evaluate(()=>calc.contactContext.restarts[0].turns_remaining),1);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'throw rebound fits 1366x768');
 await page.screenshot({path:'test-output/native-throw-keeper-catch.png'});

 const goalSlideScene={players:[
  player(1,0,9,3,'M',[1,10,1,1]),player(101,1,10,3,'D',[1,10,1,1]),player(102,1,10,2,'CD',[1,10,100,1])
 ],actor:1,ball:101,target:[11,3],action:'rollup',rng:'normal',weather:'normal',genius_factor:3};
 goalSlideScene.players[0].abilities={skill_roll_up:1};
 const goalSlideContext=structuredClone(context);
 goalSlideContext.ball_position=[10,3];
 goalSlideContext.players=Object.fromEntries(goalSlideScene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));
 const goalSlideRng=structuredClone(snapshot);goalSlideRng.balanced=false;goalSlideRng.generator.words.fill(0);goalSlideRng.generator.cursor=0;
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.selected=1;calc.panel='draw';render();},{s:goalSlideScene,c:goalSlideContext,r:goalSlideRng});
 await page.waitForFunction(()=>calc.drawResult?.includes('Goal · Slide Tackle'));
 assert.equal(latestReplay.raw.length,2,'goal tile excludes the adjacent centre-back reaction');
 assert.equal(latestReplay.ball_owner,1);
 assert.deepEqual(latestReplay.ball_position,[11,3]);
 assert.equal(latestReplay.players.find(p=>p.id===102).energy,100);
 assert.equal(latestReplay.stages.some(s=>s.kind==='duel'&&s.actor===102),false);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'carried goal fits 1366x768');
 await page.screenshot({path:'test-output/native-slide-goal.png'});

 const dribbleScene={players:[player(1,0,5,3,'M',[1,10,10,10]),player(101,1,6,3,'D',[1,10,10,10])],actor:1,ball:1,target:[6,3],action:'dribble',rng:'normal',weather:'normal',genius_factor:3};
 const dribbleContext=structuredClone(context);dribbleContext.ball_position=[5,3];dribbleContext.players=Object.fromEntries(dribbleScene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.selected=1;calc.panel='draw';render();},{s:dribbleScene,c:dribbleContext,r:goalSlideRng});
 await page.waitForFunction(()=>calc.drawResult?.includes('Dribble completed'));
 assert.match(await page.locator('#calc-summary').textContent(),/seeded play/);assert.doesNotMatch(await page.locator('#calc-summary').textContent(),/0.0%/);
 assert.equal(latestReplay.ball_owner,1);assert.deepEqual(latestReplay.ball_position,[6,3]);assert.equal(latestReplay.players[0].energy,93);assert.equal(latestReplay.players[1].energy,98);
 assert.deepEqual(latestReplay.players.map(p=>[p.x,p.y]),[[6,3],[5,3]]);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([6,3]).includes('dribble')),true);
 assert.equal(await page.evaluate(()=>{calc.scene.players[1].x=4;return calculatorAvailablePlays([4,3]).includes('dribble')}),false,'no backward dribble into opponent');
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'dribble replay fits 1366x768');
 await page.screenshot({path:'test-output/ordinary-dribble-replay.png'});

 const runScene={players:[player(1,0,5,3,'MF',[1,10,10,10]),player(101,1,8,0,'D',[1,10,10,10])],actor:1,ball:1,target:[7,3],action:'dribble',rng:'normal',weather:'normal',genius_factor:3};
 const runContext=structuredClone(context);runContext.ball_position=[5,3];runContext.restarts[0].ball_slot=0;runContext.restarts[1].ball_slot=-1;runContext.players=Object.fromEntries(runScene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.selected=1;calc.panel='draw';render();},{s:runScene,c:runContext,r:goalSlideRng});
 await page.waitForFunction(()=>calc.drawResult?.includes('Moves with the ball to an empty square'));
 assert.equal(latestReplay.ball_owner,1);assert.deepEqual(latestReplay.ball_position,[7,3]);assert.equal(latestReplay.players[0].energy,96);assert.equal(latestReplay.raw.length,0);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([7,3]).includes('dribble')),true);
 assert.equal(await page.evaluate(()=>{calc.scene.players[0].class='M';const allowed=calculatorAvailablePlays([7,3]).includes('dribble');calc.scene.players[0].class='MF';return allowed}),false);
 const offballScene={players:[player(1,0,4,3,'D',[1,10,10,10]),player(2,0,5,3,'M',[1,10,10,10]),player(101,1,6,3,'D',[1,10,10,10])],actor:1,ball:1,target:[5,2],action:'dribble',rng:'normal',weather:'normal',genius_factor:3};
 const offballContext=structuredClone(runContext);offballContext.ball_position=[4,3];offballContext.players=Object.fromEntries(offballScene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.selected=1;calc.panel='draw';render();},{s:offballScene,c:offballContext,r:goalSlideRng});
 await page.locator('#calc-acting').selectOption('2');
 assert.equal(await page.locator('#calc-action').inputValue(),'move');
 await page.locator('[data-calc-tile="7,3"]').click();
 await page.waitForFunction(()=>calc.drawResult?.includes('Player repositions without the ball'));
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([7,3]).includes('move')),true);
 assert.equal(latestReplay.ball_owner,1);assert.deepEqual(latestReplay.ball_position,[4,3]);assert.deepEqual(latestReplay.players.find(p=>p.id===2).x,7);
 assert.equal(latestReplay.players.find(p=>p.id===2).energy,96);
 await page.screenshot({path:'test-output/offball-move-replay.png'});
 await page.evaluate(()=>{calc.menu=false;calc.scene.ball=2;calc.scene.target=[7,3];calc.scene.players.find(p=>p.id===101).x=8;calc.scene.players.find(p=>p.id===101).class='CD';calc.contactContext.ball_position=[7,3];calc.contactContext.restarts.forEach(r=>r.ball_slot=-1);render();});
 await page.waitForFunction(()=>calc.drawResult?.includes('Loose ball collected'));
 assert.equal(latestReplay.ball_owner,2);assert.deepEqual(latestReplay.ball_position,[7,3]);assert.equal(latestReplay.raw.length,0);
 assert.equal(await page.locator('.calc-loose-ball').count(),1);assert.equal(await page.locator('.ball-owner').count(),0);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([7,3]).includes('move')),true);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'offball acquisition fits 1366x768');
 await page.screenshot({path:'test-output/loose-ball-move-replay.png'});

 await page.evaluate(()=>{calc.selected=2;render();});await page.locator('[data-calc-panel=player]').click();assert.equal(await page.locator('#calc-ball').textContent(),'Give ball');await page.locator('#calc-ball').click();
 assert.equal(await page.evaluate(()=>calc.contactContext.restarts[0].ball_slot),1,'manual ownership retains native slot rather than always slot zero');
 assert.deepEqual(await page.evaluate(()=>calc.contactContext.ball_position),[5,3]);
 await page.evaluate(()=>moveCalculatorPlayer(5,2));assert.deepEqual(await page.evaluate(()=>calc.contactContext.ball_position),[5,2],'dragged owner updates ball position for adjacent off-ball previews');

 const passScene={players:[player(1,0,5,3,'M',[1,100,1,1]),player(2,0,7,3,'F',[1,10,1,1]),player(101,1,6,2,'DF',[1,1,40,1]),player(102,1,10,0,'D',[1,1,1,1])],actor:1,ball:1,target:[7,3],action:'pass',rng:'normal',weather:'normal',genius_factor:3};
 const passContext=structuredClone(context);passContext.ball_position=[5,3];passContext.restarts[0].ball_slot=0;passContext.restarts[1].ball_slot=-1;passContext.players=Object.fromEntries(passScene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}]));
 await page.evaluate(({s,c,r})=>{calc.scene=s;calc.contactContext=c;calc.drawSnapshot=r;calc.selected=1;calc.panel='draw';render();},{s:passScene,c:passContext,r:goalSlideRng});
 await page.waitForFunction(()=>calc.drawResult?.includes('Ground pass completed'));
 assert.equal(latestReplay.ball_owner,2);assert.deepEqual(latestReplay.ball_position,[7,3]);assert.equal(latestReplay.raw.length,2);
 assert.equal(latestReplay.players[0].energy,94);assert.equal(latestReplay.players.find(p=>p.id===101).energy,98);assert.deepEqual(latestReplay.players.find(p=>p.id===101).x,6);assert.deepEqual(latestReplay.players.find(p=>p.id===101).y,3);
 assert.match(await page.locator('#calc-summary').textContent(),/seeded play/);assert.doesNotMatch(await page.locator('#calc-summary').textContent(),/0.0%/);
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'full ground pass fits 1366x768');
 await page.screenshot({path:'test-output/ground-pass-replay.png'});
 await page.evaluate(()=>{calc.drawSnapshot.generator.words[1]=4294967295;render();});
 await page.waitForFunction(()=>calc.drawResult?.includes('Ground pass intercepted'));
 assert.equal(latestReplay.ball_owner,101);assert.deepEqual(latestReplay.ball_position,[6,3]);assert.equal(latestReplay.raw.length,2);
 assert.equal(await page.evaluate(()=>calc.drawSnapshot.generator.index),5);
 await page.evaluate(()=>{calc.drawSnapshot.generator.words[1]=0;calc.contactContext.ball_head=true;render();});
 await page.waitForFunction(()=>calc.drawResult?.includes('Header pass completed'));
 assert.equal(latestReplay.raw.length,1);assert.equal(await page.evaluate(()=>calculatorAvailablePlays([7,3]).includes('pass')),true);
 await page.evaluate(()=>{calc.scene.players.find(p=>p.id===2).x=8;calc.scene.target=[8,3];render();});
 await page.waitForFunction(()=>calc.analysis?.legal===false);assert.match(await page.locator('#calc-summary').textContent(),/Header passes/);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([8,3]).includes('pass')),false);
 await page.evaluate(()=>{calc.scene.players.find(p=>p.id===2).x=7;calc.scene.target=[7,3];calc.contactContext.ball_head=false;calc.contactContext.ball_reflect=[4,3];render();});
 await page.waitForFunction(()=>calc.analysis?.legal===false);assert.match(await page.locator('#calc-summary').textContent(),/reflected ball/);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([7,3]).includes('pass')),false);
 await page.evaluate(()=>{calc.contactContext.ball_reflect=[6,3];render();});
 await page.waitForFunction(()=>calc.analysis?.legal&&calc.drawResult?.includes('Ground pass completed'));

 await page.evaluate(()=>{
  calc.contactContext.ball_reflect=null;calc.contactContext.game.teams[1].profile=true;
  calc.contactContext.walls=[[],[[6,3],[6,3]]];calc.contactContext.wall_members=[[],[{player:101,position:[6,3]},{player:102,position:[6,3]}]];
  calc.scene.players.filter(p=>p.team===1).forEach(p=>p.wall=true);
  calc.drawSnapshot.low_random=2;calc.drawSnapshot.human=[false,true];calc.drawSnapshot.generator.words[2]=4294967295;render();
 });
 await page.waitForFunction(()=>calc.drawResult?.includes('Pass blocked by the wall'));
 assert.deepEqual(latestReplay.stages.find(t=>t.kind==='wall').rolls,[1,18],'ordinary wall uses the defending human team favourable roll');
 assert.deepEqual(latestReplay.raw.slice(0,3),[0,0,1876958200]);assert.equal(await page.evaluate(()=>calc.drawSnapshot.generator.index),5);

 assert.deepEqual(errors,[]);
 console.log('Native action UI passed with actual Rust replay: full ground/header pass replay and contextual restrictions, class-dependent runs, off-ball selection, loose-ball collection, reroute, foul, linked Olympic kick, off-pitch throw-in, Slide Tackle injury/red card, Rainbow Feint, Nutmeg, Cannon Shot legality, Long Pass linked interceptions, explicit Layoff receiver, wall groups, compact layouts, immutable captured state.');
}finally{await browser.close()}})().catch(e=>{console.error(e);process.exit(1)});
