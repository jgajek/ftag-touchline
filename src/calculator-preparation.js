'use strict';
function calculatorPreparationReason(){
 const c=calc.contactContext,t=c?.turn_state,ai=calc.nativeAiSnapshot;
 if(!c||!calc.drawSnapshot)return 'Read the match at kickoff to compare your squad and formation.';
 if(c.game.duration!==0||!t||t.period!==1||t.duration_base!==0||t.terminated||t.ball_age!==0||(c.restarts||[]).some(r=>r.phase))return 'Preparation comparisons are available before the first match action. During play, use move and substitution advice.';
 if(!['[true,false]','[false,true]'].includes(JSON.stringify(calc.drawSnapshot.human)))return 'Preparation comparisons require exactly one human team.';
 if(!ai||!ai.continuation_complete||ai.warnings?.length||ai.teams?.some(t=>t.armed||t.idea))return 'Refresh the match to read the opponent’s initial planning state.';
 if(c.restarts.some(r=>r.roster?.statistics?.trace?.kind!=='object'||r.roster.statistics.trace.value.length))return 'A match action has already occurred. Use live move and substitution advice.';
 return '';
}
function calculatorPreparationHumanSide(){return calc.preparation?.result.human_side??(calc.drawSnapshot?.human?.[1]?1:0);}
function calculatorPreparationTile(p,side=calculatorPreparationHumanSide()){
 if(!(p?.[1]>=0))return 'Bench';
 const x=side?11-p[1]:p[1],y=side?6-p[0]:p[0];
 return String.fromCharCode(65+x)+(y+1);
}
function calculatorPreparationClass(p){
 if(p.primary_class)return p.primary_class.toUpperCase();
 if(p.base_class)return p.base_class;
 const fields=calc.contactContext?.restarts?.[calculatorPreparationHumanSide()]?.roster?.players?.[p.manage_id]?.value||[];
 const value=key=>fields.find(([name])=>name===key)?.[1]?.value;
 return value('class_star')>0?(['GK','DF','MF','FW'][value('class')]||'General'):'General';
}
function calculatorPreparationNumber(v){return Number.isFinite(v)?Number(v.toFixed(1)).toLocaleString():'—';}
function calculatorPreparationScore(p){
 let text=p.score.join('–');const cup=p.cup_result;
 if(cup?.aggregate_score)text+=` · aggregate ${cup.aggregate_score.join('–')}`;
 if(cup?.penalty_score)text+=` · penalties ${cup.penalty_score.join('–')}`;
 if(cup?.qualified===0)text+=' · Advance';
 else if(cup?.qualified===1)text+=' · Eliminated';
 else if(cup?.part_count===2&&cup.part===0)text+=' · First leg';
 return text;
}
function calculatorPreparationManager(policy){
 const reserve=policy?.reserve_choice==='development'?' Prefer younger or underused reserves with a usable role fit; do not rotate merely to spend a substitution.':policy?.reserve_choice==='quality'?' Prefer the strongest eligible reserve for the outgoing player’s role once the required energy gain is met.':'';
 if(policy?.mode==='preserve')return 'Keep healthy starters on the pitch; replace injured players.';
 if(policy?.mode==='tactical_rest')return `Consider tactical substitutions; rest players below ${policy.below_energy} energy from minute ${policy.earliest_minute}, when a fresher substitute is available.${reserve}`;
 if(policy?.mode==='rest')return `Rest players below ${policy.below_energy} energy from minute ${policy.earliest_minute}, when a fresher substitute is available.${reserve}`;
 return 'Consider tactical substitutions alongside the available plays.';
}
function calculatorPreparationScoreTactics(policy){
 const rule=policy?.score_tactics;const search=policy?.conditional_search;
 const shots=policy?.possession_exit_review?' A stopped shot may still create a better position than leaving the carrier exposed.':'';
 const work=(search?` Use an expanded move search from minute ${search.after_minute} while ${search.when==='trailing'?'trailing':'drawing or trailing'}; resume the original search when the condition clears.`:'')+shots;
 if(!rule)return work;
 const style=calculatorSearchPriorities[rule.priority]?.label||rule.priority;
 return ` Switch to ${style} moves from minute ${rule.after_minute} while leading by at least ${rule.minimum_lead} goal${rule.minimum_lead===1?'':'s'}; otherwise use the original move style.`+work;
}
function calculatorPreparationTalk(payment,choice){
 const label={yell:'Yell',inspire:'Inspire',relax:'Relax',important:'Important'};
 if(!payment?.kind)return choice==='important'?'Continue Important':'No talk';
 if(payment.already_paid)return `${label[payment.kind]||payment.kind} · already paid`;
 return `${label[payment.kind]||payment.kind} · ${calculatorPreparationNumber(payment.cost)} ${payment.currency==='national_reputation'?'national reputation':'fame'}`;
}
function calculatorPreparationManagerEffects(manager){
 const e=manager?.kickoff_effects;if(!e)return '';
 const number=calculatorPreparationNumber,lines=[];
 if(e.kind==='yell')lines.push(`Applies Motivation to ${number(e.field_players)} field players and spends ${number(e.squad_energy_spent)} squad energy, including reserves.`);
 else if(e.kind==='important')lines.push(`Applies Motivation to ${number(e.field_players)} field players without an upfront energy drain. Uses the season’s Important talk and carries into the second half without another payment.`);
 else if(e.kind==='relax')lines.push('Reduces energy spent on actions, while reducing normal Motivation gains and skill potential.');
 else if(e.kind==='inspire'&&e.inspiration_range)lines.push(`Adds ${number(e.inspiration_range[0])}–${number(e.inspiration_range[1])} points to individual Motivation meters. The full Motivation bonus is not necessarily active immediately.`);
 const blocks=(e.goalkeeper_skill_blocks||[]).map(s=>`${s.player}: ${s.action==='feint'?'Rainbow Feint':s.action==='cannon'?'Cannon Shot':s.action}`);
 if(blocks.length)lines.push(`Current goalkeeper Motivation suppresses these direct-skill duels: ${blocks.join('; ')}. Reaching goal can change that state; ordinary shots remain threats.`);
 return lines.length?`<details class="calc-manager-effects"><summary>Kickoff talk tradeoffs</summary>${lines.map(line=>`<p>${esc(line)}</p>`).join('')}</details>`:'';
}
function calculatorPreparationPriorityControl(){
 if(calc.preparation?.result.selected?.strategy.policy.score_tactics||calc.preparation?.result.selected?.strategy.policy.conditional_search)return '';
 const priority=calc.preparation?.result.selected?.strategy.policy.priority;
 if(!calculatorSearchPriorities[priority]||priority===calc.searchPriority)return '';
 return `<button class="button subtle" id="calc-use-preparation-priority" ${calc.searchBusy?'disabled':''}>Use recommended priority</button>`;
}
function calculatorMatchPlanFields(context,side){
 const fields=context?.restarts?.[side]?.roster?.team_fields||[];
 return {name:fields.find(([k])=>k==='name')?.[1]?.value,country:fields.find(([k])=>k==='country')?.[1]?.value};
}
function calculatorMatchPlanClock(context){
 const t=context?.turn_state;
 return t?{period:t.period,time:(t.duration_base||0)+(context.game?.duration||0)}:null;
}
function calculatorMatchPlanBanner(){
 const p=calc.matchPlan;if(!p)return '';
 const policy=p.plan.policy,manager=p.manager;
 const side=p.currentSide??p.preparationSide??0;
 const checklist=p.lineup?.length?`<details><summary>Preparation checklist</summary><p class="muted">Starting XI · ${p.currentSide==null?'virtual setup; refresh the match to orient the squares':'squares oriented to your current side'}. Apply before kickoff; during play follow the next-decision advice.</p><ol class="calc-preparation-lineup calc-match-plan-checklist">${p.lineup.map(player=>`<li><span><strong>${esc(player.name)}</strong><small>${esc(calculatorPreparationClass(player))}</small></span><b>${esc(calculatorPreparationTile(player.placement,side))}</b></li>`).join('')}</ol>${p.benched?.length?`<p>Move to bench: ${p.benched.map(esc).join(', ')}.</p>`:''}</details>`:'';
 return `<section class="card calc-match-plan" role="status"><div><strong>Plan active for live advice · ${esc(p.clubs.human)} vs ${esc(p.clubs.opponent)}</strong><span class="calc-plan-next-step">Checks your turn + AI reply. Play one move, then refresh.</span><details class="calc-plan-instructions"><summary>Plan instructions &amp; starting XI</summary><p>${esc(calculatorSearchPriorities[p.requestedPriority||policy.priority]?.label||'Balanced')} plan · ${esc(calculatorSearchPriorities[policy.priority]?.label||'Balanced')} moves · Live advice always checks the native AI reply${policy.setpiece_route_review?' · Free-kick planning':''}${policy.corner_route_review?' · Corner defense':''}. ${esc(calculatorPreparationManager(p.plan.management))}${esc(calculatorPreparationScoreTactics(policy))}</p>${manager?`<p>Kickoff: ${esc(calculatorPreparationTalk(manager.kickoff))} · Interval: ${esc(calculatorPreparationTalk(manager.halftime,manager.halftime_choice))}</p>`:''}<p class="muted">Apply the recommended XI, formation and talks in the game. Recommend gives the next decision using the current match’s rolls.</p>${checklist}</details></div><button class="button subtle" id="calc-stop-match-plan" ${calc.searchBusy?'disabled':''}>Stop using plan</button></section>`;
}
function calculatorFollowMatchPlan(){
 if(calc.searchBusy)return;
 const campaign=calc.preparationMode==='campaign',saved=calc.preparationMode==='save',virtual=saved||campaign,model=campaign?calc.campaignPreparation:calc.savedPreparation;
 const r=virtual?model?.result?.advice:calc.preparation?.result;if(!r)return;
 const side=r.human_side??(calc.drawSnapshot?.human?.[1]?1:0);
 const home=campaign?model.capture.clubs[0]:saved?model.catalog.clubs.find(c=>c.id===model.draft.home):null;
 const away=campaign?model.capture.clubs[1]:saved?model.catalog.clubs.find(c=>c.id===model.draft.away):null;
 calc.matchPlan={plan:clone(r.selected.strategy),requestedPriority:r.priority||r.selected.strategy.policy.priority,scoringObjectives:clone(r.scoring_objectives||null),manager:clone(r.selected.manager||null),
  fixtureEpoch:virtual?null:(calc.fixtureEpoch||null),lineup:clone(r.lineup),benched:clone(r.benched||[]),preparationSide:r.human_side??0,
  clubs:{human:r.club,opponent:r.opponent,human_country:(virtual?home?.country:calculatorMatchPlanFields(calc.contactContext,side).country)||null,
   opponent_country:(virtual?away?.country:calculatorMatchPlanFields(calc.contactContext,1-side).country)||null},last:null};
 if(campaign&&model.result.observed_fixture){
  const f=model.result.observed_fixture;
  calc.matchPlan.scheduledFixture={...clone(f),setup:clone(f.human_home?model.capture.clubs:[...model.capture.clubs].reverse())};
 }
 calc.searchPriority=r.priority||r.selected.strategy.policy.priority;calc.recommendations=null;calc.preparation=null;
 calc.preparationMode=null;calc.panel='recommendations';render();
}
function calculatorCheckMatchPlan(live){
 const p=calc.matchPlan;if(!p)return;
 const human=live.draw_snapshot?.human,side=human?.[0]&&!human?.[1]?0:human?.[1]&&!human?.[0]?1:-1;
 const own=calculatorMatchPlanFields(live.contact_context,side),other=calculatorMatchPlanFields(live.contact_context,1-side);
 const clock=calculatorMatchPlanClock(live.contact_context),last=p.observedClock||p.last?.clock;
 const changed=side<0||own.name!==p.clubs.human||other.name!==p.clubs.opponent
  ||p.clubs.human_country&&own.country!==p.clubs.human_country||p.clubs.opponent_country&&other.country!==p.clubs.opponent_country;
 const fixtureChanged=p.fixtureEpoch&&live.fixture_epoch&&p.fixtureEpoch!==live.fixture_epoch;
 const scheduled=p.scheduledFixture,raw=live.fixture_observation?.raw,actual=live.scheduled_fixture;
 const scheduledChanged=scheduled&&(!raw||!actual||actual.competition!==scheduled.competition||actual.human_home!==scheduled.human_home
  ||JSON.stringify(actual.date)!==JSON.stringify(scheduled.date)||JSON.stringify(actual.round)!==JSON.stringify(scheduled.round)
  ||scheduled.setup.some((club,i)=>raw.setup?.[i]?.country!==club.country||raw.setup?.[i]?.id!==club.id)
  ||actual.weather!==scheduled.weather||JSON.stringify(actual.cup)!==JSON.stringify(scheduled.cup));
 const restarted=clock&&last&&(clock.period<last.period||clock.period===last.period&&clock.time<last.time);
 if(changed||restarted||fixtureChanged||scheduledChanged){calc.matchPlan=null;toast('Stopped following the plan: the match or clubs changed. Compare this match before choosing a plan.',true);}
 else{p.currentSide=side;p.observedClock=clock;if(live.fixture_epoch)p.fixtureEpoch=live.fixture_epoch;}
}
function calculatorMatchPlanAllowsEndTurn(p,captured,key){
 const clock=calculatorMatchPlanClock(captured.context),last=p.last;
 // Repeated captures retain their recommendation; a followed zero-time
 // end-turn cycle requests a legal play instead of another passive pass.
 if(!clock||!last||clock.period!==last.clock?.period||clock.time!==last.clock?.time)return true;
 if(key===last.key)return last.allowEndTurn!==false;
 return last.action!=='end_turn';
}
function bindCalculatorMatchPlanControls(){
 $('#calc-review-formation')?.addEventListener('click',()=>{
  if(calc.preparationMode==='campaign')evaluateCalculatorCampaignPreparation(true);
  else if(calc.preparationMode==='save')evaluateCalculatorSavedPreparation(true);
  else evaluateCalculatorPreparation(true);
 });
 $('#calc-follow-match-plan')?.addEventListener('click',calculatorFollowMatchPlan);
 $('#calc-stop-match-plan')?.addEventListener('click',()=>{if(!calc.searchBusy){calc.matchPlan=null;calc.recommendations=null;
  if(penaltyWorkspaceActive())readCalculatorPenaltyAdvice().then(()=>render());render();}});
}
function calculatorPreparationPanel(){
 const reason=calculatorPreparationReason(),r=calc.preparation?.result;
 const button=`<button class="button ${r?'subtle':'primary'}" id="calc-prepare" ${calc.searchBusy||reason?'disabled':''}>${calc.preparationBusy?'Comparing match plans…':r?'Compare again':'Compare match plans'}</button>`;
 if(!r)return `<section class="calc-preparation"><h3>Squad & formation</h3><p>${esc(reason||'Compare your current XI with alternative players, positions and match plans against this opponent. Leave the game at kickoff while the comparisons run.')}</p>${!reason?'<p class="muted">Several full matches are simulated. This can take about a minute.</p>':''}${button}</section>`;
 return calculatorPreparationResult(r,button);
}
function calculatorPreparationPitch(r){
 const changed=p=>JSON.stringify(p.placement)!==JSON.stringify(p.previous_placement)||p.primary_class!==p.previous_class;
 const players=r.lineup.map(p=>{
  const [across,forward]=p.placement,x=(Number(across)+.5)/7*100,y=(11.5-Number(forward))/12*100;
  const tile=calculatorPreparationTile(p.placement,r.human_side),previous=calculatorPreparationTile(p.previous_placement,r.human_side);
  const title=`${p.name} · ${calculatorPreparationClass(p)} · ${changed(p)?previous+' → ':''}${tile}`;
  return `<li class="${changed(p)?'changed':''}" style="--formation-x:${x.toFixed(4)}%;--formation-y:${y.toFixed(4)}%" title="${esc(title)}"><span class="calc-formation-marker" aria-hidden="true">${esc(calculatorPreparationClass(p)==='General'?'?':calculatorPreparationClass(p))}</span><span class="calc-formation-label"><strong>${esc(p.name)}</strong><small><b>${esc(tile)}</b>${changed(p)?' · changed':''}</small></span></li>`;
 }).join('');
 return `<figure class="calc-formation"><figcaption><span>Attack ↑</span><span>Recommended XI</span></figcaption><div class="calc-formation-field"><svg viewBox="0 0 350 600" preserveAspectRatio="none" aria-hidden="true"><defs><pattern id="preparation-grid" width="100" height="100" patternUnits="userSpaceOnUse"><rect width="100" height="100" fill="#286044"/><path d="M0 0h50v50H0zM50 50h50v50H50z" fill="#306c4b"/><path d="M0 0h100v100H0zM50 0v100M0 50h100" fill="none" stroke="#b6d6b2" stroke-opacity=".2"/></pattern></defs><rect width="350" height="600" fill="url(#preparation-grid)"/><rect x="0" y="450" width="350" height="150" fill="#6192c5" opacity=".17"/><g fill="none" stroke="#e1ead2" stroke-width="1.5" opacity=".85"><rect x="1" y="1" width="348" height="598"/><path d="M0 300h350M75 0v100h200V0M125 0v42h100V0M75 600V500h200v100M125 600v-42h100v42"/><circle cx="175" cy="300" r="45"/><circle cx="175" cy="300" r="2"/><path d="M0 12a12 12 0 0 0 12-12M338 0a12 12 0 0 0 12 12M0 588a12 12 0 0 1 12 12M338 600a12 12 0 0 1 12-12"/></g></svg><ol class="calc-preparation-lineup calc-formation-players" aria-label="Recommended starting formation for ${esc(r.club)}">${players}</ol></div><p class="calc-formation-key"><span>Own goal ↓</span><span><i></i> Changed</span></p></figure>`;
}
function calculatorPreparationRouteName(name){
 return name==='ordinary_finishing'?'ordinary shooting and supply':name==='far_pass'?'long-pass delivery to a shooting or feinting forward':name.startsWith('flank_run')?'wing runs':name.startsWith('head_play')?'crosses and headed finishes':name.startsWith('cannon_kick')?'layoff passes into Cannon Shot':name.startsWith('kick_forward')?'Nutmeg combinations':name;
}
function calculatorPreparationFinishingSkills(m){
 const describe=(title,rows)=>!rows?.length?'':`<p><strong>${esc(title)}</strong></p><ul>${rows.map(s=>{
  const skill=s.action==='feint'?'Rainbow Feint':'Cannon Shot',counter=s.counter==='skill_reaction'?'Reaction':'Strong Goalkeeper',b=s.budget;
  const gates={contest:`${b.attempts} nominal attempt${b.attempts===1?' remains':'s remain'} before rolling.`,no_attempts:'The counter removes all nominal attempts.',weakness_success:'Current goalkeeper Weakness overrides the counter with automatic duel success.',motivation_stop:'Current goalkeeper Motivation stops the skill.',motivation_skip:'Current goalkeeper Motivation skips the skill.',other_luck_stop:'A current goalkeeper modifier stops the skill.'};
  const geometry=s.geometry_available?(s.keeper_on_goal?'Current geometry permits a goalkeeper duel; possession and turn legality still need checking.':'The current goalkeeper duel is away from the goal.'):'Current geometry does not permit this direct duel.';
  return `<li><strong>${esc(s.name)}</strong>: ${esc(skill)} ${esc(b.level)} vs ${esc(s.keeper_name)} (${esc(counter)} ${esc(b.counter_level)}). ${esc(gates[b.gate]||'Duel gate unavailable.')} ${esc(geometry)}</li>`;
 }).join('')}</ul>`;
 const issues=(m.finishing_skill_issues||[]).map(esc).join(' ');
 const own=describe('Our direct finishing skills',m.finishing_skills),opponent=describe('Opponent direct finishing skills',m.opponent_finishing_skills);
 return own||opponent||issues?`<section class="calc-finishing-skills">${own}${opponent}${issues?`<p>${issues}</p>`:''}<p class="muted">Conditional current-state skill matchups, not executable deliveries or goal forecasts. Reaching the goalkeeper can change energy, modifiers and the duel gate. Skill counters remove attempts; talent affects the rolled contest separately.</p></section>`:'';
}
function calculatorPreparationMatchup(plan){
 const m=plan?.matchup;if(!m)return '';
 const route=calculatorPreparationRouteName;
 const routes=items=>[...new Set((items||[]).map(o=>route(o.route)+(o.players?.length?` (${o.players.join(' + ')})`:'')))].slice(0,3).join('; ');
 const incoming=routes(m.opponent_openings),outgoing=routes(m.attacking_openings);
 const reasoning=[...new Set((m.reasoning||[]).map(r=>`<li><strong>${esc(r.objective)}: ${esc(route(r.route))}${r.players?.length?` (${esc(r.players.join(' + '))})`:''}</strong>. ${esc(r.advice)}</li>`))].join('');
 const ordinary=(title,shots)=>!shots?.length?'':`<p><strong>${esc(title)}</strong> Assumes possession at the starting square; getting the ball there is not established.</p><ul>${shots.map(s=>{
  const tile=String.fromCharCode(65+s.origin[0])+(s.origin[1]+1);
  const range=r=>r.join('–');
  const opponents=s.blockers.map(d=>`${d.name} ${range(d.rolls)}`).join(', ');
  return `<li><strong>${esc(s.name)}</strong> · ${esc(tile)} · attacking rolls ${esc(range(s.rolls))}${opponents?`; defensive rolls ${esc(opponents)}`:''}${s.wall?'; wall on route (collective wall contest not included here)':''}. These ranges are not a prediction of the next roll.</li>`;
 }).join('')}</ul>`;
 const players=(m.opponent_players||[]).filter(p=>p.skills?.some(([,rank])=>rank>0)).map(p=>{
  const names={skill_strong_gk:'Strong Goalkeeper',skill_out_gk:'Playing Out',skill_reaction:'Reaction'};
  const skills=p.skills.filter(([,rank])=>rank>0).map(([id,rank])=>`${calculatorAbilities[id]?.name||names[id]||id} ${rank}`).join(', ');
  return `<li><strong>${esc(p.name)}</strong> · ${esc(p.class.toUpperCase())}: ${esc(skills)}</li>`;
 }).join('');
 return `<details class="calc-formation-matchup"><summary>Formation matchup</summary><p>Opponent: ${esc(calculatorPreparationShape(m.opponent_shape))}. Recommended: ${esc(calculatorPreparationShape(m.shape))}.</p>${incoming?`<p><strong>Potential threats:</strong> ${esc(incoming)}. Cover the relevant delivery lanes and receivers; extra defenders help only if their positions and skills close those routes.</p>`:'<p>No special-skill opening was identified. Ordinary passes, runs and shots still need defending.</p>'}${outgoing?`<p><strong>Potential attacking routes:</strong> ${esc(outgoing)}. These depend on the selected players and the opponent’s coverage and goalkeeper skills.</p>`:''}${reasoning?`<p><strong>Tactical reasoning</strong> Starting-shape explanations; delivery and execution still need checking.</p><ul>${reasoning}</ul>`:''}${ordinary('Our precision-shot matchups',m.ordinary_shots)}${ordinary('Our power-shot matchups',m.ordinary_power_shots)}${ordinary('Opponent precision-shot matchups',m.opponent_ordinary_shots)}${ordinary('Opponent power-shot matchups',m.opponent_ordinary_power_shots)}${m.ordinary_power_shots?.length||m.opponent_ordinary_power_shots?.length?'<p class="muted">Power has a lower base energy cost, but faces stronger blocking and can rebound when stopped. Restart placement and later movement can change these matchups; a starting-square range does not establish future finishing value.</p>':''}${calculatorPreparationFinishingSkills(m)}${players?`<p>Opponent skills shown with applicable class bonuses:</p><ul>${players}</ul>`:''}</details>`;
}
function calculatorPreparationKickoff(r){
 const chosen=r.selected?.matchup?.kickoff_possession,previous=r.baseline?.matchup?.kickoff_possession;
 const known=p=>p&&typeof p.ours==='boolean'&&Number.isInteger(p.manage_id)&&p.manage_id>=0&&typeof p.name==='string'&&p.name.length;
 if(!known(chosen))return '';
 const describe=p=>`${esc(p.name)}${p.class?` (${esc(p.class)})`:''} · ${esc(p.ours?r.club:r.opponent)}`;
 const changed=known(previous)&&(chosen.ours!==previous.ours||chosen.manage_id!==previous.manage_id||chosen.class!==previous.class);
 return `<p class="calc-preparation-kickoff"><strong>Opening ball:</strong> ${describe(chosen)}.${changed?` Comparison setup: ${describe(previous)}.`:''} <span class="muted">Changing formation can change the opening carrier and available deliveries.</span></p>`;
}
function calculatorPreparationChanges(r){
 const baseline=r.baseline?.strategy,selected=r.selected.strategy;
 const moved=r.lineup.filter(p=>JSON.stringify(p.placement)!==JSON.stringify(p.previous_placement)||p.primary_class!==p.previous_class);
 const shape=moved.length?`${moved.length} lineup change${moved.length===1?'':'s'}`:'Same starting XI & positions';
 if(r.campaign_planning)return `<div class="calc-plan-change-summary"><strong>${esc(shape)}</strong></div>`;
 const priority=p=>calculatorSearchPriorities[p?.priority]?.label||'Balanced';
 const moves=baseline&&baseline.policy.priority!==selected.policy.priority?`Moves: ${priority(baseline.policy)} → ${priority(selected.policy)}`:`Moves: ${priority(selected.policy)}`;
 const m=selected.management,rest=m&&['rest','tactical_rest'].includes(m.mode);
 const management=JSON.stringify(baseline?.management)!==JSON.stringify(m)?(rest?`Subs: ${m.mode==='tactical_rest'?'tactical + ':''}rest from ${m.earliest_minute}′ below ${m.below_energy} energy`:`Subs: ${m?.mode==='preserve'?'keep healthy starters':'tactical choices'}`):'Subs unchanged';
 const extra=baseline&&JSON.stringify(baseline.policy)!==JSON.stringify(selected.policy)&&baseline.policy.priority===selected.policy.priority?'Move-search tactics changed':null;
 return `<div class="calc-plan-change-summary"><strong>What changes</strong><p>${esc([shape,moves,management,extra].filter(Boolean).join('. '))}.</p></div>`;
}
function calculatorPreparationStrategyComparison(r){
 const base=r.baseline?.strategy,chosen=r.selected.strategy,previous=!!r.follow?.scored,baseLabel=previous?'Initial candidate':'Baseline play';
 const priority=p=>calculatorSearchPriorities[p?.priority]?.label||'Balanced';
 const describe=p=>`${priority(p)}${p?.native_reply_review?' · native response review':''}${p?.setpiece_route_review?' · free-kick planning':''}${p?.corner_route_review?' · corner defense':''}${calculatorPreparationScoreTactics(p)}`;
 const rows=[['Move advice',base?describe(base.policy):'Unavailable',describe(chosen.policy)],['Substitutions',base?calculatorPreparationManager(base.management):'Unavailable',calculatorPreparationManager(chosen.management)]];
 return `<div class="calc-strategy-comparison"><p><strong>Simulated strategies.</strong> ${previous?'Initial candidate = the starting plan tested under the same full-match evaluator.':'Baseline = current squad with baseline move/substitution rules.'} Recommended = selected strategy. Same starting rolls; different plays can change later rolls.</p><table><thead><tr><th>Strategy</th><th>${esc(baseLabel)}</th><th>Recommended play</th></tr></thead><tbody>${rows.map(([label,a,b])=>`<tr><th>${esc(label)}</th><td>${esc(a)}</td><td>${esc(b)}</td></tr>`).join('')}</tbody></table></div>`;
}
function calculatorPreparationResult(r,button=''){
 button=`<button class="button primary" id="calc-follow-match-plan" ${calc.searchBusy?'disabled':''}>${r.campaign_planning?'Use tactics in live advice':'Use plan for live advice'}</button> `+button;
 const tactics=calculatorPreparationManagerEffects(r.selected.manager)+calculatorFollowRefinementControl(r)+`<details class="calc-plan-diagnostics"><summary>Why this setup against the opponent</summary>${calculatorPreparationMatchup(r.selected)}</details>`;
 const baseline=r.baseline,chosen=r.selected;
 const opening=r.campaign_planning?'':calculatorOpeningForecast(chosen.opening,r.startup_rng?'Plan opening · recorded startup rolls':'Recommended opening');
 const outcomeSummary=r.campaign_planning?'':`<div class="calc-plan-outcome-summary"><strong>Simulated ${esc(calculatorPreparationScore(chosen))}</strong></div>`;
 const excluded=r.excluded_candidates??Math.max(0,r.matches-r.completed_candidates);
 const requested=r.priority||chosen.strategy.policy.priority;
 const priorityLabel=calculatorSearchPriorities[requested]?.label||'Balanced';
 const moveStyle=`<strong>Live advice style: ${esc(calculatorSearchPriorities[chosen.strategy.policy.priority]?.label||'Balanced')}</strong>`;
 const metrics=[['Simulated result',calculatorPreparationScore],['Goals',p=>p.metrics.goals_scored],['Assists',p=>p.metrics.assists],['Saves',p=>p.metrics.saves],['Tackles',p=>p.metrics.tackles],['Positional XP',p=>p.metrics.positional_xp],['Energy used',p=>p.metrics.energy_spent],['Yellow cards',p=>p.metrics.yellow_cards],['Red cards',p=>p.metrics.red_cards],['Injury days',p=>p.metrics.added_injury_days],['Opponent shots',p=>p.metrics.opponent_shots],['Opponent corners',p=>p.metrics.opponent_corners]];
 if(chosen.manager)metrics.push(['Kickoff talk',p=>calculatorPreparationTalk(p.manager?.kickoff)],['Halftime talk',p=>calculatorPreparationTalk(p.manager?.halftime,p.manager?.halftime_choice)]);
 const managerSummary=chosen.manager?`<div class="calc-plan-manager"><span><strong>Kickoff:</strong> ${esc(calculatorPreparationTalk(chosen.manager.kickoff))}</span><span><strong>Half-time:</strong> ${esc(calculatorPreparationTalk(chosen.manager.halftime,chosen.manager.halftime_choice))}</span></div>`:'';
 const format=(p,get)=>p?esc(typeof get(p)==='number'?calculatorPreparationNumber(get(p)):get(p)):'—';
 const reserves=r.reserve_players??r.benched;
 const lineup=`<div class="calc-plan-lineup-grid"><div class="calc-plan-pitch-summary">${calculatorPreparationPitch(r)}${calculatorPreparationChanges(r)}</div><div><h4>Starting XI</h4><ul class="calc-plan-names">${r.lineup.map(p=>`<li><strong>${esc(p.name)}</strong><span>${esc(calculatorPreparationClass(p))} · ${calculatorPreparationTile(p.placement,r.human_side)}${p.loan?' · Loan':''}</span></li>`).join('')}</ul>${reserves.length?`<div class="calc-plan-bench"><strong>Reserves (${reserves.length})</strong><p>${reserves.map(esc).join(' · ')}</p></div>`:''}</div></div>`;
 const fullComparison=`${calculatorPreparationStrategyComparison(r)}<div class="calc-comparison-grid">${[[0,1,2,3,4,10,11],[5,6,7,8,9,12,13]].map((indices,i)=>`<div class="calc-preparation-comparison"><h4>${i?'Development & management':'Match outcome'}</h4><table><thead><tr><th>Outcome</th><th>${r.follow?.scored?'Initial candidate':'Baseline play'}</th><th>Recommended play</th></tr></thead><tbody>${indices.map(n=>metrics[n]).filter(Boolean).map(([label,get])=>`<tr><th>${esc(label)}</th><td>${format(baseline,get)}</td><td>${format(chosen,get)}</td></tr>`).join('')}</tbody></table></div>`).join('')}</div><p class="muted">Best combined plan among ${r.completed_candidates} completed comparisons${excluded?`; ${excluded} unfinished excluded`:''}. ${r.cache_hit?'Reused captured position.':`${(r.elapsed_ms/1000).toFixed(1)} seconds.`}</p>`;
 const outcomeMetrics=[['Score',calculatorPreparationScore],...(r.priority==='player_development'?[['Weighted development XP',p=>calculatorPreparationNumber(p.metrics.development_xp)],['Loan appearances',p=>calculatorPreparationNumber(p.metrics.loan_appearances||0)]]:[]),['Positional XP',p=>calculatorPreparationNumber(p.metrics.positional_xp)],['Energy used',p=>calculatorPreparationNumber(p.metrics.energy_spent)],['Cards',p=>`${p.metrics.yellow_cards} yellow · ${p.metrics.red_cards} red`],['Added injury days',p=>calculatorPreparationNumber(p.metrics.added_injury_days)],['Opponent shots',p=>calculatorPreparationNumber(p.metrics.opponent_shots)]];
 const comparison=`<div class="calc-plan-metrics ${r.priority==='player_development'?'calc-plan-development-metrics':''}">${outcomeMetrics.map(([label,get])=>`<div><span>${label}</span><strong>${esc(get(chosen))}</strong>${baseline?`<small>Initial candidate: ${esc(get(baseline))}</small>`:''}</div>`).join('')}</div><details class="calc-plan-diagnostics"><summary>All projected statistics &amp; strategy comparison</summary>${fullComparison}</details>`;
 return `<section class="calc-preparation calc-compact-plan"><div class="calc-plan-heading"><h3>${r.campaign_planning?'Recommended lineup &amp; tactics':esc(r.club)+' vs '+esc(r.opponent)}</h3><div class="calc-plan-overview">${r.campaign_planning?'':`<span>Objective: ${esc(priorityLabel)} · Move style: ${esc(calculatorSearchPriorities[chosen.strategy.policy.priority]?.label||'Balanced')}</span>`}${managerSummary}</div></div>${r.follow?.mode==='complete'&&!r.follow.scored?'<p class="calc-invalid" role="alert">Full analysis could not validate a complete plan. The basic comparison is shown; inspect analysis limits before relying on it.</p>':''}${outcomeSummary}${opening}${sectionTabs('match-plan',[{id:'lineup',label:'Lineup & formation',html:lineup},{id:'tactics',label:'Tactics & manager',html:`<div class="calc-actionable-tactics"><p>${moveStyle}</p>${calculatorPreparationKickoff(r)}<p><strong>Substitutions:</strong> ${esc(calculatorPreparationManager(chosen.strategy.management))}</p>${chosen.strategy.policy.score_tactics?`<p><strong>When ahead:</strong> Switch to ${esc(calculatorSearchPriorities[chosen.strategy.policy.score_tactics.priority]?.label||'Balanced')} from minute ${chosen.strategy.policy.score_tactics.after_minute}, with a lead of at least ${chosen.strategy.policy.score_tactics.minimum_lead}.</p>`:''}${managerSummary?`<div><strong>Manager talks</strong>${managerSummary}</div>`:''}</div>${tactics}`},{id:'comparison',label:r.campaign_planning?'Analysis':'Predicted outcome',html:comparison}])}<div class="calc-plan-actions">${button}${r.campaign_planning?'':'<span>Opens Live match using this strategy. Apply the lineup and talks yourself, then click Recommend moves each turn.</span>'}</div></section>`;
}
function calculatorFormationReviewControl(r){
 if(r.follow?.scored||r.follow?.mode==='complete')return '';
 if(!r.formation)return ` <button class="button subtle" id="calc-review-formation" ${calc.searchBusy?'disabled':''}>Compare rebuilt squad</button>`;
 const trial=r.formation.trial;
 const text=!trial?'No additional legal rebuild was available.':!trial.complete?'The rebuilt squad comparison did not finish; the existing plan was retained.':trial.selected?'Rebuilt squad selected after a complete match comparison.':'Existing plan retained after the rebuilt squad comparison.';
 return `<p class="muted" role="status">${esc(text)}</p>`;
}
function calculatorPreparationShape(shape){
 if(!Array.isArray(shape)||shape.length!==4||!shape.every(n=>Number.isSafeInteger(n)&&n>=0))return '';
 const total=shape.reduce((sum,n)=>sum+n,0);
 return shape.slice(1).join('–')+(shape[0]!==1?` (${shape[0]} GK; ${total} players)`:total!==11?` (${total} players)`:'');
}
function calculatorPreparationFormationCoverage(coverage){
 if(!coverage)return '';
 const diversity=coverage.diversity;
 if(!diversity)return coverage.attempted?` Formation comparisons: ${coverage.completed} of ${coverage.attempted} completed.`:' No alternative formation comparison completed.';
 const initial=calculatorPreparationShape(coverage.initial_shape);
 const completed=[...new Set((diversity.completed_shapes||[]).map(calculatorPreparationShape).filter(Boolean))];
 let text=initial?` Initial recommendation: ${initial}.`:'';
 text+=completed.length?` Alternative shapes with completed comparisons: ${completed.join(', ')}.`:' No alternative shape completed a comparison.';
 if(diversity.stop==='Insufficient reserved budget')text+=' Formation search reached its comparison limit.';
 else if(diversity.stop==='No unseen legal shape')text+=' No further distinct legal shape was found.';
 return text;
}
function calculatorPreparationCounterplayTarget(proposal){
 const openings=proposal.suppressed_openings;
 return openings?.length?[...new Set(openings.map(o=>`${calculatorPreparationRouteName(o.route)}${o.players?.length?` (${o.players.join(' + ')})`:''}`))].join('; '):(proposal.screened_shooters||[]).join(', ');
}
function calculatorPreparationOpponentActions(counter){
 const p=counter?.observed_opponent;if(!p||p.logical_team!==1)return '';
 const names={precision:'precision shots',power:'power shots',cross:'crossing attempts',longpass:'Long Pass attempts',
  layoff:'Layoff Pass attempts',cannon:'Cannon Shots',nutmeg:'Nutmeg attempts',feint:'Rainbow Feint attempts',
  dribble:'dribbles',breakin:'Break In attempts',pass:'ordinary passes',lofted:'lofted passes',
  olympic:'Olympic Kick attempts',am_feint:'Attacking Midfielder feints'};
 const actions=Object.entries(p.attempts||{}).filter(([id,n])=>names[id]&&Number.isSafeInteger(n)&&n>0)
  .sort((a,b)=>b[1]-a[1]||a[0].localeCompare(b[0])).slice(0,6).map(([id,n])=>`${names[id]} ${n}`).join('; ');
 return `<details class="calc-opponent-observed"><summary>AI play before tactical changes</summary><p>${actions?'Most frequent attacking actions: '+esc(actions)+'.':'No listed attacking actions were recorded.'}</p><p class="muted">Attempts in the earlier completed simulation, not counts of successful attacks. Potential skill combinations are shown separately. Changing formation can change the AI’s later choices.</p></details>`;
}
function calculatorPreparationCounterplayCoverage(counter,side){
 if(!counter)return '';
 const selected=(counter.trials||[]).find(t=>t.selected&&t.complete);
 if(selected){
  const p=selected.proposal,tile=calculatorPreparationTile(p.to,side);
  return ` ${p.suppressed_openings?.length?'Expert tactical response':'Expert screen'} selected: ${p.name} at ${tile} against ${calculatorPreparationCounterplayTarget(p)}. Preserves existing specialist bonuses and starting passing reach.`;
 }
 const completed=(counter.trials||[]).filter(t=>t.complete).length;
 const label=(counter.trials||[]).some(t=>t.proposal.suppressed_openings?.length)?'Tactical review':'Expert screening';
 if(completed)return ` ${label} completed ${completed} comparison${completed===1?'':'s'}; retained the existing plan.`;
 if((counter.trials||[]).length)return ` ${label} produced no completed comparison; retained the existing plan.`;
 if(counter.stop==='Insufficient reserved budget')return ' No comparison budget remained for expert screening.';
 if(counter.stop==='No completed incumbent')return ' Expert screening needs a completed plan to refine.';
 if(counter.stop?.startsWith('Unavailable:'))return ' Expert screening was unavailable; retained the existing plan.';
 return counter.static_limit_reached?' Tactical review reached its static comparison limit.':' No additional response passed the matchup checks.';
}
function calculatorPreparationCounterplayTradeoffs(counter,side){
 const trials=counter?.trials||[];
 if(!trials.length)return '';
 const signed=n=>(n>0?'+':'')+calculatorPreparationNumber(n);
 const fields=[['goals_scored','goals'],['goals_conceded','goals conceded'],['assists','assists'],['saves','saves'],
  ['tackles','tackles'],['positional_xp','positional XP'],['yellow_cards','yellow cards'],['red_cards','red cards'],
  ['added_injury_days','injury days'],['energy_spent','energy used'],['shots','shots'],['opponent_shots','opponent shots'],['opponent_corners','opponent corners']];
 const rows=trials.map(t=>{
  const p=t.proposal,c=t.complete?t.comparison:null;
 const screen=`${p.name} at ${calculatorPreparationTile(p.to,side)} against ${calculatorPreparationCounterplayTarget(p)}`;
  let outcome='Comparison did not finish; it cannot replace a completed plan.',changes='Unscored';
  if(t.complete){
   outcome=t.selected?'Selected.':'Not selected.';
   if(c){
    const score=s=>s.map(calculatorPreparationNumber).join('–');
    outcome+=` Score ${score(c.score_before)} → ${score(c.score_after)}.`;
    if(typeof c.qualified_before==='boolean'&&typeof c.qualified_after==='boolean'){
     outcome+=c.qualified_before===c.qualified_after?` Cup qualification ${c.qualified_after?'retained':'not achieved'}.`:
      c.qualified_after?' Cup qualification gained.':' Cup qualification lost.';
    }
    outcome+=c.utility_delta===0?' Combined priority score unchanged.':` Combined priority score ${signed(c.utility_delta)}.`;
    const delta=c.metrics_delta||{};
    changes=fields.filter(([key])=>Number.isFinite(delta[key])&&delta[key]!==0).map(([key,label])=>`${label} ${signed(delta[key])}`).join('; ')||'No tracked metric changes.';
   }else changes='Tradeoff details unavailable for this comparison.';
  }
  return `<tr><td>${esc(screen)}</td><td>${esc(outcome)}</td><td>${esc(changes)}</td></tr>`;
 }).join('');
 const tactical=trials.some(t=>t.proposal.suppressed_openings?.length);
 return `<details class="calc-expert-comparisons"><summary>${tactical?'Tactical':'Screening'} tradeoffs</summary><p class="muted">Compared with the plan before ${tactical?'tactical review':'screening'}, under your chosen priorities. These are full-match outcomes; moving one player can also change possession, later choices and RNG use.</p><div class="table-wrap"><table><thead><tr><th>Proposed ${tactical?'response':'screen'}</th><th>Outcome</th><th>Changes from the earlier plan</th></tr></thead><tbody>${rows}</tbody></table></div></details>`;
}
function calculatorPreparationAttackTradeoffs(review,side,reusedPlan=false,finishing=false,kept=[]){
 const t=review?.trial;if(!t)return '';
 const p=t.proposal,c=t.comparison;
 const signed=n=>(n>0?'+':'')+calculatorPreparationNumber(n);
 const members=(p.members||[]).map(m=>`${m.name} at ${calculatorPreparationTile(m.to,side)}${m.from?'':' (from bench)'}`).join('; ');
 const fields=[['goals_scored','goals'],['goals_conceded','conceded'],['assists','assists'],['saves','saves'],['tackles','tackles'],['positional_xp','positional XP'],['yellow_cards','yellow cards'],['red_cards','red cards'],['added_injury_days','injury days'],['energy_spent','energy used'],['shots','shots'],['opponent_shots','opponent shots'],['opponent_corners','opponent corners']];
 let outcome='Unscored comparison; a completed plan is retained.',changes='';
 if(c){
  outcome=`${t.selected&&!reusedPlan?'Selected setup.':'Compared setup.'} Score ${c.score_before.map(calculatorPreparationNumber).join('–')} → ${c.score_after.map(calculatorPreparationNumber).join('–')}. Combined priority score ${signed(c.utility_delta)}.`;
  if(typeof c.qualified_before==='boolean'&&typeof c.qualified_after==='boolean')outcome+=c.qualified_before===c.qualified_after?` Cup qualification ${c.qualified_after?'retained':'not achieved'}.`:c.qualified_after?' Cup qualification gained.':' Cup qualification lost.';
  changes=fields.filter(([k])=>Number.isFinite(c.metrics_delta?.[k])&&c.metrics_delta[k]!==0).map(([k,label])=>`${label} ${signed(c.metrics_delta[k])}`).join('; ')||'No tracked metric changes.';
 }
 const basis=finishing?'Compared with the best completed plan after coordinated review. This extra comparison uses only the review’s unused budget. A skill combination describes the hypothesis; the completed match can use other attacks.':'Compared with the plan before the attacking setup. The final recommendation can include a later defensive response. A skill combination describes the hypothesis; the completed match can use other attacks.';
 const shape=finishing?`Proposed shape ${calculatorPreparationShape(p.shape_after)}.`:`Shape ${calculatorPreparationShape(p.shape_before)} → ${calculatorPreparationShape(p.shape_after)}.`;
 return `<details class="calc-attack-comparisons${finishing?' calc-finishing-comparisons':''}"><summary>${finishing?'Finishing depth tradeoffs':'Coordinated setup tradeoffs'}</summary><p>${esc(calculatorPreparationRouteName(p.route))}: ${esc(members)}.</p>${finishing&&kept.length?`<p>The alternative keeps ${esc(kept.join(', '))} while fitting this skill combination.</p>`:''}<p>${esc(shape)}</p><p>${esc(outcome)}</p>${changes?`<p>${esc(changes)}</p>`:''}<p class="muted">${esc(basis)}</p></details>`;
}
function calculatorFollowRefinementControl(r){
 const f=r.follow;if(!f)return '';
 const automatic=f.mode==='complete';
 return `<p class="calc-analysis-summary">${automatic?'Full analysis included squad, formations, reserves and tactics.':'Complete-match comparisons included.'} ${f.completed} completed candidates${f.excluded?`; ${f.excluded} unfinished candidates excluded`:''}.</p><details class="calc-plan-diagnostics"><summary>Analysis coverage &amp; limits</summary><p>Selective full-match search against the game’s AI. Candidates use the same starting rolls and team objective; this is the strongest completed plan explored, not a global optimum.</p><p>${esc(calculatorPreparationFormationCoverage(f.formation))}</p>${f.move_priorities?`<p>Final move-style comparison: ${f.move_priorities.trials.filter(t=>t.complete).length} of ${f.move_priorities.proposed} alternatives completed.</p>`:''}</details>`;
}

