const path=require('node:path'),{pathToFileURL}=require('node:url'),{execFileSync}=require('node:child_process'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const cli=path.resolve('src-tauri/target/release/examples/calculate_play.exe'),crossCli=path.resolve('src-tauri/target/release/examples/forecast_cross.exe'),snapshot=JSON.parse(require('fs').readFileSync('tests/fixtures/draw-snapshot.json','utf8'));
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1440,height:900}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',async(name,args)=>{if(name==='app_version')return '0.14.0';if(name==='discover_saves')return [];if(name==='forecast_cross')return JSON.parse(execFileSync(crossCli,[],{input:JSON.stringify(args),encoding:'utf8'}));if(name==='calculate_play')return JSON.parse(execFileSync(cli,[],{input:JSON.stringify(args.scene),encoding:'utf8'}));throw Error(name);});
 await page.addInitScript(()=>{window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}};});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(()=>{state.page='calculator';calculatorPreset('cross');render()});await page.waitForFunction(()=>calc.analysis?.legal);
 assert.deepEqual(await page.evaluate(()=>{
  const weather=calc.scene.weather,p={giftedness:2,energy:64,max_energy:100,skill_modifiers:{base:11,before_weather:3,after_weather:-2.51}};
  try{calc.scene.weather='normal';const normal=calculatorSkillPotential(p);calc.scene.weather='snow';const snow=calculatorSkillPotential(p);p.energy=10;const low=calculatorSkillPotential(p);calc.scene.weather='normal';p.energy=100;p.skill_modifiers={base:11,before_weather:0,after_weather:-3,initial_only:3};return [normal,snow,low,calculatorSkillPotential(p)];}finally{calc.scene.weather=weather;}
 }),[8,2,1,11],'UI uses native single rounding, pressing additions and pre-patch snow reference');
 assert.equal(await page.locator('.calc-cross-marker').count(),1);assert.equal(await page.locator('.calc-cross-flight').count(),1);
 assert.ok(await page.evaluate(()=>Math.abs(calc.analysis.outcomes.reduce((v,o)=>v+o.probability,0)-1)<1e-10));
 await page.locator('[data-calc-tile="10,5"]').click();assert.equal(await page.locator('[data-calc-play="cross"]').count(),1);assert.equal(await page.locator('[data-calc-play="lofted"]').count(),0);await page.locator('[data-calc-play="cross"]').click();await page.waitForFunction(()=>calc.analysis?.legal);
 await page.locator('[data-calc-panel="results"]').click();await page.waitForFunction(()=>calc.analysis?.legal);
 for(const [width,height]of [[1440,900],[1366,768],[1050,720]]){await page.setViewportSize({width,height});await page.screenshot({path:`test-output/crossing-${width}.png`});assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'cross results fit '+width);assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),'no horizontal overflow '+width);}
 await page.setViewportSize({width:1440,height:900});const base=await page.evaluate(()=>calc.analysis.success);
 await page.locator('[data-calc-player="2"]').click({button:'right'});await page.locator('[data-calc-panel="abilities"]').click();await page.locator('[data-calc-ability="skill_head_play"]').fill('3');await page.locator('[data-calc-ability="skill_head_play"]').press('Tab');await page.waitForFunction(b=>calc.analysis?.success>b,base);
 await page.locator('[data-calc-panel="player"]').click();await page.locator('[name="energy"]').fill('25');await page.waitForFunction(()=>calc.analysis?.legal);await page.locator('[data-calc-panel="abilities"]').click();assert.match(await page.locator('.calc-skill-modifiers summary').textContent(),/Skill potential 3/);
 await page.evaluate(s=>{calc.drawSnapshot=s;calc.drawCustom=false;calc.panel='draw';render();},snapshot);await page.waitForFunction(()=>!!document.querySelector('.calc-cross-replay'));assert.match(await page.locator('.calc-cross-replay').textContent(),/SEEDED CROSS REPLAY/);await page.setViewportSize({width:1050,height:720});assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'cross replay fits smallest window');await page.screenshot({path:'test-output/crossing-seeded-replay.png'});await page.setViewportSize({width:1440,height:900});
 await page.evaluate(s=>{
  const p=(id,team,x,y,wall=false,rank=0)=>({id,team,x,y,wall,class:'M',name:'Player '+id,attributes:[1,90,1,1],giftedness:0,energy:100,max_energy:100,class_active:true,abilities:rank?{skill_head_play:rank}:{}});
  calc.scene={players:[p(1,0,10,1),p(2,0,10,4),p(3,1,10,3,true),p(4,1,10,3,true,2)],actor:1,ball:1,target:[10,5],action:'cross',rng:'normal',weather:'normal'};
  calc.selected=1;calc.drawSnapshot=structuredClone(s);calc.drawSnapshot.balanced=false;calc.drawSnapshot.generator.words.fill(0);render();
 },snapshot);
 await page.waitForFunction(()=>calc.drawResult?.includes('Cleared by wall'));
 assert.match(await page.locator('.calc-cross-replay').textContent(),/Player 4.*wall header/);
 assert.match(await page.locator('.calc-cross-replay').textContent(),/4 generator values/);
 assert.match(await page.locator('.calc-cross-replay').textContent(),/wall dispersal/);
 assert.equal(await page.locator('.calc-footballer').count(),3);
 assert.ok(await page.evaluate(()=>calc.analysis.contests.some(c=>c.kind==='cross_wall')));
 await page.setViewportSize({width:1366,height:768});
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'wall crossing fits 1366');
 await page.screenshot({path:'test-output/crossing-wall-replay.png'});
 await page.evaluate(()=>{
  const s=calc.scene,r={throw_in:false,corner:false,free_kick:false,turns_remaining:0,ball_slot:0};
  calc.contactContext={campaign_generator:structuredClone(calc.drawSnapshot.generator),game:{teams:[{},{}],duration:20,action_duration:2,ball_team_turn:0,injuries_enabled:true,injury_limit:null,easy_start:false,difficult_start:false,objective:null,force_foul:false,force_injury:false,force_card:0,tutorial_foul:0,tutorial_injury:0},players:Object.fromEntries(s.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100,wall:!!p.wall}])),restarts:[structuredClone(r),structuredClone(r)],ball_hand:false,ball_head:false,ball_position:[10,1],walls:[[],[[10,3],[10,3]]],wall_members:[[],[{player:4,position:[10,3]},{player:3,position:[10,3]}]]};render();
 });
 await page.waitForFunction(()=>calc.drawResult?.includes('wall dispersal to'));
 assert.match(await page.locator('.calc-cross-replay').textContent(),/30 generator values/);
 assert.equal(await page.locator('.calc-cross-trace').getByText(/wall dispersal to/).count(),2);
 assert.equal(await page.evaluate(()=>calc.drawSnapshot.generator.index),5,'captured RNG stays unchanged');
 assert.equal(await page.evaluate(()=>calc.contactContext.wall_members[1].length),2,'captured wall stays unchanged');
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'wall dispersal replay fits 1366');
 await page.screenshot({path:'test-output/crossing-wall-dispersal.png'});
 await page.evaluate(()=>{calc.contactContext.turn_state={duration_base:0,max_duration:45,duration_extra:0,duration_extra_locked:false,period:1,actions_per_turn:3,ball_age:0,skip:[false,false],extra_points:[0,0],restart_active:false,terminated:false};calc.contactContext.restarts[0].turns_remaining=3;render();});
 await page.waitForFunction(()=>calc.drawResult?.includes('Action point spent'));
 assert.match(await page.locator('.calc-cross-replay').textContent(),/30 generator values/);
 assert.equal(await page.evaluate(()=>calc.contactContext.restarts[0].turns_remaining),3);
 await page.screenshot({path:'test-output/cross-layout-before.png'});
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'cross action-point summary fits 1366');

 await page.evaluate(()=>{calc.contactContext=null;calc.scene.players=calc.scene.players.filter(p=>p.id<=2);calc.scene.players[0].x=11;calc.scene.players[0].y=0;calc.scene.players[0].abilities={skill_corner_maple:1};calc.scene.players[1].y=3;calc.scene.target=[10,5];render();});
 await page.waitForFunction(()=>calc.analysis?.legal&&calc.analysis.contests[0].defence_potential===25);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([10,5]).includes('cross')),true,'normal corner cross offered');
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([11,3]).includes('olympic')),true,'Olympic kick remains available separately');
 await page.waitForFunction(()=>calc.drawResult?.includes('Goal · header'));
 assert.ok(await page.locator('main').evaluate(e=>e.scrollHeight<=e.clientHeight+2),'corner cross replay fits 1366');
 await page.screenshot({path:'test-output/corner-cross-replay.png'});


 // Keep browser skill labels identical to Rust at native float boundaries.
 const nativePotentials=await page.evaluate(()=>{
  const p=calc.scene.players[1],out=[];calc.scene.weather='normal';p.energy=58.33333206176758;
  p.skill_modifiers={base:6,before_weather:0,after_weather:0,initial_only:0,snow_penalty:null};out.push(calculatorSkillPotential(p));
  calc.scene.weather='snow';p.energy=59.09090805053711;p.skill_modifiers.base=11;p.skill_modifiers.after_weather=.25;out.push(calculatorSkillPotential(p));
  p.energy=48;p.skill_modifiers.base=9;p.skill_modifiers.after_weather=0;p.skill_modifiers.snow_penalty=2;out.push(calculatorSkillPotential(p));
  p.skill_modifiers.snow_penalty=null;out.push(calculatorSkillPotential(p));return out;
 });
 assert.deepEqual(nativePotentials,[4,3,2,3]);

 await page.locator('[data-calc-preset="pass"]').click();await page.locator('[data-calc-panel="player"]').click();await page.locator('#calc-action').selectOption('lofted');await page.waitForFunction(()=>calc.analysis?.legal);
 await page.locator('[data-calc-tile="9,1"]').click();await page.waitForFunction(()=>calc.analysis?.legal===false);assert.equal(await page.locator('[data-calc-play="lofted"]').count(),0);assert.match(await page.locator('#calc-summary').textContent(),/require a teammate/);
 await page.locator('#calc-close-target').click();await page.locator('[data-calc-player="5"]').click();assert.equal(await page.locator('[data-calc-play="lofted"]').count(),0);
 await page.locator('#calc-close-target').click();await page.locator('[data-calc-player="2"]').click();await page.waitForFunction(()=>calc.analysis?.legal);assert.equal(await page.locator('[data-calc-play="lofted"]').count(),1);
 assert.deepEqual(errors,[]);console.log('Crossing UI passed: opposite-flank marker, legal contextual crossing, calculated headers, probability mass, talent/energy effects, compact layouts and teammate-only lofted passes.');
}finally{await browser.close()}})().catch(e=>{console.error(e);process.exit(1)});
