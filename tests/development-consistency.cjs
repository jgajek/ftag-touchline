const fs=require('node:fs'),assert=require('node:assert/strict');
const storage=new Map();Object.defineProperty(globalThis,'localStorage',{configurable:true,value:{getItem:k=>storage.get(k)||null,setItem:(k,v)=>storage.set(k,v)}});
let code=fs.readFileSync('src/rules.js','utf8')+'\nconst FTAGRules=globalThis.FTAGRules;\n';
for(const f of ['allocation-profiles','role-training-data','role-profiles','roster-flexibility','club-advisor-engine'])code+=fs.readFileSync('src/'+f+'.js','utf8')+'\n';
const {R,F,E}=new Function('module','window',code+'return {R:RoleProfiles,F:RosterFlexibility,E:ClubAdvisor};')(undefined,undefined);
const path='consistency-career';
const player={id:518445,name:'Wołkowicz',age:33,level:11,giftedness:0,class:1,class_star:1,secondary_classes:[],attributes:[13,5,27,5],
 skills:[{id:'skill_reaction',level:1}],skill_plan:[{id:'skill_reaction',months:14},{id:'skill_far_pass',months:20},{id:'skill_pass_forward',months:29}],
 progression:{class_choices:['DF','SW','LD','CD','RD','DM']},specialization:[0,47,69,50,49,1,0,0,0,0,0,0,0]};
const need={id:'flank-counter',profile:'flank-cover'};
assert.equal(R.promotion(player,R.current(player,path)).code,'DF');
assert.equal(R.promotion(player,R.profiles.find(r=>r.id==='flank-cover')).code,'LD','reproduces the forced-profile mismatch');
assert.deepEqual(F.promotionProspects([player],need,path),[],'a flank gap must not override the DF development plan');
R.save(player,path,'ball-winner');assert.equal(R.promotion(player,R.current(player,path)).code,'CD');
assert.deepEqual(F.promotionProspects([player],need,path),[],'saved profiles are authoritative too');
const flank={...player,id:9,progression:{class_choices:['LD','RD']}};
assert.equal(F.promotionProspects([flank],need,path)[0].code,R.promotion(flank,R.current(flank,path)).code,'a compatible primary promotion can fill the gap');

const capture=JSON.parse(fs.readFileSync('tests/fixtures/club-advisor.json','utf8'));
const plan=E.analyse(capture.inputs,capture.snapshot.players,{}),surplus=new Set(plan.sales.filter(s=>s.sell).map(s=>s.player.id));
assert(surplus.size>0);
for(const n of plan.needs)for(const a of n.prospects){
 assert(!surplus.has(a.player.id),'do not invest in a player the club plan recommends selling');
 if(a.kind==='promotion')assert.equal(a.code,R.promotion(a.player,R.current(a.player,capture.inputs.path)).code);
}
console.log('PASS: gap promotions follow the same default/saved development plan; surplus players are excluded from development investments.');
