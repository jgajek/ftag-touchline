// Display contract; Rust tests cover semantic target resolution and native replay.
const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {chromium}=require('playwright'),{pathToFileURL}=require('url');
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
  const page=await browser.newPage();
  await page.exposeFunction('backendCall',n=>n==='app_version'?'0.17.3':[]);
  await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
  await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
  const labels=await page.evaluate(()=>{
   const captured={scene:{players:[{id:1,name:'Stale initial name',x:0,y:0}]}};
   const label=(action,extra={})=>calculatorSearchStepLabel({name:'Actor',action,target:[5,1],receiver:null,target_player_name:'Opponent <img src=x>',target_player_position:[5,1],...extra},captured);
   return {
    duels:['tackle','hard_tackle','rollup','pressing','feint','nutmeg','am_feint','dribble','throwin','breakin','flankrun'].map(action=>[action,label(action)]),
    extended:label('rollup',{target:[6,1]}),
    cross:label('cross',{target:[8,3],receiver:1,receiver_name:'Receiver',target_player_name:'Receiver'}),
    layoff:label('layoff',{target:[8,3],receiver:1,target_player_name:'Receiver'}),
    mark:label('restart_mark',{target_player_name:'Marked attacker'}),
    hold:label('hold',{target_player_name:null}),
    taker:label('restart_taker',{target_player_name:null}),
    shot:label('precision',{target_player_name:null}),
    empty:label('move',{target_player_name:null}),
    swap:label('swap',{receiver_name:'Teammate'}),
   };
  });
  for(const [action,label] of labels.duels){assert.ok(label.includes('Actor → Opponent &lt;img src=x&gt;'),action);assert.doesNotMatch(label,/F2|Stale/);}
  assert.match(labels.extended,/Opponent.*follow through/);assert.doesNotMatch(labels.extended,/G2/);
  assert.match(labels.cross,/Actor → Receiver.*delivery I4/);
  assert.match(labels.layoff,/Actor → Receiver.*receive at I4/);
  assert.match(labels.mark,/Actor → Marked attacker/);
  for(const key of ['hold','taker'])assert.doesNotMatch(labels[key],/F2/);
  assert.match(labels.shot,/goal/);assert.doesNotMatch(labels.shot,/F2/);
  assert.match(labels.empty,/F2/);assert.match(labels.swap,/Actor ↔ Teammate/);
  console.log('PASS: all player targets, extended Slide Tackle, cross/layoff locations, marking, self actions, goal labels, empty tiles and escaped names.');
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
