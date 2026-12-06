const assert=require('node:assert/strict'),fs=require('node:fs');
global.FTAGRules=require('../src/rules.js');
global.AllocationProfiles={key:p=>String(p.id)};
const R=require('../src/role-profiles.js');
const make=(code='FW',level=40)=>({id:1,class:FTAGRules.classCodes.indexOf(code),class2:FTAGRules.classCodes.indexOf(code),class_star:2,secondary_classes:[],level,giftedness:3});
const role=id=>R.profiles.find(r=>r.id===id),p=make();
const club=(id,potential,giftedness=3)=>({id,name:'Club '+id,players:[{...make('GK'),giftedness,precision_goalkeeper_potential:potential}]});
const context=(mode,...potentials)=>({rng_settings:{low_random:mode},opponents:potentials.map((n,i)=>club(i,n))});
function brute(a,d){let wins=0;for(let x=a[0];x<=a[1];x++)for(let y=d[0];y<=d[1];y++)wins+=x>=y;return wins/((a[1]-a[0]+1)*(d[1]-d[0]+1));}
for(let al=1;al<=5;al++)for(let ah=al;ah<=9;ah++)for(let dl=1;dl<=5;dl++)for(let dh=dl;dh<=9;dh++)assert(Math.abs(R.duelShare([al,ah],[dl,dh])-brute([al,ah],[dl,dh]))<1e-12);
assert.equal(R.duelShare(R.rollBounds(20,1),R.rollBounds(100,1)),0,'reduced RNG can make a weak shot impossible');
assert(R.duelShare(R.rollBounds(20,0),R.rollBounds(100,0))>0,'normal RNG still permits a weak shot');
for(const id of ['cannon','aerial-target','creator','flank-carrier']){
 const r=role(id);assert.equal(r.weights[0],0);
 const before=JSON.stringify(p),a=R.attributeAdvice(p,r,context(0,10,10,10));
 assert.equal(a.status,'backup');assert(a.allocation[0]>1);assert(a.coreLoss<=R.shootingPolicy.maxCoreLoss);
 const at=R.rollBounds(R.shotPotential(a.target,false),0,3),below=R.rollBounds(R.shotPotential(a.target-1,false),0,3);
 assert(R.duelShare(at,R.rollBounds(10,0,3))>=.25);assert(R.duelShare(below,R.rollBounds(10,0,3))<.25,'integer target is minimal');
 const hard=R.attributeAdvice(p,r,context(1,250,250,250));assert.equal(hard.allocation[0],1);assert(['too-expensive','unreachable'].includes(hard.status));
 assert.equal(JSON.stringify(p),before,'advice cannot edit the player');
 for(const level of [1,10,40,100]){const q={...p,level};const x=R.attributeAdvice(q,r,context(3,70,90,120));assert.equal(x.allocation.reduce((a,b)=>a+b),FTAGRules.budget(level));assert(x.allocation.every(n=>n>=1&&n<=300));}
}
const am=R.attributeAdvice(make('AM'),role('creator'),context(0,10,10));
const field=R.attributeAdvice(p,role('creator'),context(0,10,10));assert(am.target<=field.target,'AM distance advantage reduces the reference threshold');
assert.equal(R.attributeAdvice(p,role('cannon'),null).allocation[0],1,'missing pool does not spend speculative fallback points');
assert.equal(R.attributeAdvice(p,role('cannon'),{rng_settings:{low_random:0},opponents:[{players:[]}]}).status,'unknown-keeper');
assert.equal(R.attributeAdvice(p,role('cannon'),{opponents:[club(1,10)]}).status,'unassessed','unknown RNG settings are not guessed');
const reserve=context(0,10);reserve.opponents[0].players.push({...make('GK'),giftedness:3,precision_goalkeeper_potential:250});
assert.equal(R.attributeAdvice(p,role('cannon'),reserve).allocation[0],1,'reserve goalkeeper cannot be ignored to justify backup investment');
R.setOpponentContext(context(0,10,10),[p]);
for(const r of R.forPlayer(p)){const preset=FTAGRules.presets(p).find(x=>x.id==='role:'+r.id);assert.deepEqual(FTAGRules.allocate(FTAGRules.budget(p.level),preset.w),R.allocation(p,r),'player and squad allocation agree with advice');}
R.setOpponentContext(context(1,250),[p]);assert.equal(R.allocation(p,role('cannon'))[0],1,'pool refresh invalidates cached target');
R.setOpponentContext(null);assert.equal(R.allocation(p,role('cannon'))[0],1);
const forward=make('LF'),carrier=role('flank-carrier');
const passContext=(mode,defence,keeper=10)=>{const c=context(mode,keeper);c.opponents[0].players.push({...make('CD'),ordinary_interception_potential:defence});return c;};
for(const mode of [0,1,3])for(const defence of [1,10,30,100,250])for(const level of [1,10,40,100]){
 const q={...forward,level},a=R.attributeAdvice(q,carrier,passContext(mode,defence));
 assert.equal(a.allocation.reduce((x,y)=>x+y),FTAGRules.budget(level));
 assert(a.allocation.every(n=>n>=1&&n<=300));
 const loss=[2,3].reduce((s,i)=>s+carrier.weights[i]*Math.max(0,a.primary[i]-a.allocation[i])/a.primary[i],0)/(carrier.weights[2]+carrier.weights[3]);
 assert(loss<=.10+1e-12,'shooting and passing share one core-stat cost limit');
 if(a.passing.status!=='backup')assert.equal(a.allocation[1],1);
}
const cheapPass=R.attributeAdvice(forward,carrier,passContext(0,10));
assert.equal(cheapPass.passing.status,'backup');assert(cheapPass.allocation[1]>1);
assert.equal(R.attributeAdvice(forward,carrier,passContext(1,250)).allocation[1],1,'expensive fallback Passing is rejected');
assert.equal(R.attributeAdvice(forward,carrier,null).allocation[1],1,'no speculative Passing without opponent assessment');
assert(R.attributeAdvice(make('LM'),carrier,null).allocation[1]>1,'midfield carrier retains distribution emphasis');
assert(R.attributeAdvice(forward,role('wide-creator'),null).allocation[1]>1,'crossing provider keeps its core Passing');
R.setOpponentContext(passContext(0,10),[forward]);
const forwardPreset=FTAGRules.presets(forward).find(x=>x.id==='role:flank-carrier');
assert.deepEqual(FTAGRules.allocate(FTAGRules.budget(forward.level),forwardPreset.w),R.allocation(forward,carrier));
R.setOpponentContext(null);
if(process.argv[2]){
 const native=JSON.parse(fs.readFileSync(process.argv[2],'utf8'));
 for(const [accuracy,am,mode,gift,potential,lo,hi] of native.shots){assert.equal(R.shotPotential(accuracy,am),potential);assert.deepEqual(R.rollBounds(potential,mode,gift),[lo,hi]);}
 console.log('Native kernel agreement:',native.shots.length,'shot/roll cases;',native.keepers.length,'goalkeeper reference cases.');
}
console.log('PASS: minimal useful Accuracy targets, hard RNG floors, opportunity cost, reserve keepers, missing-data handling, exact budgets and shared allocator consistency.');
