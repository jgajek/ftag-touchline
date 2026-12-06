const fs=require('node:fs'),assert=require('node:assert/strict'),{chromium}=require('playwright');
(async()=>{const browser=await chromium.connectOverCDP(process.env.FTAG_CDP_WS);try{
 const page=browser.contexts()[0].pages()[0],errors=[];page.on('pageerror',e=>errors.push(e.message));assert.equal(await page.evaluate(()=>invoke('app_version')),'0.23.1');
 const capture=JSON.parse(fs.readFileSync('tests/fixtures/keeper-automatic-return.json','utf8'));
 const r=await page.evaluate(async i=>invoke('evaluate_turn',{scene:i.scene,snapshot:i.draw_snapshot,context:i.contact_context,nativeAiSnapshot:i.native_ai_snapshot,executionSnapshot:null,options:{beam_width:24,max_actions:3,replay_budget:1500,results:10,priority:'positional_xp'}}),capture);
 const line=r.lines.find(l=>l.steps.some(s=>s.action==='move'&&s.actor===1));assert(line,'keeper movement remains an evaluated recommendation');assert(line.positional_xp_gain>0,'movement XP is reported');assert(line.valuation.positional_xp>0,'movement XP affects ranking');
 const text=await page.evaluate(l=>calculatorSearchValuation(l),line);assert(text.includes('Positional XP +'+line.positional_xp_gain.toFixed(1)));
 assert.deepEqual(errors,[]);const report={passed:true,game_accessed:false,source_override:false,version:'0.23.1',xp:line.positional_xp_gain,xp_utility:line.valuation.positional_xp,step_xp:line.steps.map(s=>s.positional_xp_gain),replays:r.replays};fs.writeFileSync('test-output/keeper-xp-native-result.json',JSON.stringify(report,null,2));console.log(JSON.stringify(report));
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
