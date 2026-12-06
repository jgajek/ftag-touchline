const fs=require('node:fs'),assert=require('node:assert/strict'),{chromium}=require('playwright');
(async()=>{
 const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS);
 try{
  const page=browser.contexts()[0].pages()[0],errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  assert.equal(await page.evaluate(()=>invoke('app_version')),'0.23.19');
  const input=JSON.parse(fs.readFileSync('tests/fixtures/reported-lofted-keeper-corner.json','utf8'));
  const result=await page.evaluate(async i=>{
   const original=window.__TAURI__;
   let next,reads=0;
   const mock=(cmd,args)=>cmd==='read_live_match'?(reads++,Promise.resolve(structuredClone(next))):original.core.invoke(cmd,args);
   window.__TAURI__={...original,core:{...original.core,invoke:mock}};
   if(window.__TAURI__.core.invoke!==mock)throw Error('Tauri test boundary was not replaced');
   calculateScene=()=>{};
   state.page='calculator';calc.preparationMode=null;
   const live={scene:i.scene,contact_context:i.context,draw_snapshot:i.snapshot,source:'Live match · minute 82 · PID 123'};
   live.contact_context.restarts.forEach(r=>{r.phase=null;r.corner=false;r.free_kick=false;r.throw_in=false;r.goal_kick=false;r.first_move=false;});
   live.contact_context.turn_state.terminated=false;live.contact_context.turn_state.ball_age=2;
   const human=i.snapshot.human.findIndex(Boolean);live.contact_context.restarts[human].corner=true;
   await applyCalculatorLive(structuredClone(live));const labels=[$('#calc-evaluate').textContent];
   window.dispatchEvent(new Event('blur'));labels.push($('#calc-evaluate').textContent);
   next=structuredClone(live);next.contact_context.restarts[human].corner=false;next.contact_context.restarts[human].free_kick=true;
   await refreshCalculatorLiveState();labels.push($('#calc-evaluate').textContent);
   next.contact_context.restarts[human].free_kick=false;
   await refreshCalculatorLiveState();labels.push($('#calc-evaluate').textContent);
   const source=$('.scope-label').textContent;
   window.__TAURI__=original;
   return {labels,source,reads,checking:calc.liveStateChecking,busy:calc.searchBusy,page:state.page,mode:calc.preparationMode};
  },input);
  console.log(JSON.stringify(result));
  assert.deepEqual(result.labels,['Recommend corner attack','Read game & recommend','Recommend free-kick attack','Recommend moves']);
  assert.equal(result.source,'Live match · minute 82 · PID 123');assert.equal(result.reads,2);assert.deepEqual(errors,[]);
  const proof={passed:true,version:'0.23.19',compiled_ui:true,game_inputs:0,result,errors};
  fs.writeFileSync('test-output/release-0.23.19-native-ui-result.json',JSON.stringify(proof,null,2));console.log(JSON.stringify(proof));
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
