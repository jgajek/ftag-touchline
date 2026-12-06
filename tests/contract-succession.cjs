const fs=require('node:fs'),assert=require('node:assert/strict');
let code=fs.readFileSync('src/rules.js','utf8')+'\nconst FTAGRules=globalThis.FTAGRules;\n';
for(const file of ['allocation-profiles','role-training-data','role-profiles','roster-flexibility','club-advisor-engine'])code+=fs.readFileSync('src/'+file+'.js','utf8')+'\n';
const engine=new Function('module','window',code+'return ClubAdvisor;')(undefined,undefined);
const player=(id,change={})=>({id,name:'Player '+id,class:1,class_star:2,secondary_classes:['SW'],age:33,level:15,giftedness:0,attributes:[1,5,40,20],skills:[{id:'skill_pass_forward',level:1}],...change});
const outgoing=player(1),young=player(2,{age:21}),older=player(3,{age:32}),loan=player(4,{age:19,loan:true});
let plan=engine.replacementPlan(outgoing,[young,older,loan,player(5,{class:0,secondary_classes:['GK'],age:18})]);
assert.deepEqual(plan.longTerm.map(q=>q.player.id),[2]);assert(plan.longTerm[0].ready);
assert(plan.current.some(q=>q.player.id===3));assert(plan.longTerm[0].covers.includes('Sweeper'));
assert(plan.longTerm[0].covers.includes('Layoff Pass 1'));
const different=player(6,{age:20,secondary_classes:['CD'],skills:[]});
plan=engine.replacementPlan(outgoing,[different]);assert(!plan.longTerm[0].ready);
assert.deepEqual(plan.longTerm[0].missing,['Sweeper','Layoff Pass 1']);
assert(plan.gaps.includes('Sweeper'),'a young central defender is not asserted to possess sweeper abilities');
plan=engine.replacementPlan(outgoing,[older]);assert.equal(plan.longTerm.length,0);assert.equal(plan.current.length,1);
const trainee=player(7,{age:19,level:2,attributes:[1,2,5,4]});
plan=engine.replacementPlan(outgoing,[trainee]);assert(!plan.longTerm[0].ready,'matching skills do not imply comparable current strength');
const multi=player(8,{secondary_classes:['SW','CD']});
plan=engine.replacementPlan(multi,[young,player(9,{age:22}),player(10,{age:23,secondary_classes:['CD']})]);
assert(plan.longTerm.some(q=>q.player.id===10),'choose complementary class cover rather than two duplicate sweepers');
assert.equal(plan.gaps.length,0);
plan=engine.replacementPlan(player(11,{secondary_classes:['DF'],skills:[{id:'skill_roll_up',level:3}]}),[young]);
assert(plan.gaps.includes('Universal defender'));assert(plan.gaps.includes('Slide Tackle 3'));

const fixture=JSON.parse(fs.readFileSync('tests/fixtures/club-advisor.json','utf8'));
plan=engine.analyse(fixture.inputs,fixture.snapshot.players,{});
const surplus=new Set(plan.sales.filter(s=>s.sell).map(s=>s.player.id));assert(surplus.size>0);
for(const contract of plan.contracts.filter(c=>c.surplus)){
 assert(surplus.has(contract.player.id));assert(contract.succession);
 for(const option of [...contract.succession.current,...contract.succession.longTerm]){
  assert(!surplus.has(option.player.id),'another surplus player cannot be the successor');assert(!option.player.loan);
 }
 for(const option of contract.succession.longTerm)assert(option.player.age<=28);
 assert.equal(contract.succession,plan.sales.find(s=>s.player.id===contract.player.id).succession);
}
console.log('PASS: named succession uses retained owned players, earned roles, learned skills, current strength and a younger horizon; gaps remain explicit.');
