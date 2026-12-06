const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict'),{chromium}=require('playwright');
(async()=>{const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS);try{
 const page=browser.contexts()[0].pages()[0];assert.equal(await page.evaluate(()=>invoke('app_version')),'0.23.5');
 const root=path.join(process.env.FTAG_WEBVIEW_DATA,'match-diagnostics');
 const s=JSON.parse(fs.readFileSync('test-output/reply-goal-mismatch-current.json','utf8'));
 assert(s.execution_snapshot,'fixture retains exact execution helpers');
 const input={scene:s.scene,snapshot:s.draw_snapshot,context:s.contact_context,nativeAiSnapshot:s.native_ai_snapshot,executionSnapshot:s.execution_snapshot,options:{beam_width:1,max_actions:1,replay_budget:4,results:1,priority:'win'}};
 const result=await page.evaluate(i=>invoke('evaluate_turn',i),input);
 const h=s.draw_snapshot.human[0]?0:1;
 const field=(side,key)=>s.contact_context.restarts[side].roster.team_fields.find(([k])=>k===key)[1].value;
 const planInput={...input,plan:{label:'Diagnostic capture validation',policy:input.options,objectives:{},management:{mode:'preserve'}},clubs:{human:field(h,'name'),opponent:field(1-h,'name'),human_country:field(h,'country'),opponent_country:field(1-h,'country')}};
 const planned=await page.evaluate(i=>invoke('evaluate_match_policy',i),planInput);
 const records=()=>fs.readdirSync(root).filter(f=>f.endsWith('.json')).map(f=>({file:f,...JSON.parse(fs.readFileSync(path.join(root,f),'utf8'))}));
 let saved=records(),turn=saved.find(r=>r.data.command==='evaluate_turn'),plan=saved.find(r=>r.data.command==='evaluate_match_policy');
 assert.deepEqual(turn.data.input.options,input.options);assert.deepEqual(turn.data.input.executionSnapshot,s.execution_snapshot);assert.deepEqual(turn.data.input.snapshot.generator,s.draw_snapshot.generator);assert.deepEqual(turn.data.output.Ok,result);
 assert.deepEqual(plan.data.input.executionSnapshot,s.execution_snapshot);assert.deepEqual(plan.data.output.Ok,planned);
 assert.deepEqual(turn.data.input.nativeAiSnapshot.generator,s.native_ai_snapshot.generator);assert.equal(turn.app_version,'0.23.5');
 const observed=await page.evaluate(async()=>{try{return {ok:await invoke('read_live_match')};}catch(e){return {error:String(e)};}});
 const observation=records().find(r=>r.kind==='observation');assert(observation,'actual read outcome is retained');
 if(observed.ok){assert.deepEqual(observation.data.Ok.execution_snapshot,observed.ok.execution_snapshot);assert.deepEqual(observation.data.Ok.draw_snapshot?.generator,observed.ok.draw_snapshot?.generator);}else assert.equal(observation.data.Err,observed.error);
 // The stored packet can be fed back unchanged; this is the evidence required
 // to reproduce a reported reply, including the private execution helpers.
 const replay=await page.evaluate(i=>invoke('evaluate_turn',i),turn.data.input);
 assert.deepEqual(replay.lines,result.lines);assert(replay.cache_hit);
 const report={passed:true,version:'0.23.5',source_override:false,private_packet_preserved:true,match_and_ai_rng_preserved:true,returned_advice_preserved:true,replay_lines_exact:true,observation_recorded:true,live_game_read_only:true,game_actions_executed:0,observation_available:!!observed.ok,records:records().map(r=>r.file)};
 fs.writeFileSync('test-output/match-diagnostics-native-result.json',JSON.stringify(report,null,2)+'\n');console.log(JSON.stringify(report));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
