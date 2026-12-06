const assert=require('node:assert/strict');
const r=require('../src/rules.js');
const classes=Object.keys(r.classHelp);
function valid(v,total){assert.equal(v.length,4);assert.equal(v.reduce((a,b)=>a+b,0),total);assert.ok(v.every(n=>Number.isInteger(n)&&n>=1&&n<=300));}
for(let level=1;level<=100;level++)for(const c of classes){
 const total=r.budget(level),p={className:c,level,skills:[]};
 for(const preset of r.presets(p)){
  const v=r.allocate(total,preset.w);valid(v,total);
  if(['GK','DF','MF','CD','RD','LD','SW','CM','RM','LM','DM'].includes(c))assert.equal(v[0],1,`${c}: ${preset.name} must reserve only minimum Accuracy`);
  if(['F','FW','CF','RF','LF'].includes(c)&&preset.id!=='crosser')assert.equal(v[1],1,`${c}: ${preset.name} reserves only minimum Passing`);
  assert.deepEqual(r.allocate(total,preset.w),v,'deterministic rounding');
  for(let i=0;i<4;i++)for(const n of [-5,1,20,300,1000])valid(r.transfer(v,i,n,total,preset.w),total);
  valid(r.normalize(v,r.budget(Math.min(level+1,100)),preset.w),r.budget(Math.min(level+1,100)));
  valid(r.normalize(v,r.budget(Math.max(level-1,1)),preset.w),r.budget(Math.max(level-1,1)));
 }
}
const defender=r.presets({className:'CD',skills:[]})[0];
assert.deepEqual(r.transfer([10,20,60,10],2,65,100,defender.w),[5,20,65,10],'defender donates Accuracy first');
assert.deepEqual(r.transfer([1,20,60,19],2,65,100,defender.w),[1,15,65,19],'exhaust donor, then next least important');
assert.deepEqual(r.transfer([5,15,60,20],0,1,100,defender.w),[1,15,64,20],'released Accuracy goes to Defence');
const normal=r.presets({className:'CF',skills:[]})[0];
const cannon=r.presets({className:'CF',skills:[{id:'skill_cannon_kick',level:1}]})[0];
assert.ok(cannon.w[0]<normal.w[0]);assert.ok(cannon.w[3]>normal.w[3]);
assert.deepEqual(r.presets({className:'CF',skills:[{id:'skill_cannon_kick',level:0}]})[0].w,normal.w);
const multi={className:'DF',secondary_classes:['cd','sw','rf'],skills:[]};
assert.deepEqual(r.classList(multi),['CD','SW','RF']);assert.ok(r.presets(multi).some(x=>x.id==='crosser'));
assert.ok(!r.presets(multi).some(x=>x.id==='inside'),'defenders omit a scoring preset that would contradict minimum Accuracy');
assert.equal(r.allocate(167,r.presets(multi)[1].w)[0],1,'defensive primary class keeps minimum Accuracy even in versatile presets');
assert.deepEqual(r.presets({...multi,giftedness:0}),r.presets({...multi,giftedness:5}),'giftedness cannot inflate attribute budget or replace role');
for(const id of Object.keys(r.skillHelp)){const p={className:'CF',skills:[{id,level:3}]};valid(r.allocate(r.budget(100),r.presets(p)[0].w),317);}
assert.equal(r.allocate(167,r.presets({className:'AM',skills:[]})[0].w)[0],1,'AM creator recommendation keeps minimum Accuracy');
assert.ok(r.allocate(167,r.presets({className:'AM',skills:[]}).find(x=>x.id==='scorer').w)[0]>1,'explicit AM scoring role keeps Accuracy');
const versatileMid=r.presets({className:'CM',secondary_classes:['cm','am'],skills:[]});
assert.equal(r.allocate(167,versatileMid[0].w)[0],1,'ordinary midfield recommendation keeps minimum Accuracy');
assert.equal(r.allocate(167,versatileMid.find(x=>x.id==='distance').w)[0],164,'trained AM scoring role remains explicitly selectable');
for(let level=1;level<=100;level++){
 const total=r.budget(level),preset=r.presets({className:'AM',skills:[]}).find(x=>x.id==='distance'),v=r.allocate(total,preset.w);
 assert.equal(v[0],Math.min(300,total-3),'distance shooter maximizes Accuracy at every level');
 assert.equal(v[2],1,'distance shooter never spends spare points on Defence');
 valid(v,total);
}
assert.throws(()=>r.budget(0));assert.throws(()=>r.budget(100.5));assert.throws(()=>r.allocate(20,[-1,1,2,3]));assert.throws(()=>r.allocate(20,[0,0,0,0]));
console.log('Allocation checks passed: 100 levels × 21 classes, all presets, donors, caps, level changes, active skills and multi-class roles.');

for(const className of ['FW','CF','RF','LF'])for(let level=1;level<=100;level++){
 const p=r.presets({className,level,skills:[]}).find(p=>p.id==='defensiveForward');assert.ok(p);const v=r.allocate(r.budget(level),p.w);valid(v,r.budget(level));assert.equal(v[1],1);assert.ok(v[0]>v[2]&&v[2]>v[3],'defensive forward prioritizes Accuracy, then Defence, then Control');
}
console.log('Defensive-forward checks passed for every forward class and level.');

for(let category=0;category<4;category++){
 assert.equal(r.classInfo({class:category,class_star:0}).label,'?');
 assert.equal(r.classInfo({class:category,class_star:1}).label,['G','D','M','F'][category]);
 assert.equal(r.classInfo({class:category,class_star:2}).label,['GK','DF','MF','FW'][category]);
 assert.equal(r.classInfo({class:category,class_star:2}).kind,'Universal');
}
for(const code of ['SW','LD','CD','RD','DM','LM','CM','RM','AM','LF','CF','RF']){
 const p={class:code.endsWith('F')?3:2,class_star:2,secondary_classes:[code.toLowerCase()]};
 assert.equal(r.classInfo(p).label,code);assert.equal(r.classInfo(p).kind,'Specialist');assert.deepEqual(r.classList(p),[code]);
}
assert.equal(r.classInfo({class:1,class_star:12,secondary_classes:['cd','sw']}).label,'CD / SW');
assert.deepEqual(r.classList({class:2,class_star:12,secondary_classes:['am']}),['AM']);
assert.equal(r.allocate(167,r.presets({class:2,class_star:12,secondary_classes:['am']}).find(x=>x.id==='distance').w)[0],164);
console.log('Class tiers passed: untrained, four basic, four universal, twelve specialists and earned multi-class allocation.');
