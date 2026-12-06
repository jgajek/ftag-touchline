const assert=require('assert/strict'),fs=require('fs'),vm=require('vm');
const context=vm.createContext({esc:s=>String(s).replaceAll('<','&lt;'),calculatorActions:{}});
vm.runInContext(fs.readFileSync('src/calculator-search.js','utf8'),context);
const goal={goals:[0,1],stop:'Opponent turn',score:1000,valuation:{goals:1000,possession:0,energy:0,cards:0,injuries:0,restarts:0},opponent_reply:{
 native_ai:{available:false,opponent_scores:null},replays:0,policy_samples:0,
 ending:{kind:'human_goal',title:'Goal · forecast complete',detail:'The forecast stops at your goal. Recompute from the next live state.'}
}};
assert.equal(context.calculatorSearchReplyRisk(goal),'Goal · AI reply not needed');
assert.equal(context.calculatorSearchScoreline(goal,1),'Human turn scores · 1 goals for, 0 against');
const html=context.calculatorSearchValuation(goal);
assert.match(html,/Stopped at goal/);assert.match(html,/No opponent actions replayed/);
assert.doesNotMatch(html,/Native reply incomplete|Native reply unavailable|No opponent goal in this reply|private AI/);
for(const possession of [0,1]){
 const line={...goal,opponent_reply:{native_ai:{available:true,opponent_scores:false,reason:'Captured native reply'},possession_probability:possession,replays:2,policy_samples:0,example:[]}};
 assert.equal(context.calculatorSearchReplyRisk(line),'No opponent goal in native reply');
 assert.match(context.calculatorSearchValuation(line),/Native reply replayed/);
 assert.match(context.calculatorNativeReplyDetails(line.opponent_reply),/2 native actions replayed/);
}
assert.equal(context.calculatorSearchReplyRisk({opponent_reply:{native_ai:{available:false,opponent_scores:null}}}),'Unknown · native AI not forecast');
console.log('PASS: goal cutoff, retained-possession reply labels, and unknown coverage are distinct.');
