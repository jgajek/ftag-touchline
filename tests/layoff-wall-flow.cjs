const fs=require('fs'),path=require('path'),assert=require('assert/strict'),{execFileSync}=require('child_process'),{pathToFileURL}=require('url'),{chromium}=require('playwright');
const snapshot=JSON.parse(fs.readFileSync('tests/fixtures/draw-snapshot.json','utf8'));snapshot.balanced=false;snapshot.low_random=0;snapshot.generator.words.fill(0);snapshot.generator.cursor=0;
const p=(id,team,x,y,wall=false)=>({id,team,x,y,wall,class:'M',name:'Player '+id,attributes:[1,10,1,10],giftedness:0,energy:100,max_energy:100,class_active:true,abilities:{}});
const scene={players:[p(1,0,3,3),p(2,0,6,2),p(3,1,4,3,true),p(4,1,10,5)],actor:1,ball:1,target:[6,3],receiver:2,action:'layoff',rng:'normal',weather:'normal',genius_factor:3};scene.players[0].abilities.skill_pass_forward=1;
const context={campaign_generator:structuredClone(snapshot.generator),game:{teams:[{},{}],duration:20,action_duration:2,ball_team_turn:0,injuries_enabled:true,injury_limit:null,easy_start:false,difficult_start:false,objective:null,force_foul:false,force_injury:false,force_card:0,tutorial_foul:0,tutorial_injury:0},players:Object.fromEntries(scene.players.map(p=>[p.id,{id:p.id,team:p.team,position:[p.x,p.y],energy:100,wall:p.wall}])),restarts:[{throw_in:false,corner:false,free_kick:true,turns_remaining:0,ball_slot:0},{throw_in:false,corner:false,free_kick:false,turns_remaining:0,ball_slot:-1}],ball_hand:false,ball_head:false,ball_position:[3,3],walls:[[],[[6,3]]],wall_members:[[],[{player:3,position:[6,3]}]]};
const live={scene,source:'Captured free-kick geometry',notices:[],draw_snapshot:snapshot,contact_context:context};
function backend(n,a){return JSON.parse(execFileSync(path.resolve('src-tauri/target/release/examples/'+n+'.exe'),[],{input:JSON.stringify(n==='calculate_play'?a.scene:a),encoding:'utf8',maxBuffer:8*1024*1024,stdio:['pipe','pipe','pipe']}));}
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',(n,a)=>{if(n==='app_version')return '0.14.0';if(n==='discover_saves')return [];if(n==='read_live_match')return live;if(['calculate_play','forecast_play'].includes(n))return backend(n,a);throw Error(n);});
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(()=>{state.page='calculator';render();});await page.evaluate(()=>document.querySelector('#calc-live').onclick());
 await page.waitForFunction(()=>calc.analysis?.legal===false&&calc.analysis.reason.includes('defending wall square'));
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([6,3]).includes('layoff')),false);
 assert.equal(await page.evaluate(()=>calculatorAvailablePlays([5,2]).includes('layoff')),true);
 assert.match(await page.locator('#calc-summary').textContent(),/defending wall square/);
 const before=await page.evaluate(()=>JSON.stringify({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot}));
 assert.throws(()=>backend('forecast_play',{scene,snapshot,context}),/defending wall square/);
 assert.equal(await page.evaluate(()=>JSON.stringify({scene:calc.scene,context:calc.contactContext,snapshot:calc.drawSnapshot})),before);
 await page.screenshot({path:'test-output/layoff-wall-ui.png'});
 await page.evaluate(()=>{calc.scene.target=[5,2];calculateScene();});await page.waitForFunction(()=>calc.analysis?.legal===true);
 const valid=backend('forecast_play',{scene:{...scene,target:[5,2]},snapshot,context});assert.deepEqual(valid.players.find(p=>p.id===2).x,5);
 assert.deepEqual(errors,[]);console.log('PASS: native wall destination rejection, pitch-menu suppression, legal adjacent target, non-mutating rejection and Rust replay');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
