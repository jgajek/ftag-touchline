const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const snapshot=JSON.parse(fs.readFileSync('tests/fixtures/draw-snapshot.json','utf8'));snapshot.balanced=false;snapshot.low_random=0;snapshot.generator.words.fill(0);snapshot.generator.cursor=0;snapshot.human=[true,false];
const p=(id,team,x,y)=>({id,team,x,y,class:'M',name:'Player '+id,attributes:[1,10,1,10],giftedness:0,energy:100,max_energy:100,class_active:true,abilities:{}});
const scene={players:[p(1,0,9,2),p(2,1,10,2)],actor:1,ball:2,target:[11,2],action:'rollup',rng:'normal',weather:'normal',genius_factor:3};scene.players[0].abilities.skill_roll_up=1;
const context={campaign_generator:structuredClone(snapshot.generator),game:{teams:[{},{}],duration:20,action_duration:2,ball_team_turn:1,injuries_enabled:true,injury_limit:null,easy_start:false,difficult_start:false,objective:null,force_foul:false,force_injury:false,force_card:0,tutorial_foul:0,tutorial_injury:0},players:Object.fromEntries(scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100}])),restarts:[{throw_in:false,corner:false,free_kick:false,turns_remaining:0,ball_slot:-1},{throw_in:false,corner:false,free_kick:false,turns_remaining:0,ball_slot:0}],ball_hand:false,ball_head:false,ball_position:[10,2]};
function backend(n,a){return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+n+'.exe'),[],{input:JSON.stringify(n==='calculate_play'?a.scene:a),encoding:'utf8',maxBuffer:8*1024*1024,stdio:['pipe','pipe','pipe']}));}
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(n,a)=>{if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='calculate_play')return backend(n,a);throw Error(n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(({scene,context,snapshot})=>{state.page='calculator';calc.scene=scene;calc.contactContext=context;calc.drawSnapshot=snapshot;calc.selected=1;render();},{scene,context,snapshot});
 await page.waitForFunction(()=>calc.analysis?.legal===false);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([11,2]).includes('rollup')),false);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([10,2]).includes('rollup')),true);
 assert.throws(()=>backend('forecast_play',{scene,snapshot,context}),/playable field square/);
 await page.screenshot({path:'test-output/slide-target-ui.png'});
 await page.evaluate(()=>{for(const p of calc.scene.players){p.y=3;calc.contactContext.players[p.id].position=[p.x,p.y];}calc.contactContext.ball_position=[10,3];calc.scene.target=[11,3];render();});
 await page.waitForFunction(()=>calc.analysis?.legal===true);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([11,3]).includes('rollup')),true);
 const args=await page.evaluate(()=>({scene:calc.scene,snapshot:calc.drawSnapshot,context:calc.contactContext}));
 const goal=backend('forecast_play',args);assert.equal(goal.outcome,'Goal · Slide Tackle');assert.equal(goal.ball_owner,1);
 for(const flag of ['ball_hand','corner','free_kick']){
  await page.evaluate(flag=>{calc.contactContext.ball_hand=flag==='ball_hand';calc.contactContext.restarts[0].corner=flag==='corner';calc.contactContext.restarts[0].free_kick=flag==='free_kick';calc.scene.target=[10,3];render();},flag);
  await page.waitForFunction(()=>calc.analysis?.legal===false);assert.equal(await page.evaluate(()=>calculatorAvailablePlays([10,3]).includes('rollup')),false);
 }
 await page.evaluate(()=>{calc.contactContext.restarts[0].free_kick=false;calc.scene.players[0].class='GK';calc.scene.players[0].x=1;calc.scene.players[1].x=2;calc.scene.target=[2,3];render();});
 await page.waitForFunction(()=>calc.analysis?.legal===false);assert.equal(await page.evaluate(()=>calculatorAvailablePlays([2,3]).includes('rollup')),false);
 assert.deepEqual(errors,[]);console.log('PASS: illegal extended landing hidden/rejected, direct target retained, legal goal replay, held-ball/restart gates and protected-keeper menu restriction');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
