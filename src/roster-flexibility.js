/* Season roster options. Skill gates follow special_skills::skill_budget;
   placement, delivery and actual rolls belong to the native match planner. */
'use strict';
const RosterFlexibility=(()=>{
 const K={cannon:'skill_cannon_kick',feint:'skill_avoid_trick',head:'skill_head_play',layoff:'skill_pass_forward',long:'skill_far_pass',strong:'skill_strong_gk',reaction:'skill_reaction',out:'skill_out_gk',intercept:'skill_intercept',olympic:'skill_corner_maple',nutmeg:'skill_kick_forward'};
 const names={ordinary:'Ordinary shooting',cannon:'Cannon Shot',feint:'Rainbow finish',aerial:'Cross + header',olympic:'Olympic corner',long:'Long Pass'};
 const counter={cannon:K.strong,feint:K.reaction,olympic:K.out};
 const learned=(p,id)=>Math.max(0,...(p.skills||[]).filter(s=>s.id===id).map(s=>s.level||0));
 const classes=p=>FTAGRules.classInfo(p).tier>0?FTAGRules.classList(p):[];
 const keeper=p=>FTAGRules.classInfo(p).category==='G';
 const available=p=>!p.health?.injured&&(p.energy==null||p.energy>0);
 const has=(p,list)=>classes(p).some(c=>list.includes(c));
 const rank=(p,id)=>learned(p,id)+(id===K.head&&has(p,['CF'])||id===K.intercept&&has(p,['DM'])?1:0);
 function packages(squad,includeUnavailable=false){
  const all=[...new Map(squad.filter(p=>includeUnavailable||available(p)).map(p=>[p.id,p])).values()];
  const providers=all.filter(p=>learned(p,K.layoff)||learned(p,K.long)||(p.attributes?.[1]||0)>0);
  const crossing=all.filter(p=>!keeper(p)&&(p.attributes?.[1]||0)>0);
  const complete=[],incomplete=[];
  for(const actor of all.filter(p=>!keeper(p))){
   const kinds=[];
   if((actor.attributes?.[0]||0)>1||has(actor,['F','FW','CF','LF','RF','AM']))kinds.push('ordinary');
   if(learned(actor,K.cannon))kinds.push('cannon');
   if(learned(actor,K.feint))kinds.push('feint');
   if(rank(actor,K.head))kinds.push('aerial');
   if(learned(actor,K.olympic))kinds.push('olympic');
   for(const kind of kinds){
    const level=kind==='ordinary'?actor.attributes?.[0]||0:rank(actor,K[kind==='aerial'?'head':kind]);
    const partners=(kind==='aerial'?crossing:providers).filter(p=>p.id!==actor.id).sort((a,b)=>
     (learned(b,K.layoff)-learned(a,K.layoff))||(learned(b,K.long)-learned(a,K.long))||(b.attributes?.[1]||0)-(a.attributes?.[1]||0));
    if(kind==='olympic'){complete.push({kind,actor,provider:null,level,supply:'Corner opportunity required'});continue;}
    if(!partners.length){incomplete.push({kind,actor,level,need:kind==='aerial'?'crossing provider':'distinct delivery provider'});continue;}
    for(const provider of partners)complete.push({kind,actor,provider,level,access:learned(actor,K.nutmeg)?'Nutmeg '+learned(actor,K.nutmeg)+' · raw Control '+(actor.attributes?.[3]||0):has(actor,['LF','RF'])?'wing Break In · raw Control '+(actor.attributes?.[3]||0):has(actor,['AM'])?'AM False Kick access':null,
     supply:kind==='aerial'?'Cross':learned(provider,K.layoff)?'Layoff Pass':learned(provider,K.long)?'Long Pass':'Ordinary pass / carry',
     deliveryLevel:Math.max(learned(provider,K.layoff),learned(provider,K.long)),passing:provider.attributes?.[1]||0});
   }
  }
  return {complete,incomplete,available:all};
 }
 function strongest(players,id){return [...players].sort((a,b)=>rank(b,id)-rank(a,id)||String(a.id).localeCompare(String(b.id)))[0]||null;}
 function matchup(pack,opponent){
  const keepers=opponent.players.filter(keeper),key=counter[pack.kind],defender=key?strongest(keepers,key):
   [...keepers].sort((a,b)=>(b.attributes?.[2]||0)-(a.attributes?.[2]||0))[0];
  const counterLevel=key&&defender?rank(defender,key):0;
  const attempts=key?Math.max(0,pack.level-counterLevel):null;
  return {pack,keeper:defender||null,counter:key||null,counterLevel,attempts,
   status:!defender?'unknown':key?(attempts?'contest':'gated'):'positional',
   deliveryCounters:pack.supply==='Long Pass'?opponent.players.filter(p=>!keeper(p)&&rank(p,K.intercept)>0).map(p=>({player:p,level:rank(p,K.intercept)})):[],rawDefence:defender?.attributes?.[2]??null};
 }
 function prospects(squad,skill,required=1,keeperOnly=false){
  const out=[];
  for(const p of squad){
   if((keeperOnly||skill===K.strong||skill===K.out)&&!keeper(p))continue;
   if(skill===K.intercept&&keeper(p))continue;
   if(skill===K.cannon||skill===K.feint||skill===K.head||skill===K.olympic){if(keeper(p))continue;}
   const level=learned(p,skill);if(level>=required)continue;
   const active=(p.skills||[]).find(s=>s.id===skill&&s.progress);
   const slot=(p.skills||[]).findIndex(s=>s.id===skill);
   const index=slot>=0?slot:(p.skills||[]).findIndex((s,i)=>!s.id&&RoleProfiles.cap(p,i)>level);
   if(active){out.push({player:p,kind:'training',skill,level:level+1,required,days:active.progress[0]});continue;}
   if(!(p.skill_plan||[]).some(s=>s.id===skill)||index<0||RoleProfiles.cap(p,index)<=level)continue;
   out.push({player:p,kind:(p.skills||[]).some(s=>s.progress)?'queued':'course',skill,level:level+1,required,
    days:RoleProfiles.trainingDays(p,skill,level),unlock:RoleProfiles.cap(p,index)<required});
  }
  return out.sort((a,b)=>Number(!available(a.player))-Number(!available(b.player))||
   Number(a.kind==='queued')-Number(b.kind==='queued')||(a.days??Infinity)-(b.days??Infinity)).slice(0,3);
 }
 function promotionProspects(squad,need,path){
  const target=RoleProfiles.profiles.find(r=>r.id===need.profile);if(!target)return [];
  return squad.flatMap(player=>{
   const profile=RoleProfiles.current(player,path),p=RoleProfiles.promotion(player,profile);
   // A squad gap cannot silently choose a different career for the player.
   // Use the same saved/default profile and promotion as Player Development.
   return p&&target.classes.includes(p.code)?[{player,kind:'promotion',code:p.code,nextCode:p.nextCode}]:[];
  }).slice(0,3);
 }
 function analyse(squad,opponents,options={}){
  const own=packages(squad),rows=[],needs=new Map();
  function need(id,title,skill,required,club,why,profile,keeperOnly=false){
   let n=needs.get(id);if(!n){n={id,title,skill,required,clubs:[],why,profile,keeperOnly};needs.set(id,n);}
   n.required=Math.max(n.required,required);if(!n.clubs.some(c=>c.id===club.id))n.clubs.push({id:club.id,name:club.name});
  }
  for(const club of opponents){
   const opposing=packages(club.players,true),routes=own.complete.map(p=>matchup(p,club));
   const families=[...new Set(routes.filter(r=>r.status!=='gated'&&r.pack.kind!=='olympic').map(r=>r.pack.kind))];
   const gaps=[],answers=[];
   for(const [kind,skill,title,profile] of [['cannon',K.strong,'Strong Goalkeeper','keeper'],['feint',K.reaction,'Goalkeeper Reaction','keeper'],['olympic',K.out,'Playing Out','aerial-keeper']]){
    const threat=[...opposing.complete].filter(p=>p.kind===kind).sort((a,b)=>b.level-a.level)[0];if(!threat)continue;
    const candidates=own.available.filter(keeper).filter(p=>rank(p,skill)>=threat.level);
    answers.push({kind,threat,skill,required:threat.level,players:candidates,
     partial:own.available.filter(keeper).filter(p=>rank(p,skill)>0&&rank(p,skill)<threat.level)});
    if(!candidates.length){gaps.push('No '+title+' '+threat.level+' goalkeeper option');
     need('defend-'+kind,'Develop '+title,skill,threat.level,club,
      'A matching level removes neutral nominal attempts for this direct skill. Delivery denial is a separate formation answer.',profile,true);}
   }
   const aerial=opposing.complete.filter(p=>p.kind==='aerial');
   if(aerial.length){
    const options=own.available.filter(p=>keeper(p)&&learned(p,K.out)>0||!keeper(p)&&learned(p,K.head)>0);
    answers.push({kind:'aerial',threat:aerial.sort((a,b)=>b.level-a.level)[0],skill:K.out,required:1,players:options,partial:[],conditional:true});
    if(!options.length){gaps.push('No learned aerial answer');need('defend-aerial','Add an aerial defensive answer',K.out,1,club,
     'Playing Out contests the cross; aerial defenders contest the receiver. Neither guarantees stopping a header.','aerial-keeper');}
   }
   const ordinaryProviders=own.available.filter(p=>!keeper(p)),bestPassing=Math.max(0,...ordinaryProviders.map(p=>p.attributes?.[1]||0));
   const opposingDefence=Math.max(0,...club.players.filter(p=>!keeper(p)).map(p=>p.attributes?.[2]||0));
   if(own.complete.some(p=>p.kind!=='olympic')&&!own.available.some(p=>learned(p,K.layoff)||learned(p,K.long))&&opposingDefence>bestPassing)need('supply-skill','Add a skill-based delivery alternative',K.layoff,1,club,'Our supply relies on ordinary Passing and their outfield raw Defence exceeds our best outfield raw Passing. Position may avoid interception; a skill pass adds an independent-potential delivery option.','playmaker');
   const long=club.players.filter(p=>learned(p,K.long)>0);
   if(long.length)answers.push({kind:'long',threat:{actor:long[0],level:Math.max(...long.map(p=>learned(p,K.long))),provider:null},skill:K.intercept,required:1,players:own.available.filter(p=>!keeper(p)&&rank(p,K.intercept)>0),partial:[],conditional:true});
   if(long.length&&!own.available.some(p=>!keeper(p)&&rank(p,K.intercept)>0)){
    gaps.push('No Long Pass skill-counter option');need('long-counter','Add a Long Pass counter',K.intercept,1,club,
     'Interception talent counters Long Pass. Layoff Pass instead needs native delivery-square and receiver coverage.','screen');
   }
   const gated=routes.filter(r=>r.status==='gated'&&r.pack.kind!=='olympic');
   const ordinary=routes.filter(r=>r.pack.kind==='ordinary');
   const bestAccuracy=Math.max(0,...ordinary.map(r=>r.pack.level));
   const keeperDefence=Math.max(0,...club.players.filter(keeper).map(p=>p.attributes?.[2]||0));
   if(ordinary.length&&keeperDefence>bestAccuracy){
    let alternative=false;
    for(const kind of ['cannon','feint']){
     const test=matchup({kind,level:3},club);if(test.status!=='contest')continue;
     alternative=true;
     // Existing finishers get one upgrade recommendation below, not a duplicate
     // recommendation to recruit the same skill as a new route.
     if(routes.some(r=>r.pack.kind===kind))continue;
     need('attack-'+kind,'Consider an alternate '+names[kind]+' route',K[kind],test.counterLevel+1,club,
      'Our highest raw Accuracy is below this roster’s strongest goalkeeper raw Defence. A skill finish uses independent potential; compare this alternative against its specific counter, delivery and actual rolls.',kind==='cannon'?'cannon':'shooter');
    }
    if(!alternative&&!families.includes('aerial'))need('attack-aerial','Consider a cross-and-header alternative',K.head,1,club,
     'Ordinary shooting faces stronger raw goalkeeper Defence and both direct skill families meet strong counters. Compare an aerial package with its crossing support and Playing Out coverage.','aerial-target');
   }
   for(const kind of ['cannon','feint']){
    const stopped=gated.filter(r=>r.pack.kind===kind);
    if(!stopped.length)continue;
    const required=Math.max(...stopped.map(r=>r.counterLevel))+1;
    if(required<=3&&!routes.some(r=>r.pack.kind===kind&&r.status==='contest'))need('upgrade-'+kind,'Upgrade existing '+names[kind]+' past the counter',K[kind],required,club,
     'The current finisher has no neutral attempts against the strongest roster counter. The next useful level crosses that gate; another route can still improve flexibility.',kind==='cannon'?'cannon':'shooter');
   }
   if(gated.length){
    const other=gated[0].pack.kind==='cannon'?'feint':'cannon',skill=K[other];
    const hypothetical=matchup({kind:other,level:3},club);
    if(!families.includes(other)&&hypothetical.status==='contest')need('attack-'+other,'Add an alternate '+names[other]+' route',skill,
     hypothetical.counterLevel+1,club,'An existing finishing skill is gated by this opponent’s roster counter. Add a route that uses a different counter; preserve its delivery partner.',other==='cannon'?'cannon':'shooter');
   }
   if(gated.length&&!families.includes('aerial')&&!['cannon','feint'].some(kind=>families.includes(kind)||matchup({kind,level:3},club).status==='contest'))need('attack-aerial','Add a cross-and-header alternative',K.head,1,club,'The direct finishing skills face strong matching counters. Preserve a crossing provider and compare an aerial alternative in the native planner.','aerial-target');
   const fieldCover=own.available.filter(p=>!keeper(p)).sort((a,b)=>(b.attributes?.[2]||0)-(a.attributes?.[2]||0)).slice(0,3);
   const flankThreats=club.players.filter(p=>has(p,['LM','RM','LF','RF']));
   const flankAnswers=own.available.filter(p=>has(p,['LD','RD']));
   if(flankThreats.length&&!flankAnswers.length)need('flank-counter','Add a flank skill-suppression option',null,1,club,'Opposing flank specialists provide wing access. LD/RD add adjacent skill-potential suppression and flank recovery; compare the relevant side and retain central coverage.','flank-cover');
   const gkRequirements=answers.filter(a=>!a.conditional);
   const allKeeperAnswers=!gkRequirements.length||own.available.filter(keeper).some(p=>gkRequirements.every(a=>rank(p,a.skill)>=a.required));
   if(!allKeeperAnswers&&gkRequirements.length>1)gaps.push('No single goalkeeper covers all these skill gates; choose field denial or a counter tradeoff');
   rows.push({club,routes,families,answers,gaps,allKeeperAnswers,opposing,
    fieldCover,flankThreats,flankAnswers,gatedFamilies:[...new Set(gated.map(r=>r.pack.kind))]});
  }
  // Dependencies are identities, not just role totals. A substitute only counts
  // when a full alternative package survives that player's absence.
  const fragility=[];
  const families=[...new Set(own.complete.filter(p=>p.kind!=='olympic').map(p=>p.kind))];
  const signature=p=>p.kind+'|'+p.supply;
  const signatures=[...new Set(own.complete.filter(p=>p.kind!=='olympic').map(signature))];
  for(const p of own.available){
   const lost=signatures.filter(key=>!own.complete.some(q=>signature(q)===key&&q.actor.id!==p.id&&q.provider?.id!==p.id)).map(key=>{const [kind,supply]=key.split('|');return names[kind]+' + '+supply;});
   if(lost.length)fragility.push({player:p,lost});
  }
  for(const p of own.available){
   const dependencies=new Map();
   for(const r of rows)for(const answer of r.answers){
    if(answer.players.length!==1||answer.players[0].id!==p.id)continue;
    const label=names[answer.kind]+(answer.conditional?' defensive option':' counter '+answer.required);
    if(!dependencies.has(label))dependencies.set(label,new Set());dependencies.get(label).add(r.club.id);
   }
   if(dependencies.size){let entry=fragility.find(f=>f.player.id===p.id);if(!entry){entry={player:p,lost:[]};fragility.push(entry);}for(const [label,clubs] of dependencies)entry.lost.push(label+' against '+clubs.size+' opponent'+(clubs.size===1?'':'s'));}
  }
  for(const missing of own.incomplete){
   if(own.complete.some(p=>p.kind===missing.kind))continue;
   const id='supply-'+missing.kind;if(needs.has(id))continue;
   needs.set(id,{id,title:'Supply for '+names[missing.kind],skill:missing.kind==='aerial'?null:K.layoff,required:1,
    clubs:opponents.map(c=>({id:c.id,name:c.name})),why:missing.actor.name+' has the finish but lacks a distinct '+missing.need+'.',
    profile:missing.kind==='aerial'?'wide-creator':'playmaker'});
  }
  const priorities=[...needs.values()].map(n=>({...n,returning:squad.filter(p=>!available(p)&&(n.skill?rank(p,n.skill)>=n.required&&(!n.keeperOnly||keeper(p))&&(!(n.skill===K.strong||n.skill===K.out)||keeper(p)):n.id==='flank-counter'&&has(p,['LD','RD']))),prospects:options.prospects===false?[]:n.skill?prospects(squad,n.skill,n.required,n.keeperOnly):promotionProspects(squad,n,options.path)}))
   .sort((a,b)=>Number(a.returning.length>0)-Number(b.returning.length>0)||b.clubs.length-a.clubs.length||
    Math.min(Infinity,...a.prospects.filter(p=>p.kind!=='queued').map(p=>p.days??Infinity))-Math.min(Infinity,...b.prospects.filter(p=>p.kind!=='queued').map(p=>p.days??Infinity))||a.id.localeCompare(b.id));
  return {own,rows,families,fragility,priorities,names,keepers:own.available.filter(keeper)};
 }
 return {analyse,packages,matchup,prospects,promotionProspects,learned,rank,names};
})();
if(typeof module!=='undefined'&&module.exports)module.exports=RosterFlexibility;