function calculatorPreparationPossessionReview(r){
 const review=r.follow?.possession_exit;if(!review)return '';
 const prior=review.incumbent?.worst_utility;
 const trials=(review.trials||[]).map(t=>{
  if(!t.complete||!Number.isFinite(t.utility))return `<li>Comparison unfinished; the completed plan remains available.${t.reason?` <span class="muted">${esc(t.reason)}</span>`:''}</li>`;
  const selected=t.selected&&!r.follow.reused_plan;
  const value=calculatorPreparationNumber(t.utility),gain=Number.isFinite(prior)?` (${t.utility>=prior?'+':''}${calculatorPreparationNumber(t.utility-prior)})`:'';
  const changes=selected&&review.incumbent?.outcomes?.length===1
   ?calculatorPreparationMetricChanges(review.incumbent.outcomes[0].metrics,r.selected?.metrics):'';
  return `<li><p>${selected?'Selected after a full-match comparison.':'The existing plan was retained.'} Combined value: ${esc(value+gain)}.</p>${changes?`<p>${esc(changes)}.</p>`:''}</li>`;
 }).join('');
 return `<details class="calc-possession-comparisons"><summary>Shots under pressure</summary><p>Compare using a shot to escape pressure with keeping the original plan. A stopped shot can still change the following play; the completed match decides whether the tactic helps.</p>${Number.isFinite(prior)?`<p>Original combined value: ${esc(calculatorPreparationNumber(prior))}.</p>`:''}${trials?`<ul>${trials}</ul>`:'<p>No additional comparison could finish; the completed recommendation was retained.</p>'}</details>`;
}
async function evaluateCalculatorPreparation(formationCandidate=false,followRefinement=null){
 if(calc.searchBusy)return;
 const priority=calc.searchPriority||'balanced';
 calc.searchBusy=true;calc.preparationBusy=true;calculatorSearchStage('Reading kickoff…');
 try{
  const live=await invoke('read_live_match',{priority:calc.searchPriority});
  if(state.page!=='calculator'||priority!==calc.searchPriority)return;
  await applyCalculatorLive(live);
  calc.panel='preparation';render();
  const reason=calculatorPreparationReason();if(reason)throw new Error(reason);
  const key=calculatorLiveKey(live);
  calculatorSearchStage('Analyzing squad, formation & tactics…');
  const matchState={scene:clone(live.scene),draw_snapshot:clone(live.draw_snapshot),contact_context:clone(live.contact_context),native_ai_snapshot:clone(live.native_ai_snapshot)};
  const result=await invoke('advise_match_preparation',{state:matchState,priority,healthCandidate:true,formationCandidate,
   ...(followRefinement?{followRefinement}:{}),...(live.fixture_observation?{fixtureObservation:clone(live.fixture_observation)}:{}),
   ...(live.execution_snapshot?{executionSnapshot:clone(live.execution_snapshot)}:{})});
  const latest=await invoke('read_live_match',{priority:calc.searchPriority});
  if(state.page!=='calculator'||priority!==calc.searchPriority)return;
  if(key!==calculatorLiveKey(latest)){
   await applyCalculatorLive(latest);
   throw new Error('The match changed during preparation analysis. Read kickoff again before using a plan.');
  }
  const current={scene:calc.scene,draw_snapshot:calc.drawSnapshot,contact_context:calc.contactContext,native_ai_snapshot:calc.nativeAiSnapshot,execution_snapshot:calc.executionSnapshot||null,fixture_observation:calc.fixtureObservation||null,fixture_epoch:calc.fixtureEpoch||null,live_review_capture:calc.liveReviewCapture||null};
  if(key!==calculatorLiveKey(current))throw new Error('The board changed during analysis. Refresh the match before comparing plans.');
  calc.preparation={result,key};calc.panel='preparation';
 }catch(e){toast(e.message||String(e),true);}
 finally{calc.searchBusy=false;calc.preparationBusy=false;calculatorSearchStage('');if(state.page==='calculator')render();}
}
function bindCalculatorPreparation(){
 bindCalculatorMatchPlanControls();
 $('#calc-prepare')?.addEventListener('click',()=>evaluateCalculatorPreparation());
 $('#calc-use-preparation-priority')?.addEventListener('click',()=>{
  if(calc.searchBusy)return;
  const priority=calc.preparation?.result.selected?.strategy.policy.priority;
  if(!calculatorSearchPriorities[priority])return;
  calc.searchPriority=priority;calc.matchPlan=null;calc.recommendations=null;
  try{localStorage.setItem('touchline.search-priority.v1',priority);}catch{}
  render();
 });
}
