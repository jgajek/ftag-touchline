const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
const c={calc:{contactContext:{restarts:[]}}};vm.createContext(c);vm.runInContext(fs.readFileSync('src/calculator-restarts.js','utf8'),c);
for(const active_team of [0,1])for(const attacking of [true,false]){
 const p={kind:'corner',active_team,kick_team:attacking?active_team:1-active_team};c.calc.contactContext.restarts=[{phase:p},{}];
 assert.equal(c.calculatorCornerAttacking(),attacking);
 assert.equal(c.calculatorRecommendLabel(),attacking?'Recommend corner attack':'Recommend corner defense');
 assert.equal(c.calculatorRestartTitle(),attacking?'Attacking corner setup':'Corner defense');
}
c.calc.contactContext.restarts=[];assert.equal(c.calculatorRecommendLabel(),'Recommend moves');assert.equal(c.calculatorRestartTitle(),'Match board');
console.log('Attacking/defending corner labels passed for both sides and ordinary play.');
for(const human of [0,1]){
 c.calc.drawSnapshot={human:[human===0,human===1]};
 for(const attack of [true,false]){
  const team=attack?human:1-human;
  for(const [flag,label] of [['corner','corner'],['free_kick','free-kick'],['goal_kick','goal-kick']]){
   c.calc.contactContext={restarts:[{},{}]};c.calc.contactContext.restarts[team][flag]=true;
   assert.equal(c.calculatorRecommendLabel(),flag==='goal_kick'&&attack?'Recommend goal kick':`Recommend ${label} ${attack?'attack':'defense'}`);
  }
 }
}
c.calc.contactContext={restarts:[],turn_state:{terminated:true,period:1}};
assert.equal(c.calculatorRecommendLabel(),'Refresh half-time advice');
c.calc.contactContext.turn_state={ball_age:0};assert.equal(c.calculatorRecommendLabel(),'Recommend kickoff moves');
c.calc.contactContext=null;assert.equal(c.calculatorRecommendLabel(),'Read game & recommend');
console.log('Ready-to-kick flags, human perspective, half-time and kickoff labels passed.');
