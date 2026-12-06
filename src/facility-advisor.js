'use strict';
// Fast marginal comparisons of the next native half-star step. Read-only.
const FacilityAdvisor=(()=>{
 const groups={base:['gk','df','mf','fw','reservers'],scout_center:['deep_scout','wide_scout'],junior_school:['junior_exp','junior_param'],infirmary:['medic','massagist']};
 const seats=[100,500,1000,2000,5000,10000,20000,30000,45000,60000,80000];
 const add=(a,b)=>({cash:a.cash+b.cash,glory:a.glory+b.glory});
 function analyse(data,save,plan,focus='balanced'){
  const levels=save.facilities?.improvements||{},players=save.players||[],quotes=new Map((data.facility_upgrades||data.investments||[]).map(q=>[q.id,q]));
  const young=players.filter(p=>p.age>=16&&p.age<=20),injured=players.filter(p=>p.health?.injured),fit=players.filter(p=>!p.health?.injured);
  const developing=players.filter(p=>p.level<100&&p.age<35),aging=players.filter(p=>p.age>=29),gapCount=(plan.needs||[]).length;
  const prospects=new Set((plan.needs||[]).flatMap(n=>(n.prospects||[]).map(a=>a.player?.id)).filter(id=>id!=null));
  const growth=p=>(FTAGRules.experienceRate(p)??.5)*(p.age<=23?1.6:p.age<29?1:p.age<=32?.6:.3)
   *(p.health?.injured?.35:1)*(prospects.has(p.id)?1.4:1);
  const growthOrder=ps=>[...ps].sort((a,b)=>growth(b)-growth(a)||a.age-b.age);
  const fitCategories=['G','D','M','F'].map(c=>({category:c,players:fit.filter(p=>ClubAdvisor.category(p)===c)}));
  const thin=fitCategories.filter(c=>c.players.length>0&&c.players.length<=({G:1,D:3,M:2,F:2})[c.category]);
  const recruitHold=(plan.recruits||[]).reduce((a,t)=>add(a,t.cost),{cash:0,glory:0});
  // The shared plan already protects renewals, reserves and proposed recruits.
  const budget={...plan.budget},candidates=[];
  const priority=kind=>focus==='development'?(kind==='development'?1.5:.8):focus==='performance'?(kind==='recovery'?1.5:kind==='development'?.7:1):1;
  const names=ps=>ps.slice(0,3).map(p=>p.name);
  for(const q of quotes.values()){
   if(q.current>=10)continue;
   let score=0,reason='',beneficiaries=[],kind='development';
   const cohort=['gk','df','mf','fw'].includes(q.id)?developing.filter(p=>ClubAdvisor.category(p)===({gk:'G',df:'D',mf:'M',fw:'F'})[q.id]):[];
   if(cohort.length){
    const weight=cohort.reduce((n,p)=>n+growth(p),0);
    score=weight>0?10+weight*7:0;beneficiaries=names(growthOrder(cohort));
    const slowed=cohort.filter(p=>(FTAGRules.experienceRate(p)??1)<.6).length,priority=cohort.filter(p=>prospects.has(p.id)).length;
    reason=`${cohort.length} ${q.id==='gk'?'goalkeeper':q.id==='df'?'defender':q.id==='mf'?'midfielder':'forward'}${cohort.length===1?'':'s'} can gain match XP. ${slowed?`${slowed} already receive only 10–30% of ordinary XP because of their level and giftedness. `:''}${priority?`${priority} can help fill an identified tactical gap. `:''}Value reflects native XP slowdowns and useful development years; playing time is still required.`;
   }else if(q.id==='junior_exp'){
    const eligible=young.filter(p=>p.level<100),weight=eligible.reduce((n,p)=>n+growth(p)*Math.min(1,(21-p.age)/2),0);
    score=weight?16+weight*10:0;beneficiaries=names(growthOrder(eligible));
    reason=eligible.length?`${eligible.length} developing players are within the 16–20 age window. Players nearing 21 have less time left to use this bonus; giftedness slowdowns reduce its marginal XP return.`:'No developing player is in the 16–20 age window; wait for eligible youth.';
   }else if(q.id==='reservers'){
    const bench=Math.max(0,players.length-11),weight=developing.reduce((n,p)=>n+growth(p),0)*bench/Math.max(1,players.length);
    score=weight?8+weight*4:0;beneficiaries=names(growthOrder(developing));
    reason=bench?'Helps developing players who miss matches. This estimate discounts level-capped players and giftedness slowdowns; current selection is unknown, so prefer position coaching when these players already play regularly.':'There is little developing reserve depth to benefit.';
   }else if(q.id==='massagist'){
    kind='recovery';score=fit.length?18+Math.min(3,injured.length)*12+(fit.length<14?22:0)+Math.min(4,fit.filter(p=>p.energy<70).length)*3+Math.min(4,gapCount)*3+thin.length*6:0;
    beneficiaries=names(thin.flatMap(c=>c.players).length?thin.flatMap(c=>c.players):fit);reason=`${injured.length} players are injured; ${fit.length} are available. ${thin.length?`${thin.map(c=>({G:'Goalkeeping',D:'Defensive',M:'Midfield',F:'Attacking'})[c.category]).join(', ')} cover is thin. `:''}Preventing further injuries protects the remaining options; it does not heal existing injuries or restore fatigue.`;
   }else if(q.id==='medic'){
    kind='recovery';score=players.length?12+Math.min(3,injured.length)*4+(fit.length<14?8:0):0;
    reason='Reduces the severity of future injuries. It will not bring currently injured players back sooner.';
   }else if(q.id==='junior_school'){
    score=20+aging.length*3+(young.length<3?12:0);
    reason=`${aging.length} players are aged 29 or over and ${young.length} are 20 or younger. Better future graduates support squad renewal; they cannot solve this week's role gaps.`;
   }else if(q.id==='junior_param'){
    score=14+(aging.length>3?8:0);reason='Improves future graduates rather than existing players. Prefer youth XP when several eligible youngsters already need development.';
   }else if(q.id==='deep_scout'||q.id==='wide_scout'){
    kind='recruitment';score=gapCount?12+Math.min(4,gapCount)*4:5;
    reason=gapCount?`${gapCount} tactical needs are identified. ${q.id==='deep_scout'?'Younger targets can offer longer development value.':'A larger search pool can reveal more role options.'} Buying a suitable player still needs a separate budget.`:'No urgent tactical need justifies expanding searches ahead of squad development.';
   }else if(q.id==='stadium'){
    kind='income';const capacity=seats[q.current],fans=save.resources?.fans;
    score=Number.isFinite(fans)&&fans>capacity?18:0;
    reason=score?`${fans.toLocaleString()} supporters versus ${capacity.toLocaleString()} seats suggests demand for more capacity. Fans are a demand proxy, not a guarantee of attendance or profit.`:'Current supporter numbers do not justify more seats. Prioritize the squad before speculative capacity.';
   }else continue;
   let upgrade=q,followup=null,total={...q.cost};
   const parent=Object.keys(groups).find(k=>groups[k].includes(q.id));
   if(parent){
    const used=groups[parent].reduce((n,k)=>n+(levels[k]||0),0),capacity=(levels[parent]||0)*(parent==='base'?5:2);
    if(used+1>capacity){
     const building=quotes.get(parent);
     if(!building||building.current>=10)continue;
     upgrade=building;followup=q;total=add(building.cost,q.cost);
     reason=`${building.name} has no free staff capacity. ${reason}`;
    }
   }
   const affordable=!plan.renewalShortfall&&ClubAdvisor.canAfford(budget,total);
   const burden=total.cash/Math.max(1000,budget.cash)+total.glory/Math.max(5,budget.glory);
   const xpImpact=q.xp_bonus_delta==null?1:q.xp_bonus_delta/20;
   const rank=score*xpImpact*priority(kind)/(1+q.current*.12)/(1+Math.sqrt(burden)*.35);
   candidates.push({id:q.id,upgrade,followup,total,kind,score,rank,reason,beneficiaries,affordable,
    shortfall:{cash:Math.max(0,total.cash-budget.cash),glory:Math.max(0,total.glory-budget.glory)}});
  }
  candidates.sort((a,b)=>b.rank-a.rank||a.id.localeCompare(b.id));
  const useful=candidates.filter(c=>c.score>0),ready=useful.filter(c=>c.affordable),next=ready[0]||useful[0]||null;
  const seen=new Set(next?[next.upgrade.id]:[]);
  const alternatives=useful.filter(c=>c!==next&&(!ready.length||c.affordable)).filter(c=>{if(seen.has(c.upgrade.id))return false;seen.add(c.upgrade.id);return true;}).slice(0,2);
  return {next,alternatives,candidates,budget,recruitHold,reserve:plan.reserve,renewalSpend:plan.renewalSpend,renewalShortfall:plan.renewalShortfall,
   injured:injured.length,fatigued:fit.filter(p=>p.energy<70).length,young:young.length,hold:!next||!next.affordable,focus};
 }
 return {analyse};
})();
const facilityAdvisorState={tab:'recommendations',focus:'balanced',planning:null};
function facilities(){
 const m=facilityAdvisorState;
 const tabs=`<div class="segments club-overview-tabs" role="tablist" aria-label="Stadium and facilities"><button role="tab" aria-selected="${m.tab==='recommendations'}" data-facilities-view="recommendations" class="${m.tab==='recommendations'?'active':''}">Recommendations</button><button role="tab" aria-selected="${m.tab==='editor'}" data-facilities-view="editor" class="${m.tab==='editor'?'active':''}">Edit levels</button></div>`;
 if(m.tab==='editor')return facilitiesEditor().replace('<form id="facilities-form">',tabs+'<form id="facilities-form">');
 return heading('CLUB DEVELOPMENT','Stadium & facilities','Choose the next investment for this squad. Advice does not change your save.')+tabs+facilityAdvisorWorkspace();
}
function facilityAdviceCard(c,primary=false){
 const q=c.upgrade;
 if(!primary)return `<article class="fa-alternative"><div><h4>${esc(q.name)}${c.followup?' → '+esc(c.followup.name):''}</h4><p>${esc(c.followup?.benefit||q.benefit)}</p></div><strong>${esc(clubMoney(c.total))}</strong></article>`;
 return `<article class="ca-panel ca-recommended"><span class="eyebrow">${c.affordable?'RECOMMENDED NEXT':'SAVE TOWARD'}</span><h2>${esc(q.name)} · ${q.current/2} → ${(q.current+1)/2} stars</h2><strong>${esc(clubMoney(q.cost))} estimated</strong><p>${esc(c.reason)}</p>${c.followup?'':`<p>${esc(q.benefit)}</p>`}${c.followup?`<p><strong>Then ${esc(c.followup.name)} · ${esc(clubMoney(c.followup.cost))}</strong><br>Combined budget needed: ${esc(clubMoney(c.total))}. ${esc(c.followup.benefit)}</p>`:''}${c.beneficiaries.length?`<p class="muted">${c.kind==='recovery'?'Protects options including':'Development examples'}: ${esc(c.beneficiaries.join(', '))}.</p>`:''}${!c.affordable?`<p class="ca-caution">${c.shortfall.cash||c.shortfall.glory?'Needs another '+esc(clubMoney(c.shortfall))+' beyond protected funds.':'Wait until outstanding renewals are funded.'}</p>`:''}</article>`;
}
function facilityAdvisorWorkspace(){
 const m=clubAdvisorState;
 if(m.original!==state.original||m.loading)return '<section class="card ca-loading" role="status">Assessing facilities, roster needs and protected funds…</section>';
 if(m.error)return `<section class="card"><h2>Could not assess facilities</h2><p>${esc(m.error)}</p><button class="button" id="fa-retry">Try again</button></section>`;
 if(!m.data)return '<section class="card" role="status">Preparing facility advice…</section>';
 clubAdvisorEnsureProfiles();
 // Include the already-reserved upgrade in its own available allocation, while
 // continuing to protect funded recruitment and renewals. Never charge twice.
 const plan={...m.plan,budget:{cash:m.plan.budget.cash+(m.plan.projectFunded?m.plan.project.cost.cash:0),glory:m.plan.budget.glory+(m.plan.projectFunded?m.plan.project.cost.glory:0)}};
 const p=FacilityAdvisor.analyse(m.data,state.original,plan,facilityAdvisorState.focus);
 const allocated=m.plan.projectAutomatic&&m.plan.projectFunded?p.candidates.find(c=>c.id===m.plan.project.id&&c.affordable):null;
 if(allocated){p.next=allocated;p.hold=false;p.alternatives=p.candidates.filter(c=>c.id!==allocated.id&&c.score>0&&c.affordable).slice(0,2);}
 const budgetRow=(label,c)=>`<div><dt>${label}</dt><dd>${esc(clubBalance(c))}</dd></div>`;
 return `<section class="card ca-workspace fa-workspace"><div class="ca-toolbar"><label>Prioritize <select id="fa-focus" aria-label="Facility recommendation priority">${[['balanced','Balanced'],['performance','Match availability'],['development','Development']].map(([v,n])=>`<option value="${v}" ${p.focus===v?'selected':''}>${n}</option>`).join('')}</select></label><button class="text-button" id="fa-reload">Reload save & reassess</button></div>${dirtyCount()?'<p class="ca-caution">Advice uses saved levels, roster and balances. Staged editor changes are excluded.</p>':''}<div class="ca-main-grid"><div>${p.hold?`<h2>${p.renewalShortfall?'Protect player contracts first':p.next?'Keep funds for the next useful upgrade':'Keep funds flexible'}</h2><p class="ca-intro">${p.renewalShortfall?'At least one retained player needs a renewal that is not funded.':p.next?'No useful upgrade fits the remaining cash and Glory after squad commitments.':'No supported next upgrade has a clear benefit for this squad.'}</p>`:''}${p.next?facilityAdviceCard(p.next,true):''}${p.alternatives.length&&!p.hold?`<div class="fa-alternatives"><h3>Other useful options</h3>${p.alternatives.map(c=>facilityAdviceCard(c)).join('')}</div>`:''}</div><aside class="ca-side"><section class="ca-panel"><h3>Upgrade budget</h3><strong>${esc(clubBalance(p.budget))}</strong><dl class="ca-budget">${budgetRow('Cash & Glory held back',p.reserve)}${budgetRow('Contract renewals',p.renewalSpend)}${budgetRow('Proposed recruitment',p.recruitHold)}</dl><p>Includes the planned upgrade and free funds after squad commitments. Future income is excluded.</p><button class="text-button" id="fa-budget">Review spending priorities →</button></section><section class="ca-panel"><h3>Team needs now</h3><p>${p.injured} injured · ${p.fatigued} available players below 70% energy · ${p.young} aged 16–20.</p>${p.fatigued?'<p>Fatigue needs rest or rotation; the physiotherapist only reduces injury risk.</p>':''}<p>Upgrade in game, save, then reload here.</p></section></aside></div><details class="ca-method"><summary>How these priorities are chosen</summary><p>Ranks the next half-star step using native giftedness XP slowdowns, remaining youth eligibility, level caps, tactical development prospects, thin cover, demand and cost. Capacity buildings include a follow-up staff budget. This is a fast heuristic, not a full-season simulation or guaranteed performance gain.</p><p>Costs and effects use standard game rules. Confirm the game's quote, especially with balance mods. Saved data does not establish future attendance, fixture congestion or which reserves will play.</p></details></section>`;
}
function bindFacilityAdvisor(){
 if(state.page!=='facilities')return;
 $$('[data-facilities-view]').forEach(b=>b.onclick=()=>{facilityAdvisorState.tab=b.dataset.facilitiesView;render();});
 if(facilityAdvisorState.tab!=='recommendations')return;
 if(clubAdvisorState.original!==state.original)void loadClubAdvisor();
 $('#fa-retry')?.addEventListener('click',()=>{void loadClubAdvisor(true);render();});
 $('#fa-reload')?.addEventListener('click',()=>loadSave(state.original.path,{preservePage:true}));
 $('#fa-focus')?.addEventListener('change',e=>{facilityAdvisorState.focus=e.target.value;clubAdvisorRecalculate();render();});
 $('#fa-budget')?.addEventListener('click',()=>{clubOverviewTab='advisor';clubAdvisorState.tab='budget';go('overview');});
}
