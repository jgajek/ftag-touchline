const fs=require('node:fs'),assert=require('node:assert/strict');
let code=fs.readFileSync('src/rules.js','utf8')+'\nconst FTAGRules=globalThis.FTAGRules;\n';
for(const f of ['allocation-profiles','role-training-data','role-profiles','roster-flexibility','club-advisor-engine','facility-advisor'])code+=fs.readFileSync('src/'+f+'.js','utf8')+'\n';
const {FacilityAdvisor,ClubAdvisor}=new Function('module','window',code+'return {FacilityAdvisor,ClubAdvisor};')(undefined,undefined);
const fixture=JSON.parse(fs.readFileSync('tests/fixtures/club-advisor.json','utf8'));
const player=(id,age=22,injured=false)=>({...structuredClone(fixture.snapshot.players[0]),id,name:'Player '+id,age,class:2,level:10,giftedness:2,health:{injured},energy:100});
const quote=(id,current=0,cash=0,glory=5)=>({id,name:id,current,cost:{cash,glory},xp_bonus_delta:id==='mf'?20:id==='junior_exp'?10:null,benefit:'Marginal '+id+' benefit'});
let save,data,plan;
function reset(){
 save={players:Array.from({length:18},(_,i)=>player(i)),facilities:{stadium_level:0,improvements:{base:5,infirmary:5,junior_school:5,scout_center:5}},resources:{money:100000,glory:100,fans:100}};
 data={facility_upgrades:[quote('mf'),quote('junior_exp'),quote('massagist'),quote('medic'),quote('stadium',0,1000,0),quote('junior_school',5,30000,0)]};
 plan={budget:{cash:90000,glory:80},reserve:{cash:10000,glory:20},renewalSpend:{cash:0,glory:0},recruits:[],needs:[],renewalShortfall:false};
}
const run=focus=>FacilityAdvisor.analyse(data,save,plan,focus);
reset();const before=JSON.stringify([save,data,plan]);let p=run();assert.equal(p.next.id,'mf');assert.equal(JSON.stringify([save,data,plan]),before);
// Older players can still gain useful levels before retirement.
reset();save.players.forEach(p=>p.age=31);assert(run().candidates.some(c=>c.id==='mf'&&c.score>0));
// A youth-heavy squad shifts the priority toward an upgrade benefiting all of them.
save.players=Array.from({length:18},(_,i)=>({...player(i,i<15?18:26),class:1+i%3}));assert.equal(run().next.id,'junior_exp');
// Thin availability favors prevention, not a promise to heal current injuries.
reset();save.players=Array.from({length:14},(_,i)=>player(i,31,i<4));assert.equal(run('performance').next.id,'massagist');
assert.equal(run().injured,4);
// Expansion must have a useful, fully budgeted follow-up; spare capacity goes straight to staff.
reset();data.facility_upgrades=[quote('mf'),quote('base',0,30000,0)];save.facilities.improvements.base=0;
p=run();assert.equal(p.next.upgrade.id,'base');assert.equal(p.next.followup.id,'mf');assert.deepEqual(p.next.total,{cash:30000,glory:5});
plan.budget.glory=4;p=run();assert(p.hold);assert.equal(p.next.shortfall.glory,1);
save.facilities.improvements.base=1;plan.budget.glory=5;p=run();assert.equal(p.next.upgrade.id,'mf');assert.equal(p.next.followup,null);
// No future sale income, separate currencies, contract protection and safe zero-budget behavior.
reset();plan.budget={cash:0,glory:0};assert(run().hold);assert(run().next.shortfall.cash>0||run().next.shortfall.glory>0);
reset();plan.renewalShortfall=true;assert(run().hold);assert(run().candidates.every(c=>!c.affordable));
// A stadium recommendation needs evidence of demand. Maxed upgrades never appear.
reset();data.facility_upgrades=[quote('stadium',0,1000,0)];assert.equal(run().next,null);save.resources.fans=500;assert.equal(run().next.id,'stadium');
data.facility_upgrades=[quote('mf',10)];assert.equal(run().next,null);
// The real shared planner preserves the two-currency accounting used by facilities.
const shared=ClubAdvisor.analyse(fixture.inputs,fixture.snapshot.players,{});
p=FacilityAdvisor.analyse(fixture.inputs,fixture.snapshot,shared);assert.deepEqual(p.budget,shared.budget);
reset();let start=performance.now();for(let i=0;i<1000;i++)run();const ms=performance.now()-start;
require('./performance-budget.cjs')('1,000 facility comparisons',ms);
console.log(JSON.stringify({passed:true,scenarios:12,readonly:true,comparisons_1000_ms:Math.round(ms)}));

// Marginal XP follows the game's giftedness slowdown, not raw headcount.
reset();data.facility_upgrades=[quote('mf'),quote('fw')];
save.players=[...Array.from({length:10},(_,i)=>({...player(i,22),class:2,level:18,giftedness:0})),...Array.from({length:5},(_,i)=>({...player(20+i,22),class:3,level:18,giftedness:5}))];
p=run();assert.equal(p.next.id,'fw');assert.match(p.candidates.find(c=>c.id==='mf').reason,/10–30%/);
// No benefit can be sold to a capped youth cohort.
save.players=save.players.map(p=>({...p,age:18,level:100}));data.facility_upgrades=[quote('junior_exp'),quote('mf'),quote('fw')];assert.equal(run().next,null);
// Equal cohorts can be separated by concrete tactical development needs.
reset();data.facility_upgrades=[quote('mf'),quote('fw')];save.players=[{...player(1),class:2},{...player(2),class:3}];
plan.needs=[{prospects:[{player:save.players[1]}]}];assert.equal(run().next.id,'fw');
// A youth bonus loses runway as the eligible cohort approaches 21.
reset();data.facility_upgrades=[quote('junior_exp')];save.players=[player(1,18)];const early=run().next.rank;save.players[0].age=20;assert(run().next.rank<early);
console.log(JSON.stringify({marginal_development_scenarios:4,passed:true}));
