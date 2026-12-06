const fs=require('node:fs'),assert=require('node:assert/strict');
let code=fs.readFileSync('src/rules.js','utf8')+'\nconst FTAGRules=globalThis.FTAGRules;\n';
for(const f of ['allocation-profiles','role-training-data','role-profiles','roster-flexibility','club-advisor-engine'])code+=fs.readFileSync('src/'+f+'.js','utf8')+'\n';
const engine=new Function('module','window',code+'return ClubAdvisor;')(undefined,undefined);
const capture=JSON.parse(fs.readFileSync('tests/fixtures/club-advisor.json','utf8'));
const base={...structuredClone(capture.snapshot.players.find(p=>p.class===3)),id:90001,age:19,level:15,giftedness:0,class_star:2,secondary_classes:[],attributes:[20,1,1,20],skills:[]};
const q=change=>engine.quality({...structuredClone(base),...change});
assert(q({giftedness:3}).development>q({}).development,'native 100% vs 10% XP affects upside');
assert.equal(q({giftedness:3}).experienceRate,1);assert.equal(q({}).experienceRate,.1);
assert(q({level:40}).currentAbility>q({}).currentAbility);
assert(q({class_star:8}).specialization>q({class_star:2}).specialization,'specialization continues beyond the class unlock');
assert(q({class_star:21}).specialization>q({class_star:8}).specialization);
assert(q({secondary_classes:['FW','CF']}).specialization>q({secondary_classes:['FW']}).specialization);
assert(q({skills:[{id:'skill_roll_up',level:3}]}).talents>q({skills:[{id:'skill_roll_up',level:1}]}).talents,'all learned talents count');
assert(q({class:0,attributes:[1,1,90,20]}).position>q({class:0,attributes:[90,1,1,20]}).position,'position changes relevant attributes');
assert(q({age:19}).longevity>q({age:33}).longevity);
assert(q({progression:{nodes:[{id:'experience2',learned:true}]}}).development>q({}).development);

function scenario(){
 const data=structuredClone(capture.inputs),players=structuredClone(capture.snapshot.players);
 data.resources={money:1000000,glory:0,fans:100};data.targets=[];data.investments=[];
 for(const p of players){p.age=33;p.contract=1;}
 const prospects=[0,1,3].map((giftedness,i)=>({...structuredClone(base),id:90001+i,name:'Prospect '+giftedness,giftedness}));players.push(...prospects);
 for(const c of data.contracts)c.renewals=[];
 for(const p of prospects)data.contracts.push({player_id:p.id,renewals:[1,2,3].map(years=>({years,label:`Add ${years} years`,cost:{cash:1000*years,glory:0}})),offers:[]});
 return {data,players,prospects};
}
let s=scenario(),p=engine.analyse(s.data,s.players,{cashReserve:0,gloryReserve:0});
const contract=(plan,id)=>plan.contracts.find(c=>c.player.id===id);
assert.equal(contract(p,90003).preferred.years,3);
assert.equal(contract(p,90001).preferred.years,2,'weaker third prospect is not automatically given longest term');
assert(p.contracts.findIndex(c=>c.player.id===90003)<p.contracts.findIndex(c=>c.player.id===90001),'giftedness affects peer ranking');
s.players.find(p=>p.id===90001).level=60;s.players.find(p=>p.id===90001).attributes=[150,1,1,30];
p=engine.analyse(s.data,s.players,{cashReserve:0,gloryReserve:0});
assert.equal(contract(p,90001).preferred.years,3,'large level and ability advantage can outweigh giftedness');

s=scenario();for(const a of s.prospects)a.giftedness=3;
const expensive=s.data.contracts.find(c=>c.player_id===90001);for(const c of expensive.renewals)c.cost.cash*=1000;
s.data.resources.money=1000;
p=engine.analyse(s.data,s.players,{cashReserve:0,gloryReserve:0});
assert(!contract(p,90001).funded,'expensive duplicate cannot displace affordable equivalent successors');
assert(p.contracts.some(c=>c.player.id!==90001&&c.funded));
assert.equal(contract(p,90002).valuation.annualCost.cash,1000);
assert(contract(p,90002).valuation.renewalEfficiency>contract(p,90001).valuation.renewalEfficiency);
assert(contract(p,90001).valuation.replacementId!=null);
assert(p.budget.cash>=0&&p.budget.glory>=0);
// Longer youth terms need a financial reason, not an age-based default.
s=scenario();
for(const c of s.data.contracts.filter(c=>c.player_id>=90001))c.renewals=[
 {years:1,label:'Add 1 year',cost:{cash:668,glory:0}},
 {years:2,label:'Add 2 years',cost:{cash:1793,glory:0}},
 {years:3,label:'Add 3 years',cost:{cash:3117,glory:0}}];
p=engine.analyse(s.data,s.players,{cashReserve:0,gloryReserve:0});
assert.equal(contract(p,90003).chosen.years,1,'actual Bartosiewicz quotes favor one year');
assert.match(contract(p,90003).reason,/lowest quoted cost per year/);
for(const c of s.data.contracts.filter(c=>c.player_id>=90001))c.renewals.find(q=>q.years===3).cost.cash=1500;
p=engine.analyse(s.data,s.players,{cashReserve:0,gloryReserve:0});
assert.equal(contract(p,90003).chosen.years,3,'a real annual saving can justify a longer commitment');
console.log('PASS: position, age, level, specialization, all talents, native giftedness XP, peers and renewal costs affect valuation.');
