const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {pathToFileURL}=require('url'),{chromium}=require('playwright');
const clone=x=>JSON.parse(JSON.stringify(x));
const fixture=JSON.parse(fs.readFileSync('tests/fixtures/loose-ball-search.json','utf8'));
const captured={scene:fixture.scene,draw_snapshot:fixture.snapshot,contact_context:fixture.context,
 source:'AI state capture test',native_ai_snapshot:{generator:clone(fixture.snapshot.generator),continuation_complete:true,warnings:[],
 teams:[{automatic:true,armed:true,sequence_length:1,selected_value:10,idea:null,
 action:{value:10,commands:[{kind:'play',native_id:'aim_kick',origin:[9,4],target:[11,3],via:null}]}},
 {automatic:false,armed:false,sequence_length:null,selected_value:null,idea:null,action:null}]}};
assert.equal(captured.native_ai_snapshot.continuation_complete,true);
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  for(const change of ['private RNG','queued command']){
   const page=await browser.newPage({viewport:{width:1366,height:768}});
   const errors=[];page.on('pageerror',e=>errors.push(e.message));
   const before=clone(captured),after=clone(captured),requests=[];
   const ai=after.native_ai_snapshot;
   if(change==='private RNG')ai.generator.index=(ai.generator.index+1)%624;
   else ai.teams[0].action.commands[0].target[1]=(ai.teams[0].action.commands[0].target[1]+1)%7;
   let reads=0;
   await page.exposeFunction('backendCall',async(name,args)=>{
    if(name==='app_version')return 'test';
    if(name==='discover_saves')return [];
    if(name==='read_live_match')return clone(++reads===1?before:after);
    if(name==='evaluate_turn'){
     requests.push(clone(args));
     return {priority:'balanced',human_team:1,initial_points:3,replays:0,pruned:0,lines:[],warnings:[],rejected_replays:0,rejected_reasons:[]};
    }
    throw Error('Unexpected backend call: '+name);
   });
   await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
   await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
   // Isolate the recommendation capture/retry flow from unrelated duel previews.
   await page.evaluate(()=>{calculateScene=()=>{};readCalculatorPenaltyAdvice=async()=>{};state.page='calculator';render();});
   await page.locator('#calc-evaluate').click();
   await page.locator('.calc-search-dialog[open]').waitFor({timeout:10000}).catch(async e=>{
    console.error({change,reads,requests:requests.length,errors,status:await page.locator('body').innerText()});throw e;
   });
   assert.equal(reads,3,change+' change must trigger verification and one automatic retry');
   assert.equal(requests.length,2,change+' change must discard the first search');
   assert.deepEqual(requests[0].nativeAiSnapshot,before.native_ai_snapshot);
   assert.deepEqual(requests[1].nativeAiSnapshot,after.native_ai_snapshot);
   assert.deepEqual(await page.evaluate(()=>calc.nativeAiSnapshot),after.native_ai_snapshot);
   assert.deepEqual(errors,[]);
   await page.close();
  }
  console.log('PASS: private AI RNG and queued-command changes invalidate a pending recommendation and are forwarded on automatic retry.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
