const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
const calls=[],messages=[];
const c={calc:{scene:{},drawSnapshot:{},contactContext:{},searchPriority:'win',notices:['Native AI audit capture unavailable: Unrecognized scripts']},
 state:{page:'calculator'},clone:structuredClone,toast:s=>messages.push(s),render:()=>{},
 invoke:async(name,input)=>{calls.push({name,input});return {lines:[]};}};
vm.createContext(c);
vm.runInContext(fs.readFileSync('src/calculator-search.js','utf8'),c);
// The actual search action must stop before invoking an approximate search.
c.calculatorSearchStage=()=>{};
(async()=>{
 await c.evaluateCalculatorTurn({live:false});
 assert.equal(calls.length,0);
 assert.match(messages.pop(),/AI reply prediction is unavailable.*Unrecognized scripts/);
 assert.equal(c.calc.searchBusy,false);
 c.calc.nativeAiSnapshot={generator:{index:123},teams:[]};
 await c.evaluateCalculatorTurn({live:false});
 assert.equal(calls.length,1);
 assert.equal(calls[0].name,'evaluate_turn');
 assert.equal(calls[0].input.nativeAiSnapshot.generator.index,123);
 assert.equal(c.calc.recommendations.result.lines.length,0);
 console.log('PASS: missing native AI cannot run approximate live advice; captured AI is forwarded.');
})().catch(e=>{console.error(e);process.exitCode=1;});
