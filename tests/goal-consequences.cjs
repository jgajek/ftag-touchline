const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
const scope={};vm.createContext(scope);vm.runInContext(fs.readFileSync('src/calculator-search.js','utf8'),scope);
for(const human of [0,1]){
 const forUs=[0,0],against=[0,0];forUs[human]=1;against[1-human]=1;
 assert.equal(scope.calculatorGoalConsequences(forUs,human)[0].text,'Goal scored');
 assert.equal(scope.calculatorSearchConsequences({goal_delta:against},human)[0].text,'Goal allowed');
 assert.equal(scope.calculatorLineGoalConsequences({goals:forUs},human)[0].kind,'goal-scored');
 const predicted={goals:[0,0],opponent_reply:{native_ai:{available:true,opponent_scores:true},native_goal_delta:against}};
 assert.equal(scope.calculatorLineGoalConsequences(predicted,human)[0].kind,'goal-allowed');
 assert.equal(scope.calculatorLineGoalConsequences({goals:[0,0],opponent_reply:{native_ai:{available:false,opponent_scores:null}}},human).length,0);
}
assert.equal(scope.calculatorSearchConsequences({outcome:'Shot saved',goal_delta:[0,0]},0).length,0);
assert.equal(scope.calculatorSearchConsequences({goal_delta:[1,0],contacts:[{offender_name:'Keeper',resolution:{card:1}}]},0).length,2);
console.log('Goal consequence orientation, known/unknown outcomes and card coexistence passed.');
