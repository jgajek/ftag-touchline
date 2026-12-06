const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
const c={calc:{recommendationIndex:0,recommendationStep:null},esc:s=>String(s??'').replaceAll('&','&amp;').replaceAll('<','&lt;'),calculatorActions:{pass:'Ground pass'},calculatorRestartPhase:()=>null};vm.createContext(c);
for(const f of ['calculator-search.js','calculator-adviser.js'])vm.runInContext(fs.readFileSync('src/'+f,'utf8'),c);
const captured={scene:{players:[]}},step={action:'restart_taker',name:'Zielinski',restart_choice:{},outcome:'Taker selected'};
const finish={action:'restart_finish',outcome:'Remaining placements skipped'};
const line={steps:[step,finish],goals:[0,0],valuation:{},score:0,positional_xp_gain:2,corner_attack:{delivery_evaluated:true,setups_tested:10,defensive_setup:[],continuation:[{action:'pass',name:'Attacker',target:[10,3],outcome:'Completed',contacts:[{offender_name:'Defender',resolution:{card:1}}]}]},opponent_reply:{native_ai:{available:false,opponent_scores:null},example:[],replays:0}};
assert(c.calculatorSearchStepLabel(finish,captured).includes('Keep remaining positions'));
assert.equal(c.calculatorAdviceOutcome(line,0),'AI reply not predicted');
assert(c.calculatorCornerPreview(line,captured,0).includes('Refresh after the AI places'));
c.calc.recommendations={result:{human_team:0,initial_phase:null,lines:[line],elapsed_ms:200,replays:100,warnings:[]},captured};
let html=c.calculatorRecommendationsPanel();assert(html.includes('Yellow card: Defender'));assert(html.includes('Positional XP +2'));assert(html.includes('Keep remaining positions'));assert(html.includes('Expected kick after AI setup'));assert(!html.includes('decision replays'));assert(html.indexOf('Make these changes in the game')<html.indexOf('Recommended moves'));
for(const human of [0,1]){const goals=[0,0];goals[human]=1;assert.equal(c.calculatorAdviceOutcome({...line,goals,opponent_reply:null},human),'Goal scored');goals[human]=0;goals[1-human]=1;assert.equal(c.calculatorAdviceOutcome({...line,goals,opponent_reply:null},human),'Goal allowed');}
console.log('Advice hierarchy, explicit skipped placements, conditional kick preview, unknown coverage and critical events passed.');
for(const human of [0,1]){
 const delta=[0,0];delta[human]=1;
 const scored={action:'tackle',outcome:'Ball won',goal_delta:delta,ball_owner_name:'Next player',predicted_ball_position:[5,3]};
 assert.equal(c.calculatorStepOutcome(scored,human),'Goal scored · Tackle wins possession on the goal square');
 assert.equal(c.calculatorStepOutcome(scored,1-human),'Goal allowed · Tackle wins possession on the goal square');
 assert.equal(c.calculatorStepPossession(scored),'Next kickoff: Next player');
 assert.equal(c.calculatorStepPossession({...scored,predicted_ball_position:[11,3]}),'');
}
assert.equal(c.calculatorStepOutcome({action:'tackle',outcome:'Ball won',goal_delta:[0,0]}),'Ball won');
assert.equal(c.calculatorStepPossession({ball_owner_name:'Keeper'}),'Ball with Keeper');
console.log('Tackle goals and post-goal kickoff possession descriptions passed.');
