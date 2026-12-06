const fs=require('node:fs'),assert=require('node:assert/strict'),{chromium}=require('playwright');
(async()=>{const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS);try{
 const page=browser.contexts()[0].pages()[0],errors=[];page.on('pageerror',e=>errors.push(e.message));
 assert.equal(await page.evaluate(()=>invoke('app_version')),'0.23.4');
 const s=JSON.parse(fs.readFileSync('tests/fixtures/native-continuous-kickoff-before.json','utf8'));
 const field=(side,key)=>s.contact_context.restarts[side].roster.team_fields.find(([k])=>k===key)[1].value;
 const plan={label:'Interactive regression: cheap preparation policy',policy:{beam_width:1,max_actions:1,replay_budget:4,results:1,priority:'balanced',native_reply_review:false},objectives:{},management:{mode:'preserve'}};
 const input={scene:s.scene,snapshot:s.draw_snapshot,context:s.contact_context,nativeAiSnapshot:s.native_ai_snapshot,executionSnapshot:null,plan,clubs:{human:field(0,'name'),opponent:field(1,'name'),human_country:field(0,'country'),opponent_country:field(1,'country')}};
 const r=await page.evaluate(i=>invoke('evaluate_match_policy',i),input);
 assert(r.live_predictive);assert(r.lines.length);assert(r.lines[0].complete);assert(r.lines[0].steps.length>1);assert(r.replays>4);
 assert(r.lines[0].opponent_reply?.native_ai.available||r.lines[0].opponent_reply?.ending?.kind==='human_goal');
 assert(r.lines.every(l=>l.steps.every(step=>!step.substitution_choice)),'preserve policy applies throughout the turn');
 const warm=await page.evaluate(i=>invoke('evaluate_match_policy',i),input);assert(warm.cache_hit);
 const defensive=JSON.parse(fs.readFileSync('tests/fixtures/search-defensive-efficiency.json','utf8'));
 const h=defensive.snapshot.human[0]?0:1;
 const name=(side,key)=>defensive.context.restarts[side].roster.team_fields.find(([k])=>k===key)[1].value;
 const d=await page.evaluate(i=>invoke('evaluate_match_policy',i),{scene:defensive.scene,snapshot:defensive.snapshot,context:defensive.context,nativeAiSnapshot:defensive.native_ai_snapshot,plan,clubs:{human:name(h,'name'),opponent:name(1-h,'name'),human_country:name(h,'country'),opponent_country:name(1-h,'country')}});
 assert.equal(d.lines[0].opponent_reply?.native_ai.opponent_scores,false,'live plan chooses a verified non-scoring reply in the defensive regression');
 await page.evaluate(({s,r,plan,clubs})=>{state.page='calculator';calc.preparationMode=null;resetCalculatorRestart();Object.assign(calc,{scene:s.scene,selected:s.scene.actor,source:'Disposable regression capture',contactContext:s.contact_context,drawSnapshot:s.draw_snapshot,nativeAiSnapshot:s.native_ai_snapshot,penaltyReadout:null,panel:'recommendations',recommendationIndex:0,recommendationStep:0,matchPlan:{clubs,plan},recommendations:{result:r,captured:{scene:s.scene}}});render();},{s,r,plan,clubs:input.clubs});
 assert(await page.getByText('Turn + predicted reply',{exact:false}).first().isVisible());
 await page.screenshot({path:'test-output/live-plan-native-continuation.png'});
 const visuals=[];
 for(const human of [0,1]){
  for(const kind of ['scored','allowed']){
   const goals=[0,0];goals[kind==='scored'?human:1-human]=1;
   await page.evaluate(({s,r,human,goals})=>{
    state.page='calculator';calc.mode='live';calc.preparationMode=null;resetCalculatorRestart();
    const result=structuredClone(r);result.human_team=human;result.lines=[structuredClone(r.lines[0])];
    const line=result.lines[0];line.goals=goals;line.steps=line.steps.slice(0,1);line.steps[0].goal_delta=goals;
    line.opponent_reply=null;Object.assign(calc,{scene:s.scene,selected:s.scene.actor,source:'Disposable regression capture',contactContext:s.contact_context,drawSnapshot:s.draw_snapshot,nativeAiSnapshot:s.native_ai_snapshot,penaltyReadout:null,panel:'recommendations',recommendationIndex:0,recommendationStep:0,recommendations:{result,captured:{scene:s.scene}}});render();
   },{s,r,human,goals});
   const badge=page.locator('.calc-search-lines .calc-consequence-goal-'+kind);assert(await badge.count()>=1);assert(await badge.first().isVisible());
   const color=await badge.first().evaluate(e=>({background:getComputedStyle(e).backgroundColor,color:getComputedStyle(e).color}));visuals.push({human,kind,...color});
   await page.screenshot({path:`test-output/live-plan-goal-${kind}-side-${human}.png`});
  }
 }
 assert.deepEqual(errors,[]);const report={passed:true,source_override:false,live_game_accessed:false,version:'0.23.4',human_steps:r.lines[0].steps.length,replays:r.replays,native_reply:r.lines[0].opponent_reply.native_ai,defensive_reply:d.lines[0].opponent_reply.native_ai,visuals,errors};
 fs.writeFileSync('test-output/live-plan-native-result.json',JSON.stringify(report,null,2)+'\n');fs.writeFileSync('test-output/live-plan-native-advice.json',JSON.stringify(r,null,2));console.log(JSON.stringify(report));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
