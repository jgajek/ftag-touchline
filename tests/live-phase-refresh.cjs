const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
const handlers={},button={textContent:''};let response,reads=0;
const c={calc:{contactContext:{restarts:[]},searchPriority:'balanced'},state:{page:'calculator'},
 window:{addEventListener:(name,fn)=>handlers[name]=fn},$:(s)=>s==='#calc-evaluate'?button:null,
 invoke:async()=>{reads++;return await response;},
 calculatorCheckMatchPlan(){},resetCalculatorRestart(){},readCalculatorPenaltyAdvice:async()=>{},
 calculatorReviewCaptureKey:()=>'',render(){},Date};
vm.createContext(c);
vm.runInContext(fs.readFileSync('src/calculator-restarts.js','utf8'),c);
const ui=fs.readFileSync('src/calculator-ui.js','utf8');
vm.runInContext(ui.slice(ui.indexOf('async function applyCalculatorLive(')),c);
const search=fs.readFileSync('src/calculator-search.js','utf8');
vm.runInContext(search.slice(search.indexOf('function calculatorLiveKey('),search.indexOf('async function evaluateCalculatorTurn(')),c);
function live(kind,terminated=false){return {scene:{actor:1,players:[]},source:'Live match',draw_snapshot:{human:[true,false]},contact_context:{restarts:kind?[{phase:{kind,active_team:0,kick_team:0}},{}]:[],turn_state:{terminated,period:1,ball_age:2}}};}
(async()=>{
 let previous=live('corner');await c.applyCalculatorLive(previous);
 assert.equal(c.calculatorRecommendLabel(),'Recommend corner attack');
 for(const [next,label]of [[live('free_kick'),'Recommend free-kick attack'],[live(null),'Recommend moves'],[live(null,true),'Refresh half-time advice'],[live(null),'Recommend moves']]){
  handlers.blur();assert.equal(button.textContent,'Read game & recommend');
  response=next;const pending=handlers.focus();assert.equal(button.textContent,'Checking game…');await pending;
  assert.equal(button.textContent,label);assert.equal(c.calc.contactContext,next.contact_context);
 }
 c.calc.recommendations={keep:true};response=live(null);await handlers.focus();
 assert.equal(c.calc.recommendations.keep,true,'unchanged capture preserves advice');
 response=Promise.reject(Error('Game in transition'));await handlers.focus();
 assert.equal(button.textContent,'Read game & recommend','failed capture must not restore obsolete phase label');
 let resolve;response=new Promise(r=>resolve=r);const pending=handlers.focus();
 const newer=live('corner');await c.applyCalculatorLive(newer);resolve(live('free_kick'));await pending;
 assert.equal(c.calc.contactContext,newer.contact_context,'late response cannot overwrite a newer capture');
 const before=reads;c.calc.searchBusy=true;await handlers.focus();assert.equal(reads,before);
 c.calc.searchBusy=false;c.calc.preparationMode='campaign';await handlers.focus();assert.equal(reads,before);
 console.log('Live phase transitions, unchanged advice, failed reads, stale responses and workspace guards passed.');
})().catch(e=>{console.error(e);process.exitCode=1;});
