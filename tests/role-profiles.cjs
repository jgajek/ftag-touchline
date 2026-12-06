const assert=require('assert/strict'),fs=require('fs');
global.FTAGRules=require('../src/rules.js');
global.RoleTrainingData=JSON.parse(fs.readFileSync('src/role-training-data.js','utf8').match(/const RoleTrainingData=(.*);/)[1]);
global.localStorage={data:{},getItem(k){return this.data[k]||null;},setItem(k,v){this.data[k]=v;}};
global.AllocationProfiles=require('../src/allocation-profiles.js');
const R=require('../src/role-profiles.js');
assert.deepEqual(RoleTrainingData,JSON.parse(fs.readFileSync('src-tauri/data/skill-plan.json')).skill_plan,'training constants must match native source');
const make=(code='CF')=>({id:1,name:'Finisher',class:FTAGRules.classCodes.indexOf(code),class2:FTAGRules.classCodes.indexOf(code),class_star:2,secondary_classes:[],level:40,giftedness:3,attributes:[70,1,6,60],skills:Array.from({length:2},()=>({id:'',level:0,progress:null})),skill_caps:[3,3],skill_plan:[],development:{talent_tier:0}});
for(const code of FTAGRules.classCodes){const p=make(code),list=R.forPlayer(p);assert(list.length,code+' needs a profile');for(const level of [1,40,100])for(const r of list){p.level=level;const a=R.allocation(p,r);assert.equal(a.reduce((s,x)=>s+x),20+3*(level-1));assert(a.every(x=>Number.isInteger(x)&&x>=1&&x<=300));}}
for(const r of R.profiles){const p=make(r.classes.find(c=>FTAGRules.classCodes.includes(c))||'CF');p.skill_plan=r.skills.map((s,i)=>({id:s.id,months:12+i*8}));const before=JSON.stringify(p);const a=R.recommend(p,r);assert(a.next);assert(a.candidates.every(c=>p.skill_plan.some(s=>s.id===c.id)));assert.equal(JSON.stringify(p),before,'advice is read-only');}
const p=make(),r=R.profiles.find(p=>p.id==='cannon');p.skill_plan=r.skills.map((s,i)=>({id:s.id,months:12+i*8}));
const paths={G:['GK'],D:['DF','SW','LD','CD','RD','DM'],M:['MF','DM','LM','CM','RM','AM'],F:['FW','LF','CF','RF']};
const basicPlayer=(family,job)=>{const q=make({G:'GK',D:'DF',M:'MF',F:'FW'}[family]);q.class_star=1;q.class2=null;q.progression={class_choices:paths[family]};q.skill_plan=job.skills.map(s=>({id:s.id,months:12}));return q;};
for(const [family,jobId,expected] of [['G','keeper','GK'],['D','ball-winner','CD'],['M','playmaker','CM'],['M','midfield-winner','DM'],['F','aerial-target','CF'],['F','cannon','FW'],['F','inside','LF']]){
 const job=R.profiles.find(r=>r.id===jobId),q=basicPlayer(family,job),before=JSON.stringify(q),a=R.promotion(q,job);
 assert.equal(a.code,expected);assert(paths[family].includes(a.code));assert.equal(a.nextCode,expected);assert.equal(a.basic,false);
 assert.equal(JSON.stringify(q),before,'promotion advice must not edit XP, classes or skills');
 q.progression.class_choices=[paths[family][0]];
 const restricted=R.promotion(q,job);assert(!restricted||restricted.code===paths[family][0],'native class choices constrain recommendations');
 q.progression.class_choices=[];assert.equal(R.promotion(q,job),null,'completed or locked native path cannot propose promotion');
 q.class_star=2;assert.equal(R.promotion(q,job),null,'advanced classes do not receive a basic promotion');
}
const inside=R.profiles.find(r=>r.id==='inside'),wing=basicPlayer('F',inside);wing.specialization=Array(13).fill(0);wing.specialization[12]=100;
assert.equal(R.promotion(wing,inside).code,'RF','recorded right-flank XP breaks the symmetric class tie');
const untrained=basicPlayer('F',r);untrained.class_star=0;untrained.progression.class_choices=['G','D','M','F'];
const future=R.promotion(untrained,R.profiles.find(r=>r.id==='general'));
assert.equal(future.basic,true);assert.equal(future.nextCode,'F');assert.equal(future.profile.id,'cannon','native Cannon draw guides the future job');
assert(paths.F.includes(future.code));
untrained.progression=null;assert.equal(R.promotion(untrained,r),null,'unsupported trees do not invent promotions');
for(const profile of R.profiles){
 assert(profile.skills.every(s=>s.target===3),'every profile skill has level 3 as its long-term target');
 for(const support of profile.skills.slice(1)){
  const q=make(profile.classes.find(c=>FTAGRules.classCodes.includes(c))||'CF');
  q.skill_plan=profile.skills.map((s,i)=>({id:s.id,months:12+i*8}));
  q.skills=[{id:profile.skills[0].id,level:3,progress:null},{id:support.id,level:2,progress:null}];
  const advice=R.recommend(q,profile);
  assert.equal(advice.complete,false,'supporting level 2 is not completion');
  assert.equal(advice.next?.id,support.id,'supporting upgrade remains eligible');
  assert.equal(advice.next.level,3);
  q.skill_caps[1]=2;
  assert.equal(R.recommend(q,profile).next,null,'long-term target cannot bypass native cap');
  assert.equal(R.recommend(q,profile).complete,false,'a locked level 3 target is not completed');
  q.skill_caps[1]=3;q.skills[1].progress=[30,60];
  assert.equal(R.recommend(q,profile).next,null,'active supporting upgrade blocks concurrent training');
 }
}
assert.equal(R.recommend(p,r).next.id,'skill_cannon_kick');
p.skill_caps=[0,0,0];assert.equal(R.recommend(p,r).next,null);assert(R.recommend(p,r).blocked.some(x=>x.reason.includes('slot')));
p.skill_caps=[1,0,0];p.skills[0]={id:'skill_head_play',level:1,progress:null};assert.equal(R.recommend(p,r).next,null,'occupied slot cannot be overwritten to fit an ideal');
p.skills[0]={id:'skill_cannon_kick',level:1,progress:null};assert(R.recommend(p,r).blocked.some(x=>x.reason.includes('locked')));
p.skill_caps=[3,3,3];p.skills[0].progress=[60,120];assert.equal(R.recommend(p,r).next,null);assert.equal(R.recommend(p,r).active.progress[0],60);
p.skills[0].progress=null;p.skill_plan=[];assert.equal(R.recommend(p,r).next,null,'unknown draw cannot grant training');
p.skills=r.skills.slice(0,2).map(s=>({id:s.id,level:s.target,progress:null}));assert(R.recommend(p,r).complete,'two slots can complete a package; a third option is not a required extra slot');
const last=make();last.skill_caps=[3,0];last.skill_plan=r.skills.map((s,i)=>({id:s.id,months:i===0?33:12}));assert.equal(R.recommend(last,r).next.id,'skill_cannon_kick','support cannot consume the only slot before the defining skill');
last.skill_plan=last.skill_plan.slice(1);assert(R.recommend(last,r).requiredMissing);assert.equal(R.recommend(last,r).next,null,'do not train a Cannon specialist who cannot learn Cannon');
const passer=make('CM');passer.id=2;passer.name='Provider';passer.skills[0]={id:'skill_pass_forward',level:1};
assert.equal(R.partners(p,'skill_cannon_kick',[p]).ready,false);assert.equal(R.partners(p,'skill_cannon_kick',[p,passer]).ready,true);
assert.equal(R.partners(p,'skill_cannon_kick',[p]).players.length,0,'cannot provide to yourself');
const mult=make('CM');mult.secondary_classes=['CM','AM'];assert(R.forPlayer(mult).some(r=>r.id==='playmaker'));assert(R.forPlayer(mult).some(r=>r.id==='cannon'));
R.save(p,'saveA','cannon');assert.equal(R.selected(p,'saveA'),'cannon');assert.equal(R.selected(p,'saveB'),undefined);
assert.equal(AllocationProfiles.preset(p,'saveA').id,'role:cannon','choosing a job also preserves its future level-allocation weights without editing attributes');
assert.throws(()=>R.save(p,'saveA','keeper'));
localStorage.setItem('touchline.roleProfiles.v1','broken');R.save(p,'saveA','cannon');assert.equal(R.selected(p,'saveA'),'cannon');
assert(FTAGRules.presets(p).some(r=>r.id==='role:cannon'));
AllocationProfiles.set(p,'saveA','role:cannon');assert.equal(AllocationProfiles.preset(p,'saveA').id,'role:cannon');
console.log('PASS: every earned role covered; budgets, native draws/caps, occupied slots, active courses, completion, squad pairs, multiclass and saved allocation integration.');

const migrated=make('CF');
AllocationProfiles.set(migrated,'legacy','finisher');assert.equal(R.current(migrated,'legacy').id,'shooter');
assert.equal(AllocationProfiles.get(migrated,'legacy'),'finisher','reading old settings never rewrites them');
R.save(migrated,'legacy','cannon');AllocationProfiles.set(migrated,'legacy','role:aerial-target');
assert.equal(R.current(migrated,'legacy').id,'aerial-target','current allocation preference wins over the older role cache');
assert.equal(R.preset(migrated,'legacy').name,R.current(migrated,'legacy').name);
assert.deepEqual(FTAGRules.allocate(FTAGRules.budget(migrated.level),R.preset(migrated,'legacy').w),R.allocation(migrated,R.current(migrated,'legacy')));
assert.equal(R.current({...migrated,class:0,class2:0},'legacy').id,'keeper','incompatible saved role falls back safely');
