const fs=require('node:fs'),assert=require('node:assert/strict');
let code=fs.readFileSync('src/rules.js','utf8')+'\nconst FTAGRules=globalThis.FTAGRules;\n';
for(const file of ['allocation-profiles','role-training-data','role-profiles','roster-flexibility','club-advisor-engine'])code+=fs.readFileSync('src/'+file+'.js','utf8')+'\n';
const E=new Function('module','window',code+'return ClubAdvisor;')(undefined,undefined);
let next=1;
const player=(c,change={})=>({id:next++,name:'Reserve '+next,class:{G:0,D:1,M:2,F:3}[c],class_star:2,secondary_classes:[{G:'GK',D:'DF',M:'MF',F:'FW'}[c]],age:30,level:20,giftedness:1,attributes:[40,40,40,40],skills:[],energy:100,health:{injured:false},...change});
const roster=()=>['G','G',...Array(8).fill('D'),...Array(6).fill('M'),...Array(6).fill('F')].map(c=>player(c));
const makeModel=(ps,rows=[])=>E.depthModel(ps,{rows});
const block=(ps,remove,m=makeModel(ps))=>E.depthSaleBlock(E.depthReport(ps,m),E.depthReport(ps.filter(p=>p.id!==remove.id),m),m);
let ps=roster(),m=makeModel(ps),group=ps.filter(p=>E.category(p)==='F');
assert.equal(block(ps,group[0],m),null,'genuine excess depth can still be sold');
let thin=ps.filter(p=>E.category(p)!=='F'||group.slice(0,m.targets.F).some(q=>q.id===p.id));
assert.match(block(thin,group[0],m),/attacking rotation cover/,'do not remove the last normal attacking reserve');
assert.match(block(ps,ps[0],m),/backup goalkeeper/,'two owned goalkeepers are retained');

for(const status of [{health:{injured:true,recovery_days:30}},{energy:50}]){
 ps=roster();group=ps.filter(p=>E.category(p)==='F');Object.assign(group[0],status);m=makeModel(ps);
 assert.match(block(ps,group[1],m),/attacking rotation cover/,'injury and fatigue reduce current bench availability');
 // Passing fresh copies to valuation must not erase the captured availability.
 const fresh=ps.map(p=>({...p,energy:100,health:{injured:false}}));
 assert.equal(E.depthReport(fresh,m).ready.F,group.length-1);
}
ps=roster();ps[1].loan=true;m=E.depthModel(ps,{rows:[]},p=>!p.loan);
assert.match(block(ps,ps[0],m),/owned backup goalkeeper/,'a loan is not permanent goalkeeper cover');

// A developing youngster cannot make the best existing reserve redundant.
ps=roster().filter(p=>E.category(p)!=='M');
const seniorA=player('M',{level:80}),seniorB=player('M',{level:80}),spare=player('M',{level:10,class_star:1,secondary_classes:[]}),youth=player('M',{age:17,level:1,class_star:0,secondary_classes:[],attributes:[2,4,3,2]});
ps.push(seniorA,seniorB,spare,youth);m=makeModel(ps);
assert(m.rotationIds.has(spare.id));assert(!m.rotationIds.has(youth.id));
assert.match(block(ps,spare,m),/midfield rotation cover/);

// Two scorers sharing one passer are not two independent complete routes.
ps=roster();const actors=ps.filter(p=>E.category(p)==='F'),providers=ps.filter(p=>E.category(p)==='M');
const route=(actor,provider)=>({status:'contest',pack:{kind:'cannon',actor,provider}});
const row={club:{id:1,name:'Opponent'},answers:[],routes:[route(actors[0],providers[0]),route(actors[1],providers[0])]};
m=makeModel(ps,[row]);assert.match(block(ps,actors[0],m),/backup cannon scoring route/);
row.routes=[route(actors[0],providers[0]),route(actors[0],providers[1])];
m=makeModel(ps,[row]);assert.match(block(ps,providers[0],m),/backup cannon scoring route/,'retain an alternative provider as well as alternative finishers');
const defenders=ps.filter(p=>E.category(p)==='D');row.routes=[];row.answers=[{kind:'long',players:defenders.slice(0,2)}];
m=makeModel(ps,[row]);assert.match(block(ps,defenders[0],m),/backup long counter/,'a second learned defensive counter is injury cover');

ps=roster();m=makeModel(ps);group=ps.filter(p=>E.category(p)==='F');
thin=ps.filter(p=>E.category(p)!=='F'||group.slice(0,m.targets.F-1).some(q=>q.id===p.id));
const signing=player('F'),injuredSigning={...signing,health:{injured:true,recovery_days:40}};
const score=p=>E.rotationValue(E.depthReport([...thin,p],m,false),m);
assert(score(signing)>score(injuredSigning),'an injured signing does not supply immediate rotation cover');

const fixture=JSON.parse(fs.readFileSync('tests/fixtures/club-advisor.json','utf8')),before=JSON.stringify(fixture),plan=E.analyse(fixture.inputs,fixture.snapshot.players,{});
assert.equal(JSON.stringify(fixture),before);assert(plan.depth.total>=16);assert(plan.contracts.some(c=>c.depthProtected));
for(const s of plan.sales.filter(s=>s.depthReason)){
 assert(!s.sell);assert(plan.contracts.find(c=>c.player.id===s.player.id).reason.includes(s.depthReason));
}
console.log('PASS: usable reserves, current injuries/fatigue, owned goalkeeper cover, weak youth, backup scorers/providers/counters and contract explanations protect rotation depth.');
