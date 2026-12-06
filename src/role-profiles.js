/* Mechanic-based development priorities. Weights are advisory, not win probabilities. */
'use strict';
const RoleProfiles=(()=>{
 const S={cannon:'skill_cannon_kick',feint:'skill_avoid_trick',tackle:'skill_roll_up',long:'skill_far_pass',layoff:'skill_pass_forward',head:'skill_head_play',strong:'skill_strong_gk',out:'skill_out_gk',intercept:'skill_intercept',nutmeg:'skill_kick_forward',olympic:'skill_corner_maple',reaction:'skill_reaction',throw:'skill_throw_in'};
 const definitions=[
  ['keeper','Shot stopper',['G','GK'],[0,10,65,25],['strong','out','reaction'],'Defence contests ordinary shots. Strong Goalkeeper answers Cannon Shot; Playing Out covers crosses and Olympic Kick.','Prioritize the counter used by the opponent’s actual scorer; keep aerial Control.'],
  ['aerial-keeper','Aerial goalkeeper',['G','GK'],[0,10,50,40],['out','strong','reaction'],'Control and Playing Out support aerial protection while Defence retains ordinary shot coverage.','Best against crossing and headed attacks; do not sacrifice ordinary shot stopping.'],
  ['ball-winner','Ball-winning defender',['D','DF','CD','SW'],[0,15,68,17],['tackle','reaction','head'],'Defence supports tackles, blocks and class reactions. Slide Tackle offers a separate skill route to recover possession.','CD automatic tackles still use Defence; Slide Tackle does not strengthen that passive.'],
  ['outlet','Defensive distributor',['D','DF','CD','SW','LD','RD','DM'],[0,35,50,15],['layoff','long','reaction'],'Retain defensive coverage and turn recovered possession into a safe delivery.','A provider needs a reachable teammate; skill-based passes do not replace every ordinary pass.'],
  ['flank-cover','Flank cover',['LD','RD'],[0,25,55,20],['tackle','reaction','layoff'],'Defend the wing approach and use flank mobility to recover or release possession.','Preserve cover behind the first challenge; neighbouring skill suppression depends on placement.'],
  ['screen','Passing-lane screen',['DM','DF','SW'],[0,25,60,15],['intercept','reaction','tackle'],'Cover delivery routes before the finisher receives. Interception counters Long Pass; Layoff routes need delivery and receiver coverage.','DM receives a class Interception bonus; ordinary interception still depends on Defence and geometry.'],
  ['playmaker','Deep playmaker',['M','MF','CM','DM'],[0,55,20,25],['layoff','long','tackle'],'Supply finishers while retaining a useful ordinary passing game and a recovery option.','CM Passing and free Pressing support distribution; keep the provider connected to the attack.'],
  ['midfield-winner','Ball-winning midfielder',['M','MF','CM','DM'],[0,30,50,20],['tackle','intercept','layoff'],'Win midfield possession and deliver it safely rather than committing another attacker.','Interception counters Long Pass, not a universal substitute for Defence.'],
  ['wide-creator','Wide creator',['LM','RM','LF','RF'],[0,50,12,38],['layoff','long','olympic'],'Passing supplies ordinary crosses; Control protects the carrier and flank access.','Pair with an aerial receiver. Long Pass is an alternative delivery, not a bonus to crossing.'],
  ['flank-carrier','Flank carrier',['LM','RM','LF','RF'],[0,25,5,45],['feint','nutmeg','layoff'],'Carry the ball into useful receiving or finishing squares, then retain a delivery option.','Rainbow Feint uses skill potential; Control remains important after landing and for Break In.'],
  ['creator','Attacking creator',['AM','M','MF'],[0,50,5,25],['layoff','long','feint'],'Exploit AM passing advantages and supply a specialist while protecting possession.','False Kick and AM pass interception effects are class abilities, not learnable talents.'],
  ['shooter','Ordinary-shot scorer',['AM','F','FW','CF','LF','RF'],[68,0,2,30],['feint','nutmeg','head'],'Accuracy is the primary ordinary finishing attribute; Control supports access and possession.','AM receives reduced distance penalties. Skill moves provide access but do not replace Accuracy on ordinary shots.'],
  ['aerial-target','Aerial target',['CF','F','FW'],[0,0,5,60],['head','feint','nutmeg'],'Head play and Control support aerial receiving and finishing.','Requires a teammate who can reach crossing range with foot possession and an action left. CF adds a Head play level.'],
  ['cannon','Cannon finisher',['AM','F','FW','CF','LF','RF'],[0,0,5,70],['cannon','feint','nutmeg'],'Cannon Shot uses independent skill potential. Emphasize possession and legal shooting access. Backup Accuracy must earn its points against likely opponents.','Pair with a Layoff Pass provider. A clear straight or diagonal line and range are necessary; Strong Goalkeeper counters the finish.'],
  ['inside','Inside forward',['F','FW','LF','RF'],[45,0,5,50],['nutmeg','feint','cannon'],'Control supports Break In and retention; Accuracy supports the final ordinary shot.','Wing forwards have special movement and Break In access. Reaction and Strong Goalkeeper can change the preferred route.'],
  ['general','Developing generalist',['?'],[25,25,25,25],['layoff','tackle','long'],'Choose an earned class before committing to a specialist skill package.','Use the specialization tree to unlock the first class and talent slot.']
 ];
 const profiles=definitions.map(([id,name,classes,weights,order,why,tradeoff])=>({id,name,classes,weights,backupShot:['flank-carrier','creator','aerial-target','cannon'].includes(id),skills:order.map(k=>({id:S[k],target:3,why:FTAGRules.skillHelp[S[k]]})),why,tradeoff}));
 function forPlayer(p){const c=FTAGRules.classList(p);return profiles.filter(r=>r.classes.some(x=>c.includes(x)));}
 function choose(p,id){const list=forPlayer(p);return list.find(r=>r.id===id)||[...list].sort((a,b)=>roleFit(p,b)-roleFit(p,a))[0]||profiles.find(r=>r.id==='general');}
 const learnedLevel=(p,id)=>Math.max(0,...(p.skills||[]).filter(s=>s.id===id).map(s=>s.level||0));
 const canLearn=(p,id)=>learnedLevel(p,id)>0||(p.skill_plan||[]).some(s=>s.id===id);
 // Assess the marginal *next* level against known counters. A usable skill
 // attempt still needs access, delivery and a successful native contest.
 function skillImpact(p,id,level,context=opponentContext){
  const clubs=context?.opponents||[],attack={[S.cannon]:S.strong,[S.feint]:S.reaction,[S.olympic]:S.out};
  const defence={[S.strong]:S.cannon,[S.reaction]:S.feint,[S.out]:S.olympic,[S.intercept]:S.long};
  const bonus=id===S.head&&FTAGRules.classList(p).includes('CF')?1:id===S.intercept&&FTAGRules.classList(p).includes('DM')?1:0;
  let useful=0,breakthroughs=0,threats=0,assessed=0;
  for(const club of clubs){
   if(attack[id]){
    const keepers=club.players.filter(q=>FTAGRules.classInfo(q).category==='G');if(!keepers.length)continue;
    assessed++;const counter=Math.max(...keepers.map(q=>learnedLevel(q,attack[id])));
    if(level+bonus>counter){useful++;if(level-1+bonus<=counter)breakthroughs++;}
   }else if(defence[id]){
    const threat=Math.max(0,...club.players.filter(q=>FTAGRules.classInfo(q).category!=='G').map(q=>learnedLevel(q,defence[id])));
    if(!threat)continue;assessed++;threats++;
    if(level-1+bonus<threat)useful++;
    if(level-1+bonus<threat&&level+bonus>=threat)breakthroughs++;
   }
  }
  const multiplier=assessed?Math.max(.35,(.4+useful/assessed*.8+breakthroughs/assessed*2)):1;
  const reason=!assessed?'':attack[id]?`Adds an uncancelled nominal attempt against ${useful}/${assessed} assessed goalkeeper options${breakthroughs?`; opens the route against ${breakthroughs}`:''}. Positioning and rolls still decide the play.`:
   `${useful?`Reduces an opposing skill’s nominal attempts against ${useful}/${threats} relevant opponents`:'Existing counter levels already cover the assessed threats'}${breakthroughs?`; reaches the matching counter level against ${breakthroughs}`:''}. Delivery denial and placement still matter.`;
  return {multiplier,reason,useful,breakthroughs,assessed};
 }
 function roleFit(p,r,squad=opponentContext?.squad||[]){
  const core=r.skills[0].id,freeHead=core===S.head&&FTAGRules.classInfo(p).tier===2&&FTAGRules.classList(p).includes('CF');
  const defining=['cannon','aerial-target'].includes(r.id);
  const available=canLearn(p,core)||freeHead;
  const partnership=partners(p,core,squad),next=Math.min(3,learnedLevel(p,core)+1);
  const ceiling=skillImpact(p,core,3);
  const blockedCeiling=defining&&ceiling.assessed>0&&ceiling.useful===0;
  return fit(p,r)+(available?4:defining?-20:0)+(partnership.ready?3:partnership.need?-2:0)
   +skillImpact(p,core,next).multiplier*2-(blockedCeiling?8:0);
 }
 function fit(p,r){return r.skills.reduce((n,s,i)=>n+(p.skills||[]).filter(x=>x.id===s.id).reduce((v,x)=>v+(x.level+(x.progress?0.5:0))*(3-i),0),0);}
 function cap(p,i){return p.skill_caps?.[i]??(FTAGRules.classInfo(p).tier===0?0:FTAGRules.classInfo(p).tier===1?(i===0?1:0):Math.min(3,(p.skills?.[i]?.level||0)+(p.skills?.[i]?.progress?1:0)));}
 // Conservative backup-shot policy: at least 25% independent-roll reference
 // support against half the pool, while retaining 90% of weighted core stats.
 // These are explicit investment preferences, not measured match win gains.
 let opponentContext=null;const attributeCache=new Map();
 const shootingPolicy=Object.freeze({referenceShare:.25,opponentCoverage:.5,maxCoreLoss:.10,distance:2});
 function setOpponentContext(data,players=[]){opponentContext=data?{...data,squad:players,playerIds:new Set(players.map(p=>p.id))}:null;attributeCache.clear();}
 function rollBounds(potential,mode,gift=0){
  const fraction=mode===1?.3:mode===3?[0,.1,.2,.3,.4,.6][gift]:0;
  if(fraction==null)return null;
  const low=Math.min(potential,Math.max(1,Math.floor(Math.fround(Math.fround(potential*Math.fround(fraction))+.5))));
  return [low,potential>low?potential-1:low];
 }
 // Fraction of independent integer roll pairs won, not a balanced-RNG forecast.
 function duelShare(a,d){
  const lo=Math.max(a[0],d[0]),hi=Math.min(a[1],d[1]-1),n=Math.max(0,hi-lo+1);
  const partial=n?((lo-d[0]+1)+(hi-d[0]+1))*n/2:0;
  const certain=Math.max(0,a[1]-Math.max(a[0],d[1])+1)*(d[1]-d[0]+1);
  return (partial+certain)/((a[1]-a[0]+1)*(d[1]-d[0]+1));
 }
 const nativeRound=n=>Math.floor(Math.fround(Math.fround(n)+.5));
 function shotPotential(accuracy,am=false){const rate=am?Math.fround(1-Math.fround(Math.fround(1-Math.fround(.8))*.5)):Math.fround(.8);return Math.max(1,nativeRound(Math.fround(Math.fround(Math.fround(accuracy/100)*100)*rate)));}
 function keeperPotential(p){return Number.isInteger(p.precision_goalkeeper_potential)&&p.precision_goalkeeper_potential>0?p.precision_goalkeeper_potential:null;}
 function specialistAllocation(total,r,accuracy){
  const w=[0,...r.weights.slice(1)];
  const remaining=total-accuracy+1;
  if(remaining>4+299*w.filter(x=>x>0).length)for(let i=1;i<4;i++)if(!w[i])w[i]=1e-6;
  const result=FTAGRules.allocate(remaining,w);result[0]=accuracy;return result;
 }
 function shotAdvice(p,r,context=opponentContext){
  const total=FTAGRules.budget(p.level);
  if(!r.backupShot)return {allocation:FTAGRules.allocate(total,r.weights),managed:false};
  const minimum=Math.max(1,total-900),primary=specialistAllocation(total,r,minimum);
  const result={allocation:primary,primary,managed:true,status:'unassessed',opponents:0};
  if(!context?.rng_settings||!context.opponents?.length||(context.playerIds&&!context.playerIds.has(p.id)))return result;
  const mode=context.rng_settings.low_random,gift=p.giftedness;
  if(![0,1,2,3].includes(mode)||(mode===3&&(!Number.isInteger(gift)||gift<0||gift>5)))return result;
  const am=FTAGRules.classInfo(p).tier===2&&FTAGRules.classList(p).includes('AM');
  const defenders=[];
  for(const club of context.opponents){
   const keepers=club.players.filter(q=>FTAGRules.classInfo(q).category==='G');
   if(!keepers.length)return {...result,status:'unknown-keeper'};
   // Stress test the strongest keeper option, including reserve keepers.
   if(keepers.some(q=>keeperPotential(q)==null||(mode===3&&(!Number.isInteger(q.giftedness)||q.giftedness<0||q.giftedness>5))))return result;
   const ranges=keepers.map(q=>rollBounds(keeperPotential(q),mode,q.giftedness??0));
   if(ranges.some(x=>!x))return result;
   defenders.push(ranges);
  }
  const share=acc=>{const a=rollBounds(shotPotential(acc,am),mode,gift??0);return defenders.map(ranges=>Math.min(...ranges.map(d=>duelShare(a,d))));};
  const qualifies=acc=>share(acc).filter(x=>x+1e-12>=shootingPolicy.referenceShare).length;
  const count=defenders.length,needed=Math.ceil(count*shootingPolicy.opponentCoverage),max=Math.min(300,total-3);
  result.opponents=count;
  if(qualifies(max)<needed)return {...result,status:'unreachable'};
  let lo=minimum,hi=max;while(lo<hi){const mid=(lo+hi)>>1;if(qualifies(mid)>=needed)hi=mid;else lo=mid+1;}
  const candidate=specialistAllocation(total,r,lo),weight=r.weights.slice(1).reduce((a,b)=>a+b,0);
  const coreLoss=r.weights.slice(1).reduce((sum,w,i)=>sum+w*Math.max(0,primary[i+1]-candidate[i+1])/primary[i+1],0)/weight;
  const accepted=coreLoss<=shootingPolicy.maxCoreLoss+1e-12;
  return {...result,allocation:accepted?candidate:primary,status:accepted?'backup':'too-expensive',target:lo,qualified:qualifies(lo),coreLoss,
   tradeoff:primary.map((v,i)=>i?Math.max(0,v-candidate[i]):0)};
 }
 // Only optional delivery on a forward carrier is screened. Passing remains
 // a defining attribute for creators, crossing providers and midfield roles.
 function attributeAdvice(p,r,context=opponentContext){
  if(r.id!=='flank-carrier'||FTAGRules.classInfo(p).category!=='F')return shotAdvice(p,r,context);
  const weights=[0,0,...r.weights.slice(2)],specialist={...r,weights};
  const shot=shotAdvice(p,specialist,context),total=FTAGRules.budget(p.level),primary=shot.primary;
  const passing={status:'unassessed',opponents:0};
  const result={...shot,passing};
  const mode=context?.rng_settings?.low_random,gift=p.giftedness;
  if(!context?.opponents?.length||![0,1,2,3].includes(mode)||(context.playerIds&&!context.playerIds.has(p.id))||(mode===3&&(!Number.isInteger(gift)||gift<0||gift>5)))return result;
  const defenders=[];
  for(const club of context.opponents){
   const field=club.players.filter(q=>FTAGRules.classInfo(q).category!=='G');
   if(!field.length||field.some(q=>!Number.isInteger(q.ordinary_interception_potential)||q.ordinary_interception_potential<1||(mode===3&&(!Number.isInteger(q.giftedness)||q.giftedness<0||q.giftedness>5))))return result;
   defenders.push(field.map(q=>rollBounds(q.ordinary_interception_potential,mode,q.giftedness??0)));
  }
  const qualifies=pas=>{const a=rollBounds(Math.max(1,nativeRound(Math.fround(Math.fround(pas/100)*100))),mode,gift??0);return defenders.filter(ds=>Math.min(...ds.map(d=>duelShare(a,d)))+1e-12>=shootingPolicy.referenceShare).length;};
  const max=Math.min(300,total-3),needed=Math.ceil(defenders.length*shootingPolicy.opponentCoverage);
  passing.opponents=defenders.length;
  if(qualifies(max)<needed){passing.status='unreachable';return result;}
  let lo=1,hi=max;while(lo<hi){const mid=(lo+hi)>>1;if(qualifies(mid)>=needed)hi=mid;else lo=mid+1;}
  passing.target=lo;passing.qualified=qualifies(lo);
  const loss=a=>weights.reduce((sum,w,i)=>sum+w*Math.max(0,primary[i]-a[i])/primary[i],0)/weights.reduce((a,b)=>a+b);
  const options=[{allocation:primary,shot:false,pass:false,loss:0,count:0}];
  for(const useShot of [false,true])for(const usePass of [false,true]){
   if(!useShot&&!usePass||useShot&&!shot.target)continue;
   const acc=useShot?shot.target:1,pas=usePass?lo:1,remaining=total-(acc-1)-(pas-1);
   if(remaining<4)continue;
   const allocation=FTAGRules.allocate(remaining,weights);allocation[0]=acc;allocation[1]=pas;
   const cost=loss(allocation);
   if(cost<=shootingPolicy.maxCoreLoss+1e-12)options.push({allocation,shot:useShot,pass:usePass,loss:cost,count:Number(useShot)+Number(usePass)});
  }
  // Four bounded alternatives; prefer two useful routes, then the cheaper one.
  options.sort((a,b)=>b.count-a.count||a.loss-b.loss);const best=options[0];
  passing.status=best.pass?'backup':'too-expensive';
  return {...result,allocation:best.allocation,coreLoss:best.loss,status:best.shot?'backup':shot.target?'too-expensive':shot.status,
   tradeoff:primary.map((v,i)=>i?Math.max(0,v-best.allocation[i]):0)};
 }
 function allocationAdvice(p,r){
  const key=JSON.stringify([p.id,p.level,p.class,p.class2,p.class_star,p.secondary_classes,p.giftedness,r.id]);
  if(!attributeCache.has(key))attributeCache.set(key,attributeAdvice(p,r));return attributeCache.get(key);
 }
 function allocation(p,r){return allocationAdvice(p,r).allocation.slice();}
 // Tier-1 paths mirror player_rules::class_choices. Tier-1 recommendations are
 // always filtered through the actual backend choices supplied by this save.
 const promotionPaths={G:['GK'],D:['DF','SW','LD','CD','RD','DM'],M:['MF','DM','LM','CM','RM','AM'],F:['FW','LF','CF','RF']};
 const promotionPreferences={keeper:['GK'],'aerial-keeper':['GK'],'ball-winner':['CD','DF','SW'],outlet:['DF','DM','CD','LD','RD','SW'],
  'flank-cover':['LD','RD'],screen:['DM','SW','DF'],playmaker:['CM','MF','DM'],'midfield-winner':['DM','CM','MF'],
  'wide-creator':['LM','RM','LF','RF'],'flank-carrier':['LM','RM','LF','RF'],creator:['AM','CM','MF'],
  shooter:['AM','FW','CF','LF','RF'],'aerial-target':['CF','FW'],cannon:['FW','AM','CF','LF','RF'],inside:['LF','RF','FW']};
 const positionCodes=['GK','SW','CD','LD','RD','DM','CM','AM','LM','RM','CF','LF','RF'];
 function promotion(p,r){
  const info=FTAGRules.classInfo(p),family=info.category,paths=promotionPaths[family];
  if(info.tier>=2||!paths||!p.progression)return null;
  const basic=info.tier===0,choices=p.progression.class_choices||[];
  if(basic&&!choices.includes(family))return null;
  const allowed=basic?paths:paths.filter(c=>choices.includes(c));
  if(!allowed.length)return null;
  const has=id=>(p.skills||[]).some(s=>s.id===id&&s.level>0)||(p.skill_plan||[]).some(s=>s.id===id);
  const jobScore=job=>job.skills.reduce((n,s,i)=>n+(has(s.id)?(3-i):0),0)+fit(p,job)*2;
  // Before a class is earned, infer a future job from this family's native draw.
  // Never redirect an untrained player to another family using a stale draw.
  let jobs=r&&r.id!=='general'?[r]:profiles.filter(job=>job.id!=='general'&&job.classes.some(c=>allowed.includes(c)));
  if(!r||r.id==='general')jobs=jobs.filter(job=>job.id!=='cannon'||has(S.cannon)).filter(job=>job.id!=='aerial-target'||has(S.head)||allowed.includes('CF'));
  if(!jobs.length)return null;
  const options=jobs.flatMap(job=>allowed.filter(code=>job.classes.includes(code)).map(code=>{
   const preferences=promotionPreferences[job.id]||[],index=preferences.indexOf(code);
   // Left/right variants have identical mechanics; recorded positional XP breaks ties.
   const paired=({RD:'LD',RM:'LM',RF:'LF'})[code]||code,position=positionCodes.indexOf(code);
   const rank=preferences.indexOf(paired)>=0?preferences.indexOf(paired):index;
   const xp=position>=0?Math.max(0,p.specialization?.[position]||0):0;
   const bonus=code==='CF'&&has(S.head)?skillImpact({...p,class_star:2,class2:FTAGRules.classCodes.indexOf('CF')},S.head,Math.min(3,learnedLevel(p,S.head)+1)).multiplier*2:
    code==='DM'&&has(S.intercept)?skillImpact({...p,class_star:2,class2:FTAGRules.classCodes.indexOf('DM')},S.intercept,Math.min(3,learnedLevel(p,S.intercept)+1)).multiplier*2:0;
   return {code,profile:job,xp,score:jobScore(job)*10+(rank>=0?8-rank:0)+bonus};
  })).sort((a,b)=>b.score-a.score||b.xp-a.xp||allowed.indexOf(a.code)-allowed.indexOf(b.code));
  const best=options[0];if(!best)return null;
  const core=best.profile.skills[0],known=(p.skills||[]).find(s=>s.id===core.id&&s.level>0),draw=(p.skill_plan||[]).find(s=>s.id===core.id);
  return {...best,basic,nextCode:basic?family:best.code,
   reason:FTAGRules.classHelp[best.code]+(best.code==='CF'?' The class adds a Head play level, freeing training time for a complementary skill.':best.code==='DM'?' The class adds an Interception level; use its defensive position to cover Long Pass routes.':''),
   core:core.id,coreLearned:!!known,coreDrawn:!!draw,classBonus:best.code==='CF'&&core.id===S.head,
   alternatives:[...new Set(options.filter(x=>x.code!==best.code).map(x=>x.code))].slice(0,2)};
 }
 function trainingDays(p,id,level){
  const plan=p.skill_plan||[],index=plan.findIndex(s=>s.id===id),rank=p.development?.talent_tier??0;
  if(index<0||index>2||!Number.isFinite(plan[index].months)||!Number.isInteger(rank)||rank<0||rank>2||!Number.isInteger(p.giftedness)||p.giftedness<0||p.giftedness>5)return null;
  const rule=RoleTrainingData[index];let months=plan[index].months;
  if(level>0)months+=rule.upgrade*level+rule['g'+p.giftedness];
  const f=Math.fround;months=Math.ceil(f(f(months)*f(1+f([0,-.3,-.7][rank]))));
  return Math.round(f(f(365/12)*months));
 }
 function recommend(p,r,squad=[]){
  const learned=p.skills||[],active=learned.find(s=>s.progress),candidates=[],blocked=[];
  for(const [priority,target] of r.skills.entries()){
   const known=learned.findIndex(s=>s.id===target.id),entry=known>=0?learned[known]:null;
   if(entry?.level>=target.target)continue;
   const slot=known>=0?known:learned.findIndex((s,i)=>!s.id&&cap(p,i)>0);
   const drawn=(p.skill_plan||[]).some(s=>s.id===target.id);
   if(!drawn||slot<0||cap(p,slot)<=(entry?.level||0)){blocked.push({id:target.id,reason:!drawn?'Not in this player’s native draw':slot<0?'No unlocked empty slot':'Next level locked by the specialization tree'});continue;}
   const level=entry?.level||0,days=trainingDays(p,target.id,level);
   // Primary first levels establish the role; later upgrades compete by time.
   const roleValue=(priority===0?12:priority===1?8:5)*(level===0?1.6:1)/(level+1);
   const partnership=partners(p,target.id,squad);
   const impact=skillImpact(p,target.id,level+1);
   const requiredPartner=partnership.need&&!partnership.ready;
   // A counter breakthrough competes with upgrades to an already usable route.
   // Do not favor a cheap skill that cannot yet be supplied by this squad.
   const value=roleValue*impact.multiplier*(partnership.ready?1.25:requiredPartner ? .65 : 1)/Math.sqrt(Math.max(1,days??180));
   candidates.push({id:target.id,slot,level:level+1,days,value,priority,why:target.why,partnership,impact,
    reason:[impact.reason,requiredPartner?partnership.text:'',days!=null?`About ${days} training days; compared with the other available courses.`:'Training time is unknown until preview.'].filter(Boolean).join(' ')});
  }
  candidates.sort((a,b)=>b.value-a.value||a.priority-b.priority||a.slot-b.slot);
  // Do not spend the last empty slot on support before the defining skill.
  const core=r.skills[0],emptySlots=learned.filter((s,i)=>!s.id&&cap(p,i)>0).length;
  const firstCore=candidates.find(c=>c.id===core.id&&c.level===1);
  if(emptySlots===1&&firstCore&&!learned.some(s=>s.id===core.id)){
   candidates.splice(candidates.indexOf(firstCore),1);candidates.unshift(firstCore);
  }
  const required=r.id==='cannon'?S.cannon:r.id==='aerial-target'&&!FTAGRules.classList(p).includes('CF')?S.head:null;
  const requiredMissing=required&&!learned.some(s=>s.id===required)&&!(p.skill_plan||[]).some(s=>s.id===required)?required:null;
  return {profile:r,active,requiredMissing,next:active||requiredMissing?null:candidates[0]||null,candidates,blocked,
   complete:!active&&!candidates.length&&learned.some(s=>s.id===core.id&&s.level>=core.target)
    &&learned.filter(s=>r.skills.some(t=>t.id===s.id)).every(s=>s.level>=r.skills.find(t=>t.id===s.id).target),
   connections:r.skills.map(s=>partners(p,s.id,squad)).filter(x=>x.text)};
 }
 function partners(p,skill,squad){
  const others=squad.filter(x=>x.id!==p.id&&!x.health?.injured&&(x.energy==null||x.energy>0)),has=(x,id)=>(x.skills||[]).some(s=>s.id===id&&s.level>0);
  let candidates=[],need='',text='';
  if(skill===S.cannon){candidates=others.filter(x=>has(x,S.layoff));need='Layoff Pass provider';}
  if(skill===S.head&&FTAGRules.classList(p).some(c=>['CF','F','FW'].includes(c))){candidates=others.filter(x=>FTAGRules.classList(x).some(c=>['LM','RM','LF','RF','CM','MF','AM','M'].includes(c))&&x.attributes?.[1]>=x.attributes?.[0]);need='crossing provider';}
  if(skill===S.layoff){candidates=others.filter(x=>has(x,S.cannon)||has(x,S.nutmeg));need='Cannon Shot or Nutmeg receiver';}
  if(need)text=candidates.length?'Potential '+need+': '+candidates.map(x=>x.name).join(', ')+'. Check formation and delivery access.':'Squad gap: add a '+need+' before relying on this combination.';
  return {ready:candidates.length>0,need,text,players:candidates.map(x=>x.id)};
 }
 const storage='touchline.roleProfiles.v1';
 function selected(p,path){try{return JSON.parse(localStorage.getItem(storage)||'{}')[AllocationProfiles.key(p,path)];}catch{return null;}}
 // The allocation preference is authoritative for all entry points. Older
 // named presets resolve to their nearest compatible development role.
 const legacyRoles={keeper:'keeper',aerialKeeper:'aerial-keeper',defender:'ball-winner',outlet:'outlet',midfielder:'playmaker',ballWinner:'midfield-winner',winger:'flank-carrier',crosser:'wide-creator',creator:'creator',scorer:'shooter',distance:'shooter',finisher:'shooter',defensiveForward:'shooter',aerial:'aerial-target',inside:'inside'};
 function current(p,path){
  const id=AllocationProfiles.get(p,path);
  return choose(p,id.startsWith('role:')?id.slice(5):legacyRoles[id]||(id==='adaptive'?selected(p,path):null));
 }
 function presets(p){return forPlayer(p).map(r=>({id:'role:'+r.id,name:r.name,w:allocation(p,r).map(v=>v-1),why:r.why+' '+r.tradeoff}));}
 function preset(p,path){const r=current(p,path);return presets(p).find(x=>x.id==='role:'+r.id);}
 function save(p,path,id){if(!forPlayer(p).some(r=>r.id===id))throw Error('Choose a profile compatible with this player’s class.');let data;try{data=JSON.parse(localStorage.getItem(storage)||'{}');if(!data||Array.isArray(data)||typeof data!=='object')data={};}catch{data={};}AllocationProfiles.set(p,path,'role:'+id);data[AllocationProfiles.key(p,path)]=id;localStorage.setItem(storage,JSON.stringify(data));}
 return {profiles,forPlayer,choose,fit,roleFit,skillImpact,cap,allocation,allocationAdvice,attributeAdvice,setOpponentContext,shootingPolicy,rollBounds,duelShare,shotPotential,keeperPotential,promotion,trainingDays,recommend,partners,selected,current,presets,preset,save};
})();
// Make these same weights available to the existing player and squad allocator.
const roleBasePresets=FTAGRules.presets;
FTAGRules.presets=p=>[...roleBasePresets(p),...RoleProfiles.presets(p)];
if(typeof module!=='undefined'&&module.exports)module.exports=RoleProfiles;
