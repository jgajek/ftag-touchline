'use strict';
// Marginal roster value and a two-currency spending plan. No game/save writes.
const ClubAdvisor=(()=>{
 const K={cannon:'skill_cannon_kick',rainbow:'skill_avoid_trick',head:'skill_head_play',layoff:'skill_pass_forward',long:'skill_far_pass',strong:'skill_strong_gk',reaction:'skill_reaction',out:'skill_out_gk',intercept:'skill_intercept',olympic:'skill_corner_maple',tackle:'skill_roll_up',nutmeg:'skill_kick_forward',throw:'skill_throw_in',throwOld:'skill_throw_in_old'};
 let stats=new WeakMap(),opponentStats=new WeakMap();
 function facts(p){let f=stats.get(p);if(!f){const earned=FTAGRules.classInfo(p).tier>0;f={classes:earned?FTAGRules.classList(p):[],skills:{}};for(const [k,id]of Object.entries(K))f.skills[k]=Math.max(0,...(p.skills||[]).filter(s=>s.id===id).map(s=>s.level||0));stats.set(p,f);}return f;}
 const learned=(p,k)=>facts(p).skills[k]||0;
 const category=p=>p.class===0?'G':[1,4,5,6,7].includes(p.class)?'D':[2,8,9,10,11,12].includes(p.class)?'M':'F';
 const attr=(p,i)=>p.attributes?.[i]||0;
 const has=(p,c)=>facts(p).classes.includes(c);
 const rank=(p,k)=>learned(p,k)+(k==='head'&&has(p,'CF')||k==='intercept'&&has(p,'DM')?1:0);
 const best=(ps,fn)=>Math.max(0,...ps.map(fn));
 function quality(p){
  const f=facts(p);if(f.quality)return f.quality;
  const c=category(p),info=FTAGRules.classInfo(p),gift=Number.isInteger(p.giftedness)?p.giftedness:null;
  const position=(c==='G'?attr(p,2)*.85+attr(p,3)*.15:c==='D'?attr(p,2)*.75+attr(p,3)*.25:c==='M'?attr(p,1)*.6+attr(p,3)*.4:Math.max(attr(p,0),attr(p,3)))*.15;
  const level=Math.min(100,Math.max(1,p.level||1))*.2;
  const specialization=info.tier*3+Math.max(0,Math.min(21,p.class_star||0)-2)*.75+Math.max(0,f.classes.length-1)*1.5;
  const keeperSkills=new Set([K.strong,K.reaction,K.out]);
  // Include every learned talent, not just the subset used by route coverage.
  const talents=(p.skills||[]).filter(s=>c==='G'?keeperSkills.has(s.id):!keeperSkills.has(s.id))
   .reduce((n,s)=>n+[0,2,5,9][Math.max(0,Math.min(3,Math.floor(s.level||0)))],0);
  const perks=new Set((p.progression?.nodes||[]).filter(n=>n.learned).map(n=>n.id));
  const experienceRate=FTAGRules.experienceRate(p),developmentTime=Math.min(1,Math.max(0,29-p.age)/10);
  const experienceBonus=perks.has('experience2')?1.7:perks.has('experience1')?1.3:1;
  const development=((experienceRate??.5)*experienceBonus*6+(gift??0)*1.5
   +(perks.has('talent_length2')?3:perks.has('talent_length1')?1:0))*developmentTime;
  // Years before normal retirement eligibility, not a predicted retirement date.
  const longevity=Math.min(12,Math.max(0,34-p.age))*.75;
  const currentAbility=position+level+specialization+talents;
  return f.quality={position,level,specialization,talents,giftedness:gift,experienceRate,development,longevity,currentAbility,total:currentAbility+development+longevity};
 }
 const strength=p=>quality(p).currentAbility;
 function replacementPlan(player,retained){
  const labels={GK:'Universal goalkeeper',DF:'Universal defender',MF:'Universal midfielder',FW:'Universal forward',SW:'Sweeper',CD:'Central defender',LD:'Left defender',RD:'Right defender',DM:'Defensive midfielder',CM:'Central midfielder',LM:'Left midfielder',RM:'Right midfielder',AM:'Attacking midfielder',CF:'Centre forward',LF:'Left forward',RF:'Right forward'};
  const group=category(player),requirements=[{label:({G:'Goalkeeper cover',D:'Defensive cover',M:'Midfield cover',F:'Attacking cover'})[group],weight:1,test:q=>category(q)===group}];
  for(const code of facts(player).classes.filter(code=>labels[code]))requirements.push({label:labels[code],weight:3,test:q=>has(q,code)});
  for(const [key,label]of [['cannon','Cannon Shot'],['rainbow','Rainbow Feint'],['head','Head Play'],['layoff','Layoff Pass'],['long','Long Pass'],['intercept','Interception'],['strong','Strong Goalkeeper'],['reaction','Reaction'],['out','Playing Out'],['olympic','Olympic Kick'],['tackle','Slide Tackle'],['nutmeg','Nutmeg'],['throw','Throwing in'],['throwOld','Legacy Throwing in']]){
   const level=rank(player,key);if(!level)continue;
   requirements.push({label:label+' '+level,weight:1+level,test:q=>rank(q,key)>=level});
  }
  const candidates=retained.filter(q=>q.id!==player.id&&!q.loan&&category(q)===group).map(q=>{
   const covers=requirements.filter(r=>r.test(q)),missing=requirements.filter(r=>!r.test(q));
   const developing=strength(q)<strength(player)*.8,ready=!missing.length&&!developing;
   return {player:q,covers:covers.map(r=>r.label),missing:missing.map(r=>r.label),ready,developing,score:covers.reduce((v,r)=>v+r.weight,0),quality:quality(q).total};
  });
  const order=(a,b)=>Number(b.ready)-Number(a.ready)||b.score-a.score||b.quality-a.quality||a.player.age-b.player.age||a.player.id-b.player.id;
  const current=candidates.filter(q=>q.ready).sort(order).slice(0,2);
  // The same <=28 horizon used by roster succession value. These are named
  // options, not promises of future levels or assumed unlearned talents.
  const longTerm=[],pool=candidates.filter(q=>q.player.age<=28);
  for(let slot=0;slot<2&&pool.length;slot++){
   const missing=requirements.filter(r=>!longTerm.some(q=>r.test(q.player)));
   const added=q=>missing.filter(r=>r.test(q.player)).reduce((v,r)=>v+r.weight,0);
   pool.sort((a,b)=>added(b)-added(a)||order(a,b));longTerm.push(pool.shift());
  }
  const gaps=requirements.filter(r=>!longTerm.some(q=>r.test(q.player))).map(r=>r.label);
  const summary=(current.length?'Current cover: '+current.map(q=>q.player.name).join(', ')+'. ':'Retained cover still needs development. ')
   +(longTerm.length?'Long term: '+longTerm.map(q=>q.player.name).join(', ')+'.':'No owned long-term replacement identified.');
  return {current,longTerm,gaps,summary};
 }
 const depthNames={G:'goalkeeping',D:'defensive',M:'midfield',F:'attacking'};
 function depthModel(players,baseline,owned=p=>!p.loan){
  const groups=Object.fromEntries(['G','D','M','F'].map(c=>[c,players.filter(p=>category(p)===c).sort((a,b)=>strength(b)-strength(a))]));
  // A reference XI for roster depth, not a match formation recommendation.
  // Choose a balanced ten outfield roles from this roster's current ability.
  let formation=null;
  for(let D=3;D<=5;D++)for(let M=2;M<=5;M++){
   const F=10-D-M;if(F<1||F>4)continue;
   const demand={G:1,D,M,F},filled=['D','M','F'].reduce((n,c)=>n+Math.min(demand[c],groups[c].length),0);
   const score=['D','M','F'].reduce((n,c)=>n+groups[c].slice(0,demand[c]).reduce((s,p)=>s+strength(p),0),0);
   if(!formation||filled>formation.filled||filled===formation.filled&&score>formation.score)formation={demand,filled,score};
  }
  const demand=formation.demand,threshold={};
  for(const c of ['G','D','M','F']){
   const starters=groups[c].slice(0,demand[c]);
   threshold[c]=starters.length?strength(starters[Math.floor((starters.length-1)/2)])*(c==='G'?.5:.6):0;
  }
  const capabilities=new Map(),add=(key,label,options)=>{
   const unique=[...new Map(options.map(ids=>[[...ids].sort((a,b)=>a-b).join(','),ids])).values()];
   if(unique.length)capabilities.set(key,{label,options:unique});
  };
  for(const p of ['G','D','M','F'].flatMap(c=>groups[c].slice(0,demand[c])))for(const code of facts(p).classes){
   if(['G','D','M','F'].includes(code))continue;
   add('class-'+code,code+' class cover',players.filter(q=>has(q,code)).map(q=>[q.id]));
  }
  for(const row of baseline?.rows||[]){
   for(const answer of row.answers)add('counter-'+row.club.id+'-'+answer.kind,answer.kind+' counter vs '+row.club.name,answer.players.map(p=>[p.id]));
   for(const kind of ['cannon','feint','aerial','olympic']){
    const routes=row.routes.filter(r=>r.pack.kind===kind&&r.status==='contest'||r.pack.kind===kind&&r.status==='positional');
    add('route-'+row.club.id+'-'+kind,kind+' scoring route vs '+row.club.name,routes.map(r=>r.pack.provider?[r.pack.actor.id,r.pack.provider.id]:[r.pack.actor.id]));
   }
  }
  const rotationIds=new Set(['G','D','M','F'].flatMap(c=>groups[c].slice(0,demand[c]+1).map(p=>p.id)));
  const readyRotationIds=new Set(['G','D','M','F'].flatMap(c=>groups[c].filter(p=>!p.health?.injured&&(p.energy??100)>=70).slice(0,demand[c]+1).map(p=>p.id)));
  return {demand,threshold,rotationIds,readyRotationIds,targets:{G:2,D:demand.D+1,M:demand.M+1,F:demand.F+1},outfieldTarget:14,minimumSquad:16,
   knownIds:new Set(players.map(p=>p.id)),ownedIds:new Set(players.filter(owned).map(p=>p.id)),availability:new Map(players.map(p=>[p.id,{injured:!!p.health?.injured,energy:p.energy??100}])),capabilities:[...capabilities.values()]};
 }
 function depthReport(players,model,includeCapabilities=true){
  const owns=p=>model.knownIds.has(p.id)?model.ownedIds.has(p.id):!p.loan;
  const available=p=>{const a=model.availability.get(p.id)||{injured:!!p.health?.injured,energy:p.energy??100};return !a.injured&&a.energy>=70;};
  // Protect the best existing spare even if he is below the desired standard;
  // a weaker youngster must not make that reserve appear redundant.
  const useful=(p,ready=false)=>(ready?model.readyRotationIds:model.rotationIds).has(p.id)||strength(p)>=model.threshold[category(p)];
  const season=players.filter(p=>owns(p)&&useful(p)),ready=players.filter(p=>available(p)&&useful(p,true));
  const counts=ps=>Object.fromEntries(['G','D','M','F'].map(c=>[c,ps.filter(p=>category(p)===c).length]));
  // A complete option survives one absent player iff no player is common to
  // every alternative. Actor/provider pairs keep a shared passer from being
  // counted as two independent ways to score.
  const resilience=ps=>{const ids=new Set(ps.map(p=>p.id));return model.capabilities.map(c=>{
   const options=c.options.filter(option=>option.every(id=>ids.has(id)));if(!options.length)return 0;
   return 3-options[0].filter(id=>options.every(option=>option.includes(id))).length;
  });};
  const owned=players.filter(owns),fit=players.filter(available);
  return {total:players.length,ownedKeepers:owned.filter(p=>category(p)==='G').length,season:counts(season),ready:counts(ready),
   seasonOutfield:season.filter(p=>category(p)!=='G').length,readyOutfield:ready.filter(p=>category(p)!=='G').length,
   injured:players.filter(p=>(model.availability.get(p.id)||p.health)?.injured).length,tired:players.filter(p=>!available(p)&&!(model.availability.get(p.id)||p.health)?.injured).length,
   weakerReserves:players.filter(p=>model.rotationIds.has(p.id)&&strength(p)<model.threshold[category(p)]).map(p=>({id:p.id,name:p.name,category:category(p)})),
   seasonCapabilities:includeCapabilities?resilience(owned):[],readyCapabilities:includeCapabilities?resilience(fit):[]};
 }
 function depthSaleBlock(before,after,model){
  if(after.ownedKeepers<2&&after.ownedKeepers<before.ownedKeepers)return 'Keep an owned backup goalkeeper for injury and fatigue cover.';
  for(const state of ['ready','season'])for(const c of ['G','D','M','F'])if(after[state][c]<model.targets[c]&&after[state][c]<before[state][c])
   return `Keep ${depthNames[c]} rotation cover: ${after[state][c]} usable ${state==='ready'?'match-ready':'owned'} options would remain; need ${model.targets[c]}.`;
  for(const state of ['ready','season']){
   const key=state+'Outfield';if(after[key]<model.outfieldTarget&&after[key]<before[key])return `Keep outfield injury and fatigue cover: ${after[key]} usable ${state==='ready'?'match-ready':'owned'} players would remain; need ${model.outfieldTarget}.`;
   const metric=state+'Capabilities',lost=after[metric].findIndex((n,i)=>n<before[metric][i]);
   if(lost>=0)return 'Keep backup '+model.capabilities[lost].label+' for injury and fatigue cover.';
  }
  if(after.total<model.minimumSquad&&after.total<before.total)return `Keep injury and fatigue cover: retain at least ${model.minimumSquad} squad players.`;
  return null;
 }
 function rotationValue(report,model){
  return ['G','D','M','F'].reduce((n,c)=>n+(Math.min(report.ready[c],model.targets[c])+Math.min(report.season[c],model.targets[c]))*(c==='G'?6:3),0)
   +Math.min(report.readyOutfield,model.outfieldTarget)+Math.min(report.seasonOutfield,model.outfieldTarget);
 }
 function futureValue(players){
  // Preserve two developing/prime-age options per position group. This is a
  // succession comparison, not a predicted future lineup or season simulation.
  return ['G','D','M','F'].reduce((n,cat)=>n+players.filter(p=>!p.loan&&p.age<=28&&category(p)===cat)
   .map(p=>quality(p).total).sort((a,b)=>b-a).slice(0,2).reduce((v,q,i)=>v+q/(1+i*.5),0),0);
 }
 function value(squad,opponents){
  const g=squad.filter(p=>category(p)==='G'),field=squad.filter(p=>category(p)!=='G');let score=0;
  for(const [cat,count]of [['G',2],['D',5],['M',3],['F',3]]){
   const group=squad.filter(p=>category(p)===cat).sort((a,b)=>strength(b)-strength(a));
   score+=group.slice(0,count).reduce((n,p,i)=>n+strength(p)/(1+i*.5),0);
   score+=Math.min(count,group.length)*(cat==='G'?12:4);
  }
  const supply=field.some(p=>(learned(p,'layoff')||learned(p,'long'))&&field.some(a=>a.id!==p.id&&(learned(a,'cannon')||learned(a,'rainbow')||rank(a,'head'))));
  for(const opponent of opponents.length?opponents:[{players:[]}]){
   const enemy=opponent.players||[],keepers=enemy.filter(p=>category(p)==='G');
   let threat=opponentStats.get(opponent);if(!threat){threat={def:best(keepers,p=>attr(p,2)),strong:best(keepers,p=>learned(p,'strong')),reaction:best(keepers,p=>learned(p,'reaction')),cannon:best(enemy.filter(p=>category(p)!=='G'),p=>learned(p,'cannon')),rainbow:best(enemy.filter(p=>category(p)!=='G'),p=>learned(p,'rainbow')),long:best(enemy,p=>learned(p,'long')),aerial:best(enemy,p=>rank(p,'head'))||best(enemy,p=>learned(p,'olympic')),wing:enemy.some(p=>has(p,'LF')||has(p,'RF')||has(p,'LM')||has(p,'RM'))};opponentStats.set(opponent,threat);}
   const cannon=best(field,p=>learned(p,'cannon')),rainbow=best(field,p=>learned(p,'rainbow'));
   const head=best(field,p=>rank(p,'head'));
   const routes=[best(field,p=>attr(p,0))>threat.def,cannon>threat.strong,rainbow>threat.reaction,head>0&&field.length>1];
   score+=routes.filter(Boolean).length*8+Number(routes.some(Boolean))*12;
   score+=Number(supply&&field.some(p=>learned(p,'cannon')||learned(p,'rainbow')||rank(p,'head'))&&field.length>1)*6;
   for(const [attack,defend]of [['cannon','strong'],['rainbow','reaction']]){
    const level=threat[attack];
    if(level)score+=Math.min(1,best(g,p=>learned(p,defend))/level)*8;
   }
   if(threat.long)score+=Math.min(1,best(field,p=>rank(p,'intercept')))*5;
   if(threat.aerial)score+=Math.min(1,best(g,p=>learned(p,'out'))+best(field,p=>rank(p,'head')))*5;
   if(threat.wing)score+=Number(field.some(p=>has(p,'LD')||has(p,'RD')))*5;
  }
  return score;
 }
 function coverageLoss(before,after,opponents){
  const a=RosterFlexibility.analyse(before,opponents,{prospects:false}),b=RosterFlexibility.analyse(after,opponents,{prospects:false});
  const lost=[];
  for(const family of a.families)if(!b.families.includes(family))lost.push(a.names[family]+' route');
  for(let i=0;i<a.rows.length;i++){
   const old=a.rows[i],now=b.rows[i];
   for(const answer of old.answers)if(answer.players.length&&!now.answers.some(x=>x.kind===answer.kind&&x.players.length))lost.push((K[answer.kind]?answer.kind:answer.kind)+' counter vs '+old.club.name);
  }
  return [...new Set(lost)];
 }
 function fit(need,p){
  if(need.keeperOnly&&category(p)!=='G')return false;
  if(need.id==='flank-counter')return has(p,'LD')||has(p,'RD');
  if(!need.skill)return need.id==='attack-aerial'?rank(p,'head')>=need.required:category(p)!=='G'&&attr(p,1)>0;
  if([K.strong,K.reaction,K.out].includes(need.skill)&&category(p)!=='G')return false;
  if([K.cannon,K.rainbow,K.head,K.layoff,K.long,K.intercept].includes(need.skill)&&category(p)==='G')return false;
  const key=Object.keys(K).find(k=>K[k]===need.skill);return key?rank(p,key)>=need.required:false;
 }
 const canAfford=(budget,c)=>c&&c.cash<=budget.cash&&c.glory<=budget.glory;
 const subtract=(b,c)=>({cash:b.cash-c.cash,glory:b.glory-c.glory});
 const seasonSquad=players=>players.map(p=>({...p,health:{...p.health,injured:false},energy:100}));
 function analyse(data,players,options={}){
  stats=new WeakMap();opponentStats=new WeakMap();
  const squad=seasonSquad(players),opponents=data.opponents||[],baseline=RosterFlexibility.analyse(squad,opponents,{path:data.path});
  const resources={cash:data.resources.money,glory:data.resources.glory};
  const reserve={cash:Math.min(resources.cash,Math.max(0,Math.ceil(options.cashReserve??resources.cash*.1))),glory:Math.min(resources.glory,Math.max(0,Math.ceil(options.gloryReserve??resources.glory*.2)))};
  let budget=subtract(resources,reserve);
  let project=(data.investments||[]).find(p=>p.id===options.project)||null;
  let projectFunded=false,projectAutomatic=false;
  const mode=options.priority||'balanced';
  // Glory is not convertible. This shadow price ranks mixed sale offers only;
  // affordability always checks the two real balances independently.
  const quotedCost=t=>t.price_kind?.startsWith('Estimated market price')?null:t.cost;
  const conversionCandidates=(data.targets||[]).filter(t=>quotedCost(t)?.glory>0&&t.cost?.cash>0&&t.cost.cash<=Math.max(10000,resources.cash*3)).map(t=>t.cost.cash/t.cost.glory);
  conversionCandidates.sort((a,b)=>a-b);
  const gloryValue=options.gloryValue??Math.max(100,conversionCandidates[Math.floor(conversionCandidates.length/2)]||resources.cash/Math.max(10,resources.glory));
  const ownership=new Map((data.contracts||[]).map(c=>[c.player_id,c]));
  const baseValue=value(squad,opponents),importance=new Map(squad.map(p=>[p.id,baseValue-value(squad.filter(q=>q.id!==p.id),opponents)]));
  const protectedIds=new Set(baseline.fragility.map(f=>f.player.id));
  // Giftedness controls development speed, not whether a young player has a
  // future in the squad. Assess succession against the owned roster, excluding
  // loans which cannot be retained by extending their contracts.
  const owned=p=>!p.loan&&!ownership.get(p.id)?.sale_block?.startsWith('Loan player');
  const rotationModel=depthModel(players,baseline,owned),rotationProtected=new Set();
  const ownedRoster=squad.filter(owned),futureBase=futureValue(ownedRoster);
  const valuations=new Map(squad.map(p=>{
   const q=quality(p),peers=squad.filter(a=>a.id!==p.id&&owned(a)&&category(a)===category(p)).sort((a,b)=>quality(b).total-quality(a).total||a.id-b.id);
   const replacement=peers[0]||null,rosterMarginal=Math.max(0,importance.get(p.id)||0);
   const quotes=ownership.get(p.id)?.renewals||[],ordinary=quotes.filter(c=>c.years>0);
   const quote=ordinary.find(c=>c.years===1)||ordinary[0]||quotes[0];
   // Ordinary quotes are annualized; charge the full exclusive commitment in
   // the comparison instead of guessing how many seasons it will last.
   const years=quote?.years??1;
   const annualCost=quote?{cash:quote.cost.cash/years,glory:quote.cost.glory/years}:null;
   const effective=annualCost?annualCost.cash+annualCost.glory*gloryValue:null;
   const replacementGap=Math.max(0,q.total-(replacement?quality(replacement).total:0));
   const futureMarginal=owned(p)?Math.max(0,futureBase-futureValue(ownedRoster.filter(a=>a.id!==p.id))):0;
   const retentionValue=q.total+rosterMarginal*1.5+futureMarginal*.5+replacementGap*.5;
   const renewalEfficiency=effective==null?null:retentionValue/(1+Math.sqrt(effective/1000));
   const peer= replacement?quality(replacement):null;
   const comparison=!peer?'No other owned player covers this position.':q.currentAbility>peer.currentAbility+2?`Stronger current option than ${replacement.name}.`:q.development>peer.development+1?`More development upside than ${replacement.name} at current levels and giftedness.`:q.longevity>peer.longevity+2?`More playing years ahead than ${replacement.name}.`:`Comparable cover exists in ${replacement.name}.`;
   return [p.id,{...q,rosterMarginal,futureMarginal,replacementId:replacement?.id??null,replacementGap,annualCost,costBasis:quote?.years?'per_year':quote?'exclusive_total':'unknown',retentionValue,renewalEfficiency,comparison}];
  }));
  const developmentValue=p=>valuations.get(p.id).renewalEfficiency??valuations.get(p.id).retentionValue;
  const futureOptions=new Map(['G','D','M','F'].map(cat=>[cat,squad.filter(p=>owned(p)&&p.age<=28&&category(p)===cat)
   .sort((a,b)=>developmentValue(b)-developmentValue(a)||a.age-b.age||a.id-b.id)]));
  const preferredProspect=p=>futureOptions.get(category(p)).slice(0,2).some(q=>q.id===p.id);
  const young=p=>p.age<=23&&preferredProspect(p);
  const succession=new Map(squad.map(p=>{
   const peers=squad.filter(q=>owned(q)&&category(q)===category(p)),older=peers.filter(q=>q.age>=32).length;
   return [p.id,preferredProspect(p)&&older>0&&older>=peers.length/2
    ?`Retain a younger ${({G:'goalkeeper',D:'defender',M:'midfielder',F:'attacker'})[category(p)]} (level ${p.level}, ${p.giftedness??'unknown'}-star giftedness): ${older} of ${peers.length} in this role are 32 or older.`:null];
  }));
  const retentionReason=p=>owned(p)?succession.get(p.id)||(young(p)?`Retain a leading development option in this role: level ${p.level}, ${p.giftedness??'unknown'}-star giftedness, with useful playing years ahead.`:null):null;
  const ownedKeepers=squad.filter(q=>owned(q)&&category(q)==='G').length;
  const retentionRank=p=>Number(ownedKeepers===1&&category(p)==='G')*8+Number(!!succession.get(p.id))*4+Number(owned(p)&&young(p))*2+Number(protectedIds.has(p.id))*3+Number(rotationProtected.has(p.id))*3;
  let retained=[...squad],retainedDepth=depthReport(squad,rotationModel);const sales=[];
  for(const p of [...squad].sort((a,b)=>developmentValue(a)-developmentValue(b)||(importance.get(a.id)||0)-(importance.get(b.id)||0)||b.age-a.age||a.id-b.id)){
   const c=ownership.get(p.id)||{offers:[]},after=retained.filter(q=>q.id!==p.id),loss=value(retained,opponents)-value(after,opponents);
   const lost=coverageLoss(retained,after,opponents);
   const blockers=[];
   const afterDepth=depthReport(after,rotationModel),depthReason=depthSaleBlock(retainedDepth,afterDepth,rotationModel);
   if(depthReason){blockers.push(depthReason);rotationProtected.add(p.id);}
   if(retentionReason(p))blockers.push(retentionReason(p));
   if(!after.some(q=>category(q)==='G'))blockers.push('Would leave no goalkeeper');
   if(lost.length)blockers.push('Would lose '+lost.slice(0,2).join('; '));
   if(c.sale_block)blockers.push(c.sale_block);
   if(protectedIds.has(p.id))blockers.push('Protect a unique tactical option or delivery partner');
   const surplus=!blockers.length&&loss<Math.max(7,baseValue*.025);
   const obligations=after.map(q=>ownership.get(q.id)?.renewals||[]).filter(q=>q.length);
   const minCash=obligations.reduce((n,choices)=>{const cash=choices.filter(q=>q.cost.glory===0);return n+(cash.length?Math.min(...cash.map(q=>q.cost.cash)):0);},0);
   const cashGap=Number.isFinite(minCash)?Math.max(0,minCash-budget.cash):0;
   const gloryGap=Math.max(0,obligations.filter(choices=>choices.every(q=>q.cost.glory>0)).reduce((n,choices)=>n+Math.min(...choices.map(q=>q.cost.glory)),0)-budget.glory);
   const urgent=o=>(cashGap?Math.min(1,(o.cash_now??o.cash)/cashGap):0)+(gloryGap?Math.min(1,o.glory/gloryGap):0);
   const offers=[...(c.offers||[])].sort((a,b)=>urgent(b)-urgent(a)||(b.cash+b.glory*gloryValue)-(a.cash+a.glory*gloryValue)||b.cash-a.cash||a.id.localeCompare(b.id));
   const chosen=surplus?offers[0]||null:null;
   const sell=surplus&&(p.age>=28||(importance.get(p.id)||0)<5||mode==='rebuild');
   if(sell){retained=after;retainedDepth=afterDepth;}
   sales.push({player:p,valuation:valuations.get(p.id),action:sell?(chosen?'Sell · accept offer':'Review sale'):'Keep',sell,offer:sell?chosen:null,offers,loss,depthReason,offerReason:cashGap||gloryGap?'Prioritizes the currency needed for outstanding renewals.':'Best cash/Glory value for this spending plan.',reason:sell?'Surplus after preserving rotation and tactical cover.':(blockers[0]||'Contributes useful first-team strength or depth.'),blocked:c.sale_block||null});
  }
  const sellIds=new Set(sales.filter(s=>s.sell).map(s=>s.player.id));
  const rotationReasons=new Map(sales.filter(s=>s.depthReason).map(s=>[s.player.id,s.depthReason]));
  const contracts=[];
  const maxYears=p=>p.age>=29||mode==='promotion'&&!young(p)&&!succession.get(p.id)?1:young(p)?3:p.age<=26||succession.get(p.id)?2:1;
  const due=[...squad].sort((a,b)=>(a.contract??99)-(b.contract??99)||retentionRank(b)-retentionRank(a)||developmentValue(b)-developmentValue(a)||(importance.get(b.id)||0)-(importance.get(a.id)||0)||a.id-b.id);
  for(const p of due){
   const c=ownership.get(p.id)||{renewals:[],renewal_block:'Contract quote unavailable'};
   const choices=c.renewals||[];
   const annual=q=>(q.cost.cash+q.cost.glory*gloryValue)/q.years;
   const terms=choices.filter(q=>q.years>0&&q.years<=maxYears(p));
   // Do not assume future level gains or renewal-price inflation. Longer
   // commitments must at least match the known cost per year; equal rates can
   // secure a useful prospect longer, subject to the shared budget below.
   const preferred=[...terms].sort((a,b)=>annual(a)-annual(b)||b.years-a.years)[0]||choices[0];
   let chosen=null,reason='',action='Keep current contract',funded=false;
   if(sellIds.has(p.id)){action='Do not extend';reason='Review the sale first; avoid spending on a player marked surplus.';}
   else if(!choices.length){reason=c.renewal_block||'No renewal needed now.';}
   else{
    const cashChoices=choices.filter(q=>q.years!=null&&canAfford(budget,q.cost));
    // Cover every retained player for one year before buying longer terms.
    chosen=cashChoices.find(q=>q.years===1)||cashChoices[0]||null;
    const exclusive=choices.find(q=>q.years==null&&canAfford(budget,q.cost));
    if(exclusive&&(!chosen||mode==='rebuild'&&young(p)&&exclusive.cost.glory*gloryValue<(preferred?.cost.cash||0))){chosen=exclusive;}
    if(chosen){funded=true;budget=subtract(budget,chosen.cost);action=chosen.label;reason=retentionReason(p)||(protectedIds.has(p.id)?'Protect a unique scoring, supply or defensive option.':(p.age>=29?'Use a short bridge contract. ':'')+valuations.get(p.id).comparison);}
    else{chosen=choices.find(q=>q.years===1)||preferred;action='Reserve funds to extend';reason='Current free funds cannot cover a renewal. Protect this player before optional recruitment or infrastructure.';}
   }
   if(!sellIds.has(p.id)&&retentionReason(p)&&!funded)reason=retentionReason(p)+' '+reason;
   if(rotationReasons.has(p.id))reason=rotationReasons.get(p.id)+' '+reason;
   contracts.push({player:p,valuation:valuations.get(p.id),action,chosen,preferred,choices,funded,reason,depthProtected:rotationProtected.has(p.id),block:c.renewal_block||null,due:choices.length>0&&!sellIds.has(p.id)});
  }
  const renewalShortfall=contracts.some(c=>c.due&&!c.funded);
  if(!renewalShortfall&&!options.planningOnly){
   projectFunded=!!project&&canAfford(budget,project.cost);if(projectFunded)budget=subtract(budget,project.cost);
  }
  const developmentRoster=retained.filter(owned);
  const needs=baseline.priorities.map(n=>({...n,prospects:n.skill
   ?RosterFlexibility.prospects(developmentRoster,n.skill,n.required,n.keeperOnly)
   :RosterFlexibility.promotionProspects(developmentRoster,n,data.path)}));
  const futureWeight=mode==='rebuild'?.6:mode==='promotion'?.1:.25;
  const futureGain=(players,p)=>Math.max(0,futureValue([...players.filter(owned),p])-futureValue(players.filter(owned)))*futureWeight;
  const rotationGain=(players,p)=>Math.max(0,rotationValue(depthReport([...players,p],rotationModel,false),rotationModel)-rotationValue(depthReport(players,rotationModel,false),rotationModel));
  const candidates=(data.targets||[]).map(t=>{
   const cost=quotedCost(t);
   const p={...t.player};
   const fills=needs.filter(n=>fit(n,p));
   const development= fills.flatMap(n=>(n.prospects||[]).filter(a=>a.kind==='training'&&a.days<=90).map(a=>({need:n,prospect:a})));
   const gain=value([...retained,p],opponents)-value(retained,opponents),rotation=rotationGain(retained,p);
   const growth=futureGain(retained,p);
   const utility=gain+growth+rotation-development.length*4;
   const effective=cost?cost.cash+cost.glory*gloryValue:Infinity;
   const reason=fills.length?'Adds '+fills.slice(0,2).map(n=>n.title.replace(/^(Add|Develop|Consider|Upgrade) /,'')).join('; ')+'.':category(p)==='G'&&retained.filter(q=>category(q)==='G').length<2?'Adds goalkeeper cover for injury or fatigue · Defence '+attr(p,2)+'.':gain>3?'Improves '+({G:'goalkeeper',D:'defensive',M:'delivery / midfield',F:'attacking'})[category(p)]+' strength or rotation depth.':growth>4?`Adds succession cover: age ${p.age}, level ${p.level}, ${p.giftedness??'unknown'}-star giftedness.`:'Duplicates options already covered by the retained squad.';
   const coverReason=rotation>0?'Adds injury and fatigue cover. ':'';
   const availability=p.health?.injured?' Not immediate cover: currently injured.':(p.energy??100)<70?' Needs recovery before providing immediate cover.':'';
   return {...t,cost,player:p,valuation:quality(p),fills,development,gain,rotation,utility,reason:coverReason+reason+availability,efficiency:utility/Math.max(1,Math.sqrt(effective)),selected:false,status:''};
  });
  const recruits=[];let evolving=[...retained];
  const vacancies=Math.max(0,(data.roster_limit??32)-squad.length);
  const portfolio=[];
  const spendingScore=(benefit,cost)=>benefit/(1+Math.sqrt((cost.cash+cost.glory*gloryValue)/1000));
  for(let step=0;step<4&&!renewalShortfall&&!options.planningOnly;step++){
   const eligible=recruits.length<Math.min(3,vacancies)?candidates.filter(t=>!t.selected&&!t.block&&canAfford(budget,t.cost)&&t.utility>4):[];
   for(const t of eligible){t.marginal=value([...evolving,t.player],opponents)-value(evolving,opponents)+futureGain(evolving,t.player)+rotationGain(evolving,t.player)-t.development.length*4;}
   eligible.sort((a,b)=>spendingScore(b.marginal,b.cost)-spendingScore(a.marginal,a.cost)||a.player.id-b.player.id);
   const pick=eligible.find(t=>t.marginal>4);
   // Facility impact and roster utility are different heuristics. This scale
   // makes their opportunity cost explicit, without claiming monetary ROI.
   const facilities=(!project&&!options.project)?(options.facilityCandidates||[]).filter(f=>f.score>0&&canAfford(budget,f.total)):[];
   facilities.sort((a,b)=>spendingScore(b.rank*.25,b.total)-spendingScore(a.rank*.25,a.total)||a.id.localeCompare(b.id));
   const facility=facilities[0];
   if(facility&&(!pick||spendingScore(facility.rank*.25,facility.total)>spendingScore(pick.marginal,pick.cost))){
    project={id:facility.id,name:facility.upgrade.name+(facility.followup?' → '+facility.followup.name:''),cost:{...facility.total},benefit:facility.reason,summary:facility.followup?.benefit||facility.upgrade.benefit};
    projectFunded=true;projectAutomatic=true;budget=subtract(budget,project.cost);portfolio.push({kind:'facility',id:facility.id,cost:project.cost});continue;
   }
   if(!pick)break;
   pick.selected=true;pick.status=data.window_open===true?'Pursue · verify quote':'Plan for next window';budget=subtract(budget,pick.cost);evolving.push(pick.player);recruits.push(pick);
   portfolio.push({kind:'recruit',id:pick.player.id,cost:pick.cost});
  }
  // Optional extra years use funds left after recruitment and infrastructure.
  if(!renewalShortfall&&!options.planningOnly){
   for(const c of [...contracts].sort((a,b)=>retentionRank(b.player)-retentionRank(a.player)||developmentValue(b.player)-developmentValue(a.player)||a.player.id-b.player.id)){
    if(!c.funded||!c.chosen?.years||!c.preferred?.years||c.preferred.years<=c.chosen.years)continue;
    const extra={cash:c.preferred.cost.cash-c.chosen.cost.cash,glory:c.preferred.cost.glory-c.chosen.cost.glory};
    if(extra.cash>=0&&extra.glory>=0&&extra.cash<=budget.cash*.4&&canAfford(budget,extra)){budget=subtract(budget,extra);c.chosen=c.preferred;c.action=c.chosen.label;}
   }
  }
  for(const c of contracts){
   if(c.funded&&c.chosen?.years&&young(c.player)&&c.chosen.years===1&&c.choices.some(q=>q.years>1))
    c.reason+=c.preferred?.years===1?' One year has the lowest quoted cost per year.':' Keep the shorter term to preserve the squad budget.';
  }
  const retainedOwned=retained.filter(owned),contractById=new Map(contracts.map(c=>[c.player.id,c]));
  for(const sale of sales.filter(s=>s.sell)){
   const succession=replacementPlan(sale.player,retainedOwned);
   for(const option of [...succession.current,...succession.longTerm]){
    const contract=contractById.get(option.player.id);option.renewalUnfunded=!!contract?.due&&!contract.funded;
   }
   sale.succession=succession;
   const contract=contractById.get(sale.player.id);
   if(contract){contract.surplus=true;contract.succession=succession;contract.reason=succession.summary;}
  }
  for(const t of candidates)if(!t.selected)t.status=t.block?'Unavailable':t.gain<=4&&t.utility<=4?'Pass':!t.cost?'Enquire · quote needed':!vacancies?'Wait · squad full':renewalShortfall?'Wait · renewals first':canAfford(budget,t.cost)?'Alternative':'Wait · budget';
  candidates.sort((a,b)=>Number(b.selected)-Number(a.selected)||Number(a.status==='Pass'||!!a.block)-Number(b.status==='Pass'||!!b.block)||b.efficiency-a.efficiency||b.utility-a.utility||a.player.id-b.player.id);
  sales.sort((a,b)=>Number(b.sell)-Number(a.sell)||Number(!!b.offer)-Number(!!a.offer)||b.player.age-a.player.age||a.player.id-b.player.id);
  contracts.sort((a,b)=>Number(b.due)-Number(a.due)||(a.player.contract??99)-(b.player.contract??99)||Number(b.funded)-Number(a.funded)||retentionRank(b.player)-retentionRank(a.player)||developmentValue(b.player)-developmentValue(a.player));
  const renewalSpend=contracts.filter(c=>c.funded).reduce((s,c)=>({cash:s.cash+c.chosen.cost.cash,glory:s.glory+c.chosen.cost.glory}),{cash:0,glory:0});
  const depth={...depthReport(retained,rotationModel),targets:rotationModel.targets,outfieldTarget:rotationModel.outfieldTarget,minimumSquad:rotationModel.minimumSquad};
  depth.shortfalls=['G','D','M','F'].filter(c=>depth.ready[c]<depth.targets[c]).map(c=>`Need ${depth.targets[c]-depth.ready[c]} more match-ready ${depthNames[c]} option${depth.targets[c]-depth.ready[c]===1?'':'s'}.`);
  if(depth.readyOutfield<depth.outfieldTarget&&!depth.shortfalls.length)depth.shortfalls.push(`Need ${depth.outfieldTarget-depth.readyOutfield} more match-ready outfield option${depth.outfieldTarget-depth.readyOutfield===1?'':'s'} for rotation.`);
  return {resources,reserve,budget,project,projectFunded,projectAutomatic,portfolio,contracts,sales,recruits,candidates,needs,baseline,renewalSpend,renewalShortfall,gloryValue,depth,
   proposedIncome:sales.filter(s=>s.sell&&s.offer).reduce((v,s)=>({cash:v.cash+s.offer.cash,glory:v.glory+s.offer.glory}),{cash:0,glory:0}),
   development:needs.filter(n=>n.prospects?.length||n.returning?.length),mode};
 }
 function plan(data,save,options={}){
  const base=analyse(data,save.players,{...options,planningOnly:true});
  const facilities=FacilityAdvisor.analyse(data,save,base,options.facilityFocus||'balanced');
  return analyse(data,save.players,{...options,facilityCandidates:facilities.candidates});
 }
 return {analyse,plan,value,coverageLoss,canAfford,category,quality,replacementPlan,depthModel,depthReport,depthSaleBlock,rotationValue};
})();
if(typeof module!=='undefined'&&module.exports)module.exports=ClubAdvisor;
