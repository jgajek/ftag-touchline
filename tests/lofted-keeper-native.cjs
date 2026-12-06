const fs=require('node:fs'),assert=require('node:assert/strict'),{chromium}=require('playwright');
const read=p=>JSON.parse(fs.readFileSync(p,'utf8').replace(/^\uFEFF/,''));
(async()=>{
 const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS);
 try{
  const page=browser.contexts()[0].pages()[0],errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  assert.equal(await page.evaluate(()=>invoke('app_version')),'0.23.18');
  const input=read('tests/fixtures/reported-lofted-keeper-corner.json');
  const result=await page.evaluate(async i=>{
   const f=await invoke('forecast_play',{scene:i.scene,snapshot:i.snapshot,context:i.context});
   calc.contactContext=f.contact_context;calc.drawSnapshot=f.snapshot;
   const cornerLabel=calculatorRecommendLabel();
   const tackle=calculatorStepOutcome({action:'tackle',outcome:'Ball won',goal_delta:[1,0]},0);
   const kickoff=calculatorStepPossession({goal_delta:[1,0],ball_owner_name:'Slomka',predicted_ball_position:[5,3]});
   return {outcome:f.outcome,position:f.ball_position,index:f.snapshot.generator.index,
    raw:f.raw,history:f.snapshot.history.slice(-7),
    rebound:f.stages.find(s=>s.kind==='rebound')?.tile,
    phase:f.contact_context.restarts[0].phase,
    scores:f.contact_context.restarts.map(r=>r.roster.score),cornerLabel,tackle,kickoff};
  },input);
  assert.equal(result.outcome,'Goalkeeper deflects lofted pass for a corner');
  assert.deepEqual(result.position,[11,6]);assert.deepEqual(result.rebound,[11,4]);
  assert.equal(result.index,84);assert.equal(result.raw.length,10);
  assert.deepEqual(result.history,[5,3,1,4,7,24,14]);
  assert.equal(result.phase.kind,'corner');assert.equal(result.phase.kick_team,0);
  assert.deepEqual(result.scores,[0,0]);
  assert.equal(result.cornerLabel,'Recommend corner attack');
  assert.equal(result.tackle,'Goal scored · Tackle wins possession on the goal square');
  assert.equal(result.kickoff,'Next kickoff: Slomka');assert.deepEqual(errors,[]);
  const proof={passed:true,version:'0.23.18',compiled_engine:true,compiled_ui:true,game_inputs:0,result,errors};
  fs.writeFileSync('test-output/release-0.23.18-native-ui-result.json',JSON.stringify(proof,null,2));
  console.log(JSON.stringify(proof));
 }finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
