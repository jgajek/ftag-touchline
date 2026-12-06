const fs=require('fs'),path=require('path'),assert=require('assert/strict');
const {chromium}=require('playwright'),{pathToFileURL}=require('url');
const c=JSON.parse(fs.readFileSync('tests/fixtures/keeper-reply-search.json','utf8'));
const step={actor:108,name:'Mioc',action:'precision',target:[0,3],outcome:'Precision shot saved',draws:[],automatic_moves:[{player:110,name:'Wojtyra <img src=x onerror=window.badMove=1>',from:[1,2],to:[2,3],reason:'Player clears the goal area for the next turn'}]};
const shot={actor:10,name:'Kochanowski',action:'precision',target:[11,3],outcome:'Goal',draws:[[12,3]]};
const reply={possession_probability:.3,opponent_goal_probability:.24,opponent_goal_probability_upper_bound:.44,completed_probability:.8,scoring_example:[{actor:6,name:'Olczyk',action:'pass',target:[9,3],target_player_name:'Kochanowski',outcome:'Ground pass completed',draws:[]},shot],replays:80,policy_samples:200,warnings:[]};
const result={human_team:1,initial_points:3,replays:20,pruned:4,rejected_replays:0,rejected_reasons:[],warnings:[],lines:[{score:42,complete:true,stop:'Opponent turn',goals:[0,0],defensive_priority:true,reply_goal_risk_upper_bound:.44,opponent_reply:reply,valuation:{goals:0,possession:0,energy:0,cards:0,injuries:0,restarts:0,positional_xp:42},steps:[step]}]};
(async()=>{const browser=await chromium.launch({channel:'msedge',headless:true});try{
 const page=await browser.newPage({viewport:{width:1366,height:768}}),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.exposeFunction('backendCall',n=>n==='app_version'?'0.18.3':n==='evaluate_turn'?result:n==='calculate_play'?{legal:true}:[]);
 await page.addInitScript(()=>window.__TAURI__={core:{invoke:(n,a)=>window.backendCall(n,a)}});
 await page.goto(pathToFileURL(path.resolve('src/index.html')).href);
 await page.evaluate(c=>{state.page='calculator';calc.scene=c.scene;calc.contactContext=c.context;calc.drawSnapshot=c.snapshot;render();},c);
 await page.locator('#calc-analyze').click();await page.locator('.calc-search-dialog[open]').waitFor();
 assert.match(await page.locator('.calc-search-valuation > summary').textContent(),/Reply goal risk Unknown.*native AI not forecast/);
 await page.locator('.calc-automatic-moves > summary').click();
 assert.match(await page.locator('.calc-automatic-moves').textContent(),/Wojtyra/);assert.match(await page.locator('.calc-automatic-moves').textContent(),/C4/);
 assert.equal(await page.locator('.calc-search-dialog img').count(),0);assert.equal(await page.evaluate(()=>window.badMove),undefined);
 await page.locator('.calc-search-valuation > summary').click();await page.locator('.calc-scoring-reply > summary').click();
 assert.match(await page.locator('.calc-scoring-reply').textContent(),/Olczyk.*Kochanowski.*Goal/s);
 const risk=await page.evaluate(()=>[calculatorSearchReplyRisk({opponent_reply:{opponent_goal_probability:0,opponent_goal_probability_upper_bound:1}}),calculatorSearchReplyRisk({reply_goal_risk_upper_bound:1})]);
 assert.deepEqual(risk,['Unknown · native AI not forecast','Reply risk not evaluated']);
 // A fully completed sampled policy with no goal must still be unknown.
 assert.equal(await page.evaluate(()=>calculatorSearchReplyRisk({opponent_reply:{opponent_goal_probability:0,opponent_goal_probability_upper_bound:0,completed_probability:1,native_ai:{available:false,opponent_scores:null}}})), 'Unknown · native AI not forecast');
 assert.match(await page.locator('.calc-search-valuation').textContent(),/do not estimate the actual AI/);
 assert.doesNotMatch(await page.locator('.calc-search-valuation > summary').textContent(),/risk 0(?:\.0)?%/);
 for(const width of [1366,1050]){await page.setViewportSize({width,height:768});assert(await page.locator('.calc-search-dialog').evaluate(e=>e.scrollWidth<=e.clientWidth+2));}
 // A completed native reply is a concrete sequence, with no sampled-policy claims.
 const native=JSON.parse(JSON.stringify(result.lines[0]));
 native.opponent_reply={...reply,native_ai:{available:true,opponent_scores:true,reason:'Native policy replayed to your next turn'},
  policy_samples:0,completed_probability:1,example:[...reply.scoring_example],example_probability:1};
 const nativeHtml=await page.evaluate(line=>calculatorSearchValuation(line),native);
 assert.match(nativeHtml,/Native opponent reply prediction/);
 assert.match(nativeHtml,/Olczyk.*Kochanowski/s);
 assert.doesNotMatch(nativeHtml,/Sampled policy only|not executable yet/);
 assert.equal(await page.evaluate(line=>calculatorSearchReplyRisk(line),native),'Opponent scores');
 native.opponent_reply.native_goal_delta=[1,0];
 assert.equal(await page.evaluate(line=>calculatorSearchScoreline(line,1),native),'After opponent reply · 0 goals for, 1 against');
 native.opponent_reply.example[0].contacts=[{offender_name:'Opponent',victim_name:'Our player',resolution:{injured:true,injury_duration:90,card:2}}];
 assert.match(await page.evaluate(line=>calculatorSearchConsequenceSummary(line),native),/Red card: Opponent.*Injury: Our player.*90 days/);

 native.opponent_reply.native_ai.opponent_scores=false;
 assert.equal(await page.evaluate(line=>calculatorSearchReplyRisk(line),native),'No opponent goal in native reply');
 native.opponent_reply.native_ai={available:false,opponent_scores:null,reason:'Missing native restart policy <img src=x onerror=window.badReply=1>'};
 const unknownHtml=await page.evaluate(line=>calculatorSearchValuation(line),native);
 assert.match(unknownHtml,/Native reply incomplete/);assert.doesNotMatch(unknownHtml,/<img/);
 await page.screenshot({path:'test-output/reply-defense-details.png'});assert.deepEqual(errors,[]);
 console.log('PASS: primary defensive risk, honest unresolved bounds, scoring reply, automatic keeper clearance, names and compact layout.');
}finally{await browser.close();}})().catch(e=>{console.error(e);process.exitCode=1;});
