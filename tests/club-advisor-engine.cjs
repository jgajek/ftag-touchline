const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
let code=fs.readFileSync('src/rules.js','utf8')+'\nconst FTAGRules=globalThis.FTAGRules;\n';
for(const file of ['allocation-profiles','role-training-data','role-profiles','roster-flexibility','club-advisor-engine'])code+=fs.readFileSync('src/'+file+'.js','utf8')+'\n';
const engine=new Function('module','window',code+'return ClubAdvisor;')(undefined,undefined),ctx={};
const capture=JSON.parse(fs.readFileSync('tests/fixtures/club-advisor.json','utf8'));
ctx.data=capture.inputs;ctx.players=capture.snapshot.players;
const run=opts=>{ctx.options=opts;return engine.analyse(ctx.data,ctx.players,opts);};
const original=JSON.stringify(capture),start=performance.now();let p=run({});const ms=performance.now()-start;
function check(plan){
 assert(plan.budget.cash>=0&&plan.budget.glory>=0);
 const sum={cash:plan.reserve.cash+plan.budget.cash+plan.renewalSpend.cash,glory:plan.reserve.glory+plan.budget.glory+plan.renewalSpend.glory};
 for(const r of plan.recruits){sum.cash+=r.cost.cash;sum.glory+=r.cost.glory;assert(r.cost);assert(!r.block);assert(r.selected);}
 if(plan.projectFunded){sum.cash+=plan.project.cost.cash;sum.glory+=plan.project.cost.glory;}
 assert.deepEqual(sum,{cash:plan.resources.cash,glory:plan.resources.glory},'portfolio spends only current cash and Glory');
 assert(plan.sales.filter(s=>s.sell).length<=Math.max(0,ctx.players.length-14));
 assert(!plan.sales.some(s=>s.sell&&plan.contracts.some(c=>c.player.id===s.player.id&&c.funded)),'no simultaneous renewal and sale');
 assert(!plan.candidates.some(t=>!t.cost&&t.selected),'unknown quotes cannot be funded');
 if(plan.renewalShortfall){assert.equal(plan.recruits.length,0);assert(!plan.projectFunded);}
 const retained=ctx.players.filter(q=>!plan.sales.some(s=>s.sell&&s.player.id===q.id));
 ctx.retained=retained;const lost=engine.coverageLoss(ctx.players,retained,ctx.data.opponents);assert.equal(lost.length,0,'combined sales preserve scoring/counter options');
}
check(p);assert.equal(JSON.stringify(capture),original,'analysis leaves input unchanged');
for(const money of [0,2000,50000,5000000])for(const glory of [0,20,1000])for(const priority of ['balanced','rebuild','promotion']){
 ctx.data=structuredClone(capture.inputs);ctx.data.resources={money,glory,fans:100};
 for(const project of ['',ctx.data.investments[0]?.id])check(run({priority,project,cashReserve:0,gloryReserve:0}));
}
// A huge prospective sale must never fund a current purchase or change balances.
ctx.data=structuredClone(capture.inputs);ctx.data.resources={money:0,glory:0,fans:100};for(const c of ctx.data.contracts)c.offers=[{id:'huge',buyer:'Buyer',cash:100000000,glory:1000,immediate:true}];
p=run({cashReserve:0,gloryReserve:0});check(p);assert.equal(p.recruits.length,0);
// One-year coverage comes before optional longer contracts and infrastructure.
ctx.data=structuredClone(capture.inputs);ctx.data.resources={money:100000,glory:0,fans:100};
const due=ctx.data.contracts.filter(c=>c.renewals.length);for(const c of due)c.renewals=[{years:1,label:'Add 1 year',cost:{cash:1000,glory:0}},{years:3,label:'Add 3 years',cost:{cash:99000,glory:0}}];
p=run({project:ctx.data.investments[0]?.id,cashReserve:0,gloryReserve:0});check(p);assert(p.contracts.filter(c=>c.due).every(c=>c.funded));
require('./performance-budget.cjs')('Initial club analysis',ms);
// A combination of lucrative offers cannot dismantle unique skill packages.
ctx.data=structuredClone(capture.inputs);ctx.players=structuredClone(capture.snapshot.players);
const keeper=ctx.players.find(p=>p.class===0),field=ctx.players.filter(p=>p.class!==0);
keeper.skills=[{id:'skill_strong_gk',level:3}];field[0].skills=[{id:'skill_cannon_kick',level:3}];field[1].skills=[{id:'skill_pass_forward',level:3}];
ctx.data.opponents=[{id:999,name:'Skill opponent',players:[{...structuredClone(keeper),skills:[{id:'skill_reaction',level:3}]},{...structuredClone(field[0]),id:9999}]}];
for(const c of ctx.data.contracts)c.offers=[{id:'lucrative',buyer:'Buyer',cash:10000000,glory:500,immediate:true}];
p=run({});check(p);for(const id of [keeper.id,field[0].id,field[1].id])assert(!p.sales.some(s=>s.sell&&s.player.id===id),'retain unique counter, finish and Layoff partner');
// Mixed offers use the declared shadow value, while remaining two currencies.
ctx.players=capture.snapshot.players;ctx.data=structuredClone(capture.inputs);p=run({});const surplus=p.sales.find(s=>s.sell);
assert(surplus,'fixture includes a surplus player');
ctx.data.contracts.find(c=>c.player_id===surplus.player.id).offers=[{id:'cash',buyer:'Cash club',cash:100,glory:0},{id:'glory',buyer:'Glory club',cash:0,glory:5}];
assert.equal(run({gloryValue:100}).sales.find(s=>s.player.id===surplus.player.id).offer.id,'glory');
assert.equal(run({gloryValue:10}).sales.find(s=>s.player.id===surplus.player.id).offer.id,'cash');
// Cash to retain the team takes precedence over an attractive Glory valuation.
ctx.data.resources.money=0;ctx.data.resources.glory=0;
assert.equal(run({gloryValue:1000000,cashReserve:0,gloryReserve:0}).sales.find(s=>s.player.id===surplus.player.id).offer.id,'cash');
// A low-giftedness teenager is succession cover, even with weak current skills.
ctx.data=structuredClone(capture.inputs);ctx.players=structuredClone(capture.snapshot.players);
ctx.data.targets=[];ctx.data.investments=[];
ctx.data.resources={money:1000000,glory:0,fans:100};
for(const p of ctx.players){p.age=33;p.contract=1;}
const junior=ctx.players.find(p=>p.class===3);junior.age=19;junior.giftedness=0;junior.skills=[];junior.attributes=[1,1,1,1];
for(const c of ctx.data.contracts){c.renewals=[1,2,3].map(years=>({years,label:`Add ${years} years`,cost:{cash:years*1000,glory:0}}));c.offers=[{id:'tempting',buyer:'Buyer',cash:10000000,glory:0}];}
for(const priority of ['balanced','rebuild','promotion']){
 p=run({priority,cashReserve:0,gloryReserve:0});check(p);
 const contract=p.contracts.find(c=>c.player.id===junior.id),sale=p.sales.find(s=>s.player.id===junior.id);
 assert(!sale.sell,'do not sell the only young attacker for immediate marginal value');
 assert(contract.funded);assert.equal(contract.chosen.years,3,'secure development years regardless of giftedness');
 assert.match(contract.reason,/younger attacker.*32 or older/);
 assert(p.contracts.filter(c=>c.funded&&c.player.age>=32).every(c=>c.chosen.years===1),'veterans receive bridge contracts');
}
// With one affordable renewal, prioritize the successor over duplicated veterans.
ctx.data.resources.money=1000;
ctx.data.contracts.find(c=>c.player_id===ctx.players.find(p=>p.class===0).id).renewals=[];
p=run({cashReserve:0,gloryReserve:0});check(p);
assert(p.contracts.find(c=>c.player.id===junior.id).funded);
assert.equal(p.contracts.filter(c=>c.funded).length,1);
assert(p.renewalShortfall);assert.equal(p.recruits.length,0);
// Succession matters beyond the youth band, while a loan is no owned successor.
ctx.data.resources.money=1000000;junior.age=25;
p=run({cashReserve:0,gloryReserve:0});check(p);
assert(!p.sales.find(s=>s.player.id===junior.id).sell);
assert.equal(p.contracts.find(c=>c.player.id===junior.id).chosen.years,2);
const loan={...structuredClone(junior),id:999999,age:19};ctx.players.push(loan);
ctx.data.contracts.push({player_id:loan.id,renewals:[],sale_block:'Loan player: cannot sell',renewal_block:'Loan player: contract belongs to the parent club',offers:[]});
p=run({cashReserve:0,gloryReserve:0});check(p);
assert.match(p.contracts.find(c=>c.player.id===junior.id).reason,/younger attacker/);
assert.doesNotMatch(p.contracts.find(c=>c.player.id===loan.id).reason,/Retain a young/);
console.log(JSON.stringify({passed:true,currency_priority_cases:72,readonly:true,shared_budget:true,preserves_tactical_packages:true,initial_analysis_ms:Math.round(ms),targets:capture.inputs.targets.length,scanned:capture.inputs.scanned_players}));
