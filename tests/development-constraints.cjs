const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto'),assert=require('node:assert/strict'),{execFileSync}=require('node:child_process');
const source=path.resolve('test-output/dlc3_single_1.original'),exe=path.resolve('src-tauri/target/release/examples/preview_action.exe');
const hash=()=>crypto.createHash('sha256').update(fs.readFileSync(source)).digest('hex'),before=hash();
const run=request=>JSON.parse(execFileSync(exe,[source],{input:request?JSON.stringify(request):'',encoding:'utf8',maxBuffer:8*1024*1024,stdio:['pipe','pipe','pipe']}));
const initial=run(),p=initial.players.find(p=>p.development&&p.class_star===0),id=p.id;
for(const matches of [0,1,30,1000000]){
 const players=initial.players.filter(p=>p.development).map(p=>({id:p.id,fields:{},development:{...p.development,specialization_matches:matches}}));
 const result=run({edits:{players},player:id,action:null});
 assert.deepEqual(result.resources,initial.resources);
 for(const old of initial.players){const next=result.players.find(p=>p.id===old.id);if(!old.development){assert.deepEqual(next,old);continue;}
  assert.equal(next.development.specialization_matches,matches);assert.equal(next.development.experience_tier,old.development.experience_tier);assert.equal(next.development.talent_tier,old.development.talent_tier);
  assert.deepEqual(next.skills,old.skills);assert.deepEqual(next.attributes,old.attributes);assert.equal(next.level,old.level);assert.equal(next.class_star,old.class_star);
 }
}
for(const key of ['experience_tier','talent_tier']){
 const dev={...p.development,[key]:p.development[key]===0?1:0};
 assert.throws(()=>run({edits:{players:[{id,fields:{},development:dev}]},player:id,action:null}));
}
for(const key of ['experience_rate','training_rate','specialization_rate'])assert.throws(()=>run({edits:{players:[{id,fields:{[key]:2}}]},player:id,action:null}));
const basicAction={kind:'class',code:'G',grant_xp:true},promoted=run({edits:{},player:id,action:basicAction}).players.find(p=>p.id===id);
const active=promoted.skill_offset,available=promoted.skill_plan.map(p=>p.id),blank=()=>promoted.skills.map(s=>({...s}));
assert.equal(available.length,3);assert.equal(promoted.skill_caps[active],1);
function skillEdit(skills,actions=[basicAction]){return run({edits:{players:[{id,fields:{},actions,skills}]},player:id,action:null});}
let skills=blank();skills[active]={id:available[0],level:1,progress:null};assert.equal(skillEdit(skills).players.find(p=>p.id===id).skills[active].level,1);
skills[active].level=2;assert.throws(()=>skillEdit(skills));
skills[active]={id:available[0],level:0,progress:[30,30]};assert.equal(skillEdit(skills).players.find(p=>p.id===id).skills[active].progress[0],30);
skills[active].level=1;assert.throws(()=>skillEdit(skills),'Cannot train beyond the basic-class cap');
skills=blank();skills[active+1]={id:available[1],level:1,progress:null};assert.throws(()=>skillEdit(skills),'The second slot remains locked');
skills=blank();skills[active]={id:available[0],level:1,progress:null};assert.throws(()=>skillEdit(skills,[]),'Untrained players cannot receive talents');
assert.equal(hash(),before);
console.log('PASS: full-squad 2× positional XP round trips, immutable XP/training perks, removed arbitrary-rate fields, tier-0 prohibition, tier-1 talent/training/slot caps and original-save preservation');
