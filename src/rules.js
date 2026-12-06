/* Game mechanics: see docs/ALLOCATION.md. Ratios are editor recommendations. */
(function(root){
'use strict';
const names=['Accuracy','Passing','Defence','Control'];
const classCodes=['GK','DF','MF','FW','CD','RD','LD','SW','CM','RM','LM','DM','AM','CF','RF','LF'];
const classHelp={
 '?':'Tier 0 — no earned class or class abilities. The saved position category only guides tactical allocation.',
 G:'Basic goalkeeper (tier 1). Receives a 10% bonus to Defence and Control when defending the goal.',
 D:'Basic defender (tier 1). Intercepts shots crossing adjacent tiles. Does not receive the universal DF interception of adjacent passes.',
 M:'Basic midfielder (tier 1). Can move two tiles without the ball in one action; movement with the ball remains one tile.',
 F:'Basic forward (tier 1). Can still act after an unsuccessful shot. Motivation lasts for 7 actions.',
 GK:'Universal goalkeeper (tier 2). Receives a 50% bonus to Defence and Control when defending the goal. Defence contests shots; Control supports aerial contests.',
 DF:'Universal defender (tier 2). Intercepts both shots and passes crossing adjacent tiles. Defence supports these interceptions and ordinary tackles.',
 MF:'Universal midfielder (tier 2). Can move two tiles with or without the ball in one action, anywhere on the pitch.',
 FW:'Universal forward (tier 2). Can still act after an unsuccessful shot. Motivation lasts one action longer. Gains 30% Control during the opponent’s turn and can move two tiles without the ball.',
 CD:'Central defender. Automatically attempts a tackle whenever an opponent with the ball moves onto a neighbouring tile, including after a successful dribble. Defence powers the automatic challenge.',
 RD:'Right defender. Lowers a neighbouring opponent’s skill Potential and can move three tiles in a straight line along the flank, with or without the ball.',
 LD:'Left defender. Lowers a neighbouring opponent’s skill Potential and can move three tiles in a straight line along the flank, with or without the ball.',
 SW:'Sweeper. Intercepts shots crossing adjacent tiles. Automatically tries to occupy a tile opposite the ball when the ball is in his half. Defence supports the shot interception.',
 CM:'Central midfielder. Gains 30% Passing, can perform Pressing without spending an action, and can move two tiles without the ball.',
 RM:'Right midfielder. Can perform Pressing without spending an action and move four tiles in a straight line along the flank, with or without the ball.',
 LM:'Left midfielder. Can perform Pressing without spending an action and move four tiles in a straight line along the flank, with or without the ball.',
 DM:'Defensive midfielder. Intercepts passes within two tiles. Gains 50% Defence when intercepting a pass crossing his own tile, an extra Interception talent level, and two-tile movement without the ball.',
 AM:'Attacking midfielder. Opponents intercept his passes with reduced Defence. The distance penalty on ordinary shots is halved. False Kick pulls one opponent towards him without spending an action.',
 CF:'Centre forward. Automatically moves one tile closer to goal at the start of each turn when space is available. Gains an extra Head play talent level.',
 RF:'Right forward. Can use Break In from the opponent’s corner tile without spending an action. Can move two tiles with or without the ball.',
 LF:'Left forward. Can use Break In from the opponent’s corner tile without spending an action. Can move two tiles with or without the ball.'
};
const attributeHelp=[
 'Accuracy contests Defence on normal shots. Distance and position affect the outcome. Cannon Shot has its own skill potential; increasing Accuracy does not raise that potential.',
 'Passing contests interception Defence on ordinary passes and supports crosses. Long Pass, Layoff Pass and Olympic Kick use skill potential rather than ordinary Passing.',
 'Defence contests Control on normal tackles, blocks shots and intercepts passes. Defensive class abilities can add automatic challenges or positional bonuses.',
 'Control protects against normal tackles, supports dribbling and Break In, and matters in aerial receiving and finishing. Rainbow Feint uses its own skill potential.'
];
const giftedHelp='Giftedness (0–5 stars) affects experience progression and skill potential. It does not grant extra attribute points per level. Every player has 20 points at level 1 and gains 3 per level, up to level 100. Campaign rules can affect progression.';
const skillHelp={
 skill_avoid_trick:'Rainbow Feint lifts the ball over a nearby opponent. Its potential is independent of Control. Reaction counters it; Control still protects possession after the move.',
 skill_roll_up:'Slide Tackle uses skill potential to steal the ball and can earn an additional action. Defence still supports ordinary tackles, blocks and interceptions.',
 skill_pass_forward:'Layoff Pass moves the receiver into a nearby open position and can provide an extra action when an opponent is in the passing path. Cover its delivery and receiving squares. The Interception talent does not counter Layoff Pass. Ordinary Passing does not raise its skill potential.',
 skill_far_pass:'Long Pass reaches distant teammates using skill potential. Interception counters it. Passing remains useful for ordinary passes and crosses.',
 skill_kick_forward:'Nutmeg advances through an opponent and boosts the next action after success. It uses skill potential; Control remains useful for Break In and retaining the ball.',
 skill_cannon_kick:'Cannon Shot shoots along a clear straight or diagonal line, with the goalkeeper as its interceptor. Strong Goalkeeper counters it. Accuracy does not increase its potential, but supports normal fallback shots.',
 skill_corner_maple:'Olympic Kick attempts to score directly from a corner. Playing Out counters it. It uses skill potential rather than ordinary Passing.',
 skill_head_play:'Head play improves aerial contests, headed finishes and interceptions of lofted balls. Centre forwards gain an additional level. Control is useful in aerial play; Accuracy remains relevant to ordinary shots.',
 skill_intercept:'Interception counters Long Pass. Layoff Pass needs delivery-square and receiver coverage. It does not replace Defence for ordinary interceptions. Defensive midfielders can receive an additional level in their zone.',
 skill_reaction:'Reaction counters Rainbow Feint. Defence is still needed for normal tackles, interceptions and blocks.',
 skill_out_gk:'Playing Out helps the goalkeeper contest crosses and counters Olympic Kick. Keep Control for aerial challenges and Defence for ordinary shots.',
 skill_strong_gk:'Strong Goalkeeper counters Cannon Shot. Keep Defence for ordinary shots and Control for aerial challenges.',
 skill_throw_in:'Throwing in increases throw-in range: two extra tiles at level 1, then another tile per additional level.',
 skill_throw_in_old:'Legacy Throwing in. Increases throw-in range; preserved under its original save identifier.'
};
// ACC, PAS, DEF, CTR. Zero weight reserves only the required minimum of 1.
const roles={
 keeper:{name:'Shot stopper',w:[1,10,64,25],why:'Defence for shots; Control for crosses and aerial challenges.'},
 aerialKeeper:{name:'Aerial goalkeeper',w:[1,10,49,40],why:'More Control for cross challenges, while retaining shot-stopping Defence.'},
 defender:{name:'Ball-winning defender',w:[1,15,66,18],why:'Defence for normal tackles, automatic challenges and interceptions.'},
 outlet:{name:'Defensive distributor',w:[1,33,49,17],why:'Defence leads; Passing provides a reliable outlet after winning possession.'},
 midfielder:{name:'Playmaker',w:[8,52,17,23],why:'Passing for ordinary distribution, with Control to keep possession.'},
 ballWinner:{name:'Ball-winning midfielder',w:[3,29,47,21],why:'Defence for winning and intercepting; Passing to restart attacks.'},
 winger:{name:'Flank carrier',w:[14,28,10,48],why:'Control for carrying and Break In; Passing for delivery.'},
 crosser:{name:'Wide creator',w:[7,49,12,32],why:'Passing for crosses and ordinary delivery; Control protects the ball.'},
 creator:{name:'Attacking creator',w:[25,43,5,27],why:'Passing uses the AM interception advantage; Accuracy retains a normal-shot threat.'},
 scorer:{name:'Attacking scorer',w:[52,19,3,26],why:'Accuracy uses reduced AM shooting-distance penalties; Control supports possession.'},
 distance:{name:'Long-range shooter',w:[1000000,19,0,26],why:'Maximizes Accuracy for normal shots using the AM distance advantage: all spare points go to Accuracy up to 300, then to Passing and Control. Defence stays at 1.'},
 finisher:{name:'Normal-shot finisher',w:[65,0,2,23],why:'Accuracy for normal shots, with Control to retain possession near goal.'},
 defensiveForward:{name:'Defensive forward',w:[60,0,28,12],why:'Accuracy leads for normal finishing; Defence is the secondary priority for winning the ball high up the pitch. Control supports possession, and Passing stays at the minimum of 1.'},
 aerial:{name:'Aerial target',w:[32,0,3,55],why:'Control for aerial receiving and finishing, alongside the Head play talent and CF bonus.'},
 inside:{name:'Inside forward',w:[39,0,3,42],why:'Control for Break In and possession; Accuracy for the final normal shot.'},
 balanced:{name:'Balanced',w:[25,25,25,25],why:'An even allocation for general use; it deliberately sacrifices specialist strength.'}
};
const classRoles={'?':['balanced'],G:['keeper','aerialKeeper'],D:['defender','outlet'],M:['midfielder','ballWinner'],F:['finisher','inside','defensiveForward'],GK:['keeper','aerialKeeper'],DF:['defender','outlet'],CD:['defender','outlet'],RD:['defender','outlet'],LD:['defender','outlet'],SW:['defender','outlet'],DM:['ballWinner','outlet'],MF:['midfielder','ballWinner'],CM:['midfielder','ballWinner'],RM:['winger','crosser'],LM:['winger','crosser'],AM:['creator','scorer','distance'],FW:['finisher','inside','defensiveForward'],CF:['finisher','aerial','defensiveForward'],RF:['inside','crosser','defensiveForward'],LF:['inside','crosser','defensiveForward']};
function classInfo(p){
 const raw=p.className||classCodes[p.class],category=({GK:'G',DF:'D',MF:'M',FW:'F',CD:'D',RD:'D',LD:'D',SW:'D',CM:'M',RM:'M',LM:'M',DM:'M',AM:'M',CF:'F',RF:'F',LF:'F'})[raw]||'?';
 const earned=[...new Set((p.secondary_classes||[]).map(x=>String(x).toUpperCase()).filter(x=>classCodes.includes(x)))];
 if(p.class_star===0)return {tier:0,kind:'Untrained',label:'?',codes:['?'],category};
 if(p.class_star===1&&!earned.length)return {tier:1,kind:'Basic',label:category,codes:[category],category};
 const codes=earned.length?earned:[classCodes[p.class2]||raw||'?'];
 const kind=codes.every(x=>['GK','DF','MF','FW'].includes(x))?'Universal':codes.every(x=>!['GK','DF','MF','FW'].includes(x))?'Specialist':'Universal + specialist';
 return {tier:2,kind,label:codes.join(' / '),codes,category};
}
function classDescription(p){return classInfo(p).codes.map(x=>classHelp[x]||x).join(' ');}
const giftedThresholds=[[5,10,15],[15,25,30],[30,40,50],[50,60,70],[70,80,90],[90,95,98]];
function experienceRate(p){if(!Number.isInteger(p.giftedness)||!giftedThresholds[p.giftedness])return null;const [a,b,c]=giftedThresholds[p.giftedness];return p.level>=100?0:p.level>=c?.1:p.level>=b?.3:p.level>=a?.6:1;}
function levelHelp(p){if(p.giftedness==null)return 'Player level sets the attribute-point budget. Giftedness is unavailable in this campaign; experience follows its native progression rules.';const stars=Math.max(0,Math.min(5,p.giftedness||0)),[a,b,c]=giftedThresholds[stars],rate=p.level>=c?10:p.level>=b?30:p.level>=a?60:100;return `Level ${p.level}; giftedness ${stars} stars: ${rate}% of ordinary experience gains before other bonuses. At levels ${a}, ${b} and ${c}, this giftedness reduces experience gains to 60%, 30% and 10% respectively. Higher giftedness delays these slowdowns. Attribute points per level remain unchanged. Higher class and perk upgrades may grant additional levels.`;}
function budget(level){if(!Number.isInteger(level)||level<1||level>100)throw Error('Level must be a whole number from 1 to 100.');return 20+3*(level-1);}
function classList(p){const info=classInfo(p);if(info.tier<2)return [info.category==='?'?'?':info.category];const primary=p.className||classCodes[p.class],extra=info.codes;return [...new Set([...(extra.length?extra:[primary])])].filter(x=>classRoles[x]);}
function mix(list){return names.map((_,i)=>list.reduce((n,w)=>n+w[i],0)/list.length);}
function adapt(w,p){w=[...w];const active=id=>(p.skills||[]).some(s=>s.id===id&&s.level>0);const classes=classList(p);const changes=[];
 if(active('skill_cannon_kick')&&classes.some(c=>['FW','CF','RF','LF','AM'].includes(c))){const shift=w[0]*.45;w[0]-=shift;w[3]+=shift*.75;w[1]+=shift*.25;changes.push('Cannon Shot uses independent potential, so some Accuracy moves to possession and ordinary delivery.');}
 if(active('skill_far_pass')){const shift=w[1]*.25;w[1]-=shift;const target=classes.every(c=>['G','D','GK','DF','CD','RD','LD','SW','DM'].includes(c))?2:3;w[target]+=shift;changes.push('Long Pass reduces reliance on ordinary Passing; some points support the surrounding role.');}
 if(active('skill_head_play')&&classes.some(c=>['CF','FW','RF','LF'].includes(c))){const shift=w[0]*.2;w[0]-=shift;w[3]+=shift;changes.push('Head play favors additional aerial Control.');}
 if(active('skill_roll_up'))changes.push('Slide Tackle uses independent potential; Defence stays useful for automatic and ordinary challenges.');
 if(active('skill_avoid_trick'))changes.push('Rainbow Feint is independent of Control; Control remains useful after landing and for Break In.');
 if(!changes.length)changes.push('Current class abilities set the priorities; no active skill calls for an attribute substitution.');
 return {w,why:changes.join(' ')};
}
function presets(p){const cs=classList(p),base=mix(cs.map(c=>roles[classRoles[c][0]].w));const adaptive=adapt(base,p);const list=[{id:'adaptive',name:'Recommended',w:adaptive.w,why:`${cs.join(' + ')}. ${adaptive.why}`},{id:'versatile',name:'Class versatility',w:base,why:`Shares priorities across ${cs.join(' + ')}. Preserves ordinary actions across roles without relying on active skills.`}];
 for(const id of new Set(cs.flatMap(c=>classRoles[c])))list.push({id,...roles[id]});list.push({id:'balanced',...roles.balanced});
 const primary=p.className||cs[0];
 const defenders=['G','D','GK','DF','CD','RD','LD','SW','DM'],midfielders=['M','MF','CM','RM','LM'];
 const defensive=defenders.includes(primary)||cs.every(c=>defenders.includes(c));
 const midfield=midfielders.includes(primary)||cs.every(c=>midfielders.includes(c));
 return list.filter(r=>!defensive||!['scorer','distance','finisher','inside','defensiveForward'].includes(r.id)).map(r=>{
  if(['finisher','inside','aerial','defensiveForward'].includes(r.id)||(['F','FW','CF','RF','LF'].includes(primary)&&cs.every(c=>['F','FW','CF','RF','LF'].includes(c))&&r.id!=='crosser'))r={...r,w:[r.w[0],0,r.w[2],r.w[3]],why:r.why+' Passing stays at the minimum of 1; its points support the other role priorities.'};
  const minimum=defensive||(midfield&&!['scorer','distance','finisher','inside','aerial','defensiveForward'].includes(r.id))||['keeper','aerialKeeper','defender','outlet','ballWinner','creator'].includes(r.id)||(primary==='AM'&&r.id==='adaptive');
  if(!minimum)return r;
  return {...r,w:[0,...r.w.slice(1)],name:r.id==='balanced'?'Balanced support':r.name,why:(r.id==='balanced'?'Shares points across Passing, Defence and Control.':r.why)+' Accuracy is fixed at the minimum of 1; its points go to the remaining attributes.'};
 });
}
function allocate(total,weights){if(!Number.isInteger(total)||total<4||total>1200||weights.length!==4||weights.some(w=>!Number.isFinite(w)||w<0)||weights.every(w=>w===0)||total>4+299*weights.filter(w=>w>0).length)throw Error('Invalid allocation budget or priorities.');const v=[1,1,1,1];for(let left=total-4;left>0;left--){let best=-1;for(let i=0;i<4;i++)if(weights[i]>0&&v[i]<300&&(best<0||(v[i]-.5)/weights[i]<(v[best]-.5)/weights[best]))best=i;v[best]++;}return v;}
function normalize(values,total,w){const v=values.map(x=>Math.max(1,Math.min(300,Math.round(Number(x)||1))));let diff=total-v.reduce((a,b)=>a+b,0);while(diff){const candidates=[0,1,2,3].filter(i=>diff>0?v[i]<300:v[i]>1);candidates.sort((a,b)=>diff>0?(v[a]-.5)/w[a]-(v[b]-.5)/w[b]:w[a]-w[b]||v[b]-v[a]||a-b);if(!candidates.length)throw Error('No points available.');v[candidates[0]]+=Math.sign(diff);diff-=Math.sign(diff);}return v;}
function transfer(values,index,requested,total,w){const v=normalize(values,total,w);const target=Math.max(1,Math.min(300,total-3,Math.round(Number(requested)||1)));let delta=target-v[index];if(delta>0){const donors=[0,1,2,3].filter(i=>i!==index).sort((a,b)=>w[a]-w[b]||v[b]-v[a]||a-b);for(const i of donors){const n=Math.min(delta,v[i]-1);v[i]-=n;v[index]+=n;delta-=n;}}else if(delta<0){let left=-delta;v[index]-=left;const receivers=[0,1,2,3].filter(i=>i!==index).sort((a,b)=>w[b]-w[a]||a-b);for(const i of receivers){const n=Math.min(left,300-v[i]);v[i]+=n;left-=n;}v[index]+=left;}return v;}
const api={experienceRate,levelHelp,classCodes,classInfo,classDescription,names,classHelp,attributeHelp,giftedHelp,skillHelp,budget,classList,presets,allocate,normalize,transfer};
if(typeof module!=='undefined'&&module.exports)module.exports=api;else root.FTAGRules=api;
})(typeof window!=='undefined'?window:globalThis);
