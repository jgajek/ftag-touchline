//! Read-only preparation advice for a captured, untouched kickoff.
//! Uses complete native-opponent matches and caches only identical inputs.
use crate::{format::Result,roster::Value,simulation::{self,State},
    simulation_adversarial::Strategy,simulation_search,turn_search::{Options,Priority}};
use serde::Serialize;
use sha2::{Digest,Sha256};
use std::{sync::{Mutex,OnceLock},time::Instant};
#[path="preparation_reuse.rs"]
mod reuse;
fn zero(n:&usize)->bool {*n==0}
fn not_loan(v:&bool)->bool {!*v}

#[derive(Clone,Serialize)]
pub struct Player {
    #[serde(skip_serializing_if="not_loan")]
    pub loan:bool,
    pub manage_id:usize,pub name:String,pub placement:[f32;2],pub primary_class:Option<String>,
    pub base_class:String,
    pub previous_placement:[f32;2],pub previous_class:Option<String>,
}
#[derive(Clone,Serialize)]
pub struct Plan {
    pub opening:Option<crate::opening_forecast::Forecast>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub matchup:Option<crate::formation_matchup::Assessment>,
    pub score:[f32;2],pub utility:f64,pub metrics:crate::simulation_metrics::TeamMetrics,
    pub strategy:Strategy,pub replays:usize,
    #[serde(skip_serializing_if="Option::is_none")]
    pub cup_result:Option<crate::cup_match::Outcome>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub manager:Option<ManagerPlan>,
}
#[derive(Clone,Serialize)]
pub struct ManagerPlan {
    pub kickoff:crate::manager_account::Payment,pub halftime:crate::manager_account::Payment,
    pub halftime_choice:Option<crate::manager_motivation::Kind>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub kickoff_effects:Option<ManagerEffects>,
}
#[derive(Clone,Serialize)]
pub struct ManagerEffects {
    pub kind:crate::manager_motivation::Kind,pub field_players:usize,pub squad_energy_spent:f64,
    #[serde(skip_serializing_if="Option::is_none")] pub inspiration_range:Option<[f32;2]>,
    #[serde(skip_serializing_if="Vec::is_empty")] pub goalkeeper_skill_blocks:Vec<ManagerSkillBlock>,
}
#[derive(Clone,Serialize)]
pub struct ManagerSkillBlock {pub player:String,pub action:String}
#[derive(Clone,Serialize)]
pub struct Advice {
    #[serde(skip_serializing_if="Option::is_none")]
    pub reserve_players:Option<Vec<String>>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub follow:Option<crate::preparation_follow::Review>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub tactics:Option<crate::preparation_tactics::Review>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub chase:Option<crate::preparation_chase::Review>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub formation:Option<crate::preparation_formation::Review>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub rest:Option<crate::preparation_rest::Trial>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub late_rest:Option<crate::preparation_late_rest::Trial>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub manager_changes:Option<crate::preparation_manager_changes::Report>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub corner:Option<crate::preparation_corner::Trial>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub setpiece:Option<crate::preparation_setpiece::Trial>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub assignment:Option<crate::preparation_assignment::Trial>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub specialist:Option<crate::preparation_specialist::Trial>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub portfolio:Option<crate::preparation_portfolio::Report>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub refinement:Option<crate::preparation_refinement::Trial>,
    pub human_side:u8,
    pub priority:Priority,pub scoring_objectives:simulation::Objectives,
    pub club:String,pub opponent:String,pub baseline:Option<Plan>,pub selected:Plan,
    pub lineup:Vec<Player>,pub benched:Vec<String>,pub matches:usize,pub completed_candidates:usize,
    pub elapsed_ms:u64,pub cache_hit:bool,
    #[serde(skip_serializing_if="zero")]
    pub reused_candidates:usize,
    #[serde(skip_serializing_if="zero")]
    pub reused_base_matches:usize,
    #[serde(skip_serializing_if="zero")]
    pub reused_match_evaluations:usize,
    #[serde(skip_serializing_if="zero")]
    pub excluded_candidates:usize,
}
pub fn validate(state:&State)->Result<()> {
    if state.cup.is_none() && state.contact_context.restarts.iter().any(|r|r.roster.as_ref()
        .and_then(|r|r.match_id.as_deref()).is_some_and(|id|crate::cup_fixture::family(id).is_ok())) {
        return Err("Cup preparation needs round/leg/group facts. Use Plan from save to choose the virtual cup context".into());
    }
    if let Some(manager)=&state.manager_motivation {
        manager.validate_checkpoint(1)?;
        if manager.preparation.as_ref().is_none_or(|p|p.base.sides!=state.sides) || simulation_search::human_side(state).is_err() {
            return Err("Managed preparation requires a fresh virtual kickoff template".into());
        }
    }
    let c=&state.contact_context;
    if !matches!(state.sides,[0,1]|[1,0]) || !matches!(state.draw_snapshot.human,[true,false]|[false,true])
        || state.zero_time_passes!=0 || c.game.duration!=0.
        || c.turn_state.as_ref().is_none_or(|t|t.period!=1 || t.duration_base!=0. || t.terminated || t.ball_age!=0)
        || c.restarts.iter().any(|r|r.phase.is_some()) {
        return Err("Preparation advice requires an untouched kickoff with exactly one human team".into());
    }
    for r in &c.restarts {
        let stats=r.roster.as_ref().and_then(|r|r.statistics.as_ref()).ok_or("Missing preparation squad statistics")?;
        if !matches!(&stats.trace,Value::Object(v) if v.is_empty()) {
            return Err("A match action has already occurred; use live move or substitution advice".into());
        }
    }
    let ai=state.native_ai_snapshot.as_ref().ok_or("Read the native opponent before comparing preparation")?;
    ai.validate()?;
    if !ai.warnings.is_empty() || ai.teams.iter().any(|t|t.armed || t.idea.is_some()) {
        return Err("Preparation advice requires the native opponent's initial planning state".into());
    }
    Ok(())
}
/// Change reporting/policy roles only. Native pitch IDs, physical sides, AI
/// memory, kickoff ownership and all three generators remain byte-equivalent.
pub fn human_perspective(state:&State)->Result<State> {
    validate(state)?;
    let mut out=state.clone();
    out.sides=if state.draw_snapshot.human[0] {[0,1]} else {[1,0]};
    if let Some(cup)=&mut out.cup {
        cup.setup_clubs=cup.setup_clubs.map(|club|out.sides[state.sides.iter().position(|id|*id==club).unwrap()]);
    }
    Ok(out)
}
fn name(state:&State,side:usize)->String {
    state.contact_context.restarts[side].roster.as_ref().and_then(|r|
        r.team_fields.iter().find(|(k,_)|k=="name").and_then(|(_,v)|v.text())).unwrap_or("Team").into()
}
pub fn lineup(state:&State,strategy:&Strategy)->Result<(Vec<Player>,Vec<String>)> {
    let state=human_perspective(state)?;
    let side=simulation_search::human_side(&state)?;
    let prepared=simulation_search::deploy(&state,strategy)?;
    let before=state.contact_context.restarts[side].roster.as_ref().ok_or("Missing preparation squad")?;
    let after=prepared.contact_context.restarts[side].roster.as_ref().ok_or("Missing recommended squad")?;
    let selected:std::collections::BTreeSet<_>=after.active.iter().map(|m|m.manage_id as usize).collect();
    let mut lineup=vec![];let mut benched=vec![];
    for (id,(man,old)) in after.players.iter().zip(&before.players).enumerate() {
        let placement=man.placement()?;
        if selected.contains(&id) {
            lineup.push(Player {loan:crate::turn_search::is_loan(man),manage_id:id,name:man.required("name")?.text().ok_or("Missing preparation player name")?.into(),
                base_class:["GK","DF","MF","FW"].get(man.required("class")?.number()? as usize).unwrap_or(&"General").to_string(),
                placement,primary_class:man.selected_class()?,previous_placement:old.placement()?,previous_class:old.selected_class()?});
        } else if old.placement()?[1]>=0. {benched.push(old.required("name")?.text().ok_or("Missing benched player name")?.into());}
    }
    lineup.sort_by(|a,b|a.placement[1].total_cmp(&b.placement[1]).then(a.placement[0].total_cmp(&b.placement[0])));
    Ok((lineup,benched))
}
/// Full reserve list, distinct from `benched` (only lineup-change instructions).
pub(crate) fn reserve_players(state:&State,strategy:&Strategy)->Result<Vec<String>> {
 let state=human_perspective(state)?;let side=simulation_search::human_side(&state)?;
 let prepared=simulation_search::deploy(&state,strategy)?;
 let roster=prepared.contact_context.restarts[side].roster.as_ref().ok_or("Missing recommended reserves")?;
 let selected:std::collections::BTreeSet<_>=roster.active.iter().map(|p|p.manage_id as usize).collect();
 roster.players.iter().enumerate().filter(|(i,_)|!selected.contains(i)).map(|(_,p)|{
  let mut notes=vec![];
  if p.member("trauma_recover").is_some_and(Value::truthy) {notes.push("injured");}
  match roster.match_id.as_deref().and_then(|id|crate::roster::card_status(p,id).ok()) {
   Some(c) if c.banned=>notes.push("suspended"),None=>notes.push("eligibility not captured"),_=>{}
  }
  let name=p.required("name")?.text().ok_or("Missing reserve name")?;
  Ok(if notes.is_empty(){name.into()}else{format!("{name} ({})",notes.join(", "))})
 }).collect()
}
fn manager_plan_prepared(prepared:&State,strategy:&Strategy,matchup:Option<&crate::formation_matchup::Assessment>)->Result<Option<ManagerPlan>> {
    if prepared.manager_motivation.is_none() {return Ok(None);}
    let manager=prepared.manager_motivation.as_ref().unwrap();
    let (account,halftime)=manager.account.commit(2,strategy.talks.and_then(|t|t.halftime))?;
    let side=simulation_search::human_side(prepared)?;
    let audit=&manager.boundaries[0].effects[side];
    let kickoff_effects=audit.motivation.map(|motivation| {
        let inspiration_range=(!audit.inspiration.is_empty()).then(||audit.inspiration.iter().fold([f32::INFINITY,f32::NEG_INFINITY],|[a,b],(_,v)|[a.min(*v),b.max(*v)]));
        let goalkeeper_skill_blocks=matchup.into_iter().flat_map(|m|&m.opponent_finishing_skills)
            .filter(|s|matches!(s.budget.gate,crate::movement::SkillGate::MotivationStop|crate::movement::SkillGate::MotivationSkip))
            .map(|s|ManagerSkillBlock{player:s.name.clone(),action:s.action.into()}).collect();
        ManagerEffects{kind:motivation.id,field_players:prepared.contact_context.restarts[side].roster.as_ref().map_or(0,|r|r.active.len()),
            squad_energy_spent:audit.squad_energy_spent,inspiration_range,goalkeeper_skill_blocks}
    });
    Ok(Some(ManagerPlan {kickoff:manager.boundaries[0].payment.clone(),halftime,
        halftime_choice:account.selected[1].map(|m|m.id),kickoff_effects}))
}
#[cfg(test)]
fn manager_plan(state:&State,strategy:&Strategy)->Result<Option<ManagerPlan>> {
    let prepared=simulation_search::deploy(state,strategy)?;
    let matchup=crate::formation_matchup::assess_for_advice(&prepared).ok();
    manager_plan_prepared(&prepared,strategy,matchup.as_ref())
}
pub(crate) fn plan(e:&simulation_search::Evaluation,state:&State)->Result<Plan> {
    if !e.complete || e.outcomes.len()!=1 {return Err("No completed native match supports this preparation".into());}
    let o=&e.outcomes[0];
    let prepared=simulation_search::deploy(state,&e.strategy)?;
    let matchup=crate::formation_matchup::assess_for_advice(&prepared).ok();
    let manager=manager_plan_prepared(&prepared,&e.strategy,matchup.as_ref())?;
    let mut rules=simulation::Rules::default();e.strategy.configure_rules(&mut rules);
    let opening=crate::opening_forecast::evaluate(&prepared,&rules).ok();
    Ok(Plan {opening,matchup,score:o.score,utility:o.utility,metrics:o.metrics.clone(),strategy:e.strategy.clone(),replays:o.replays,
        manager,cup_result:o.cup_result.clone()})
}
/// Match-outcome preferences mirror the existing live priority scales.
/// These score completed plans only; tactical policy objectives stay intact.
fn scoring_objectives(priority:Priority)->simulation::Objectives {
    let mut weights=simulation::Objectives::default();
    match priority {
        Priority::Balanced=>{},
        Priority::PlayerDevelopment=>{
            weights.winning=0.75;weights.development=30.;weights.energy=1.5;
        },
        Priority::PositionalXp=>{
            weights.winning=0.25;weights.goals_scored=0.25;
            weights.opponent_opportunities=0.5;weights.positional_xp=50.;
        },
        Priority::Energy=>{
            weights.winning=0.25;weights.goals_scored=0.25;
            weights.opponent_opportunities=0.5;weights.energy=12.;
        },
        Priority::Win=>{
            weights.positional_xp=0.;weights.energy=0.;weights.cards=0.;
        },
    }
    weights
}
/// Result-point opportunity from preventing one goal, not a match forecast.
pub(crate) fn result_after_preventing_goal(state:&State,outcome:&simulation_search::Outcome)->Option<f64> {
    if outcome.score[1]<1. {return None;}
    let score=[outcome.score[0],outcome.score[1]-1.];
    if let Some(cup)=&state.cup {
        let native_score=cup.setup_clubs.map(|club|score[club as usize]);
        if let Some(winner)=cup.fixture.qualified(native_score).ok()? {
            return Some(if cup.setup_clubs[winner as usize]==0 {3.}else{0.});
        }
        // A tied deciding leg offers possible qualification. This allocates
        // one trial; it never predicts a shootout result or awards a win.
        if cup.fixture.need_penalties(native_score).ok()? {return Some(3.);}
    }
    Some(crate::cup_match::result_points(score,None,0))
}
/// Other metrics and future results can change. Only completed combined
/// utility determines whether the reviewed plan replaces the incumbent.
fn review_candidate(state:&State,evaluations:&[simulation_search::Evaluation],selected:usize,weights:&simulation::Objectives)->Option<usize> {
    let mut best:Option<(usize,f64)>=None;
    for (index,evaluation) in evaluations.iter().enumerate() {
        if !evaluation.complete || evaluation.strategy.policy.native_reply_review {continue;}
        let Some(outcome)=evaluation.outcomes.first() else {continue;};
        if outcome.metrics.goals_conceded<=0. {continue;}
        let Some(utility)=evaluation.worst_utility else {continue;};
        let Some(points)=result_after_preventing_goal(state,outcome) else {continue;};
        let potential=utility+(points-outcome.benefits[0]).max(0.)*1000.*weights.winning;
        if best.is_none_or(|(old,score)|potential>score || potential==score && (
            utility>evaluations[old].worst_utility.unwrap()
            || utility==evaluations[old].worst_utility.unwrap() && outcome.replays<evaluations[old].outcomes[0].replays)) {
            best=Some((index,potential));
        }
    }
    best.filter(|(index,potential)|*index==selected || *potential>evaluations[selected].worst_utility.unwrap()).map(|(index,_)|index)
}
pub fn advise(state:&State,priority:Priority)->Result<Advice> {
    advise_inner(state,priority,false,false,false,None)
}
/// Conditional health trial, used by Touchline's selected-policy workflow.
pub fn advise_with_health_candidate(state:&State,priority:Priority)->Result<Advice> {
    advise_inner(state,priority,true,false,false,None)
}
/// Offline opt-in: retain the existing health advisor, then at most one
/// trace-guided formation trial. Desktop commands never request this mode.
pub fn advise_with_health_placement(state:&State,priority:Priority)->Result<Advice> {
    advise_inner(state,priority,true,true,false,None)
}
/// Explicit offline warm start. Original candidates stay eligible and at most
/// one additional compatible, distinct and legal plan receives a full trial.
pub fn advise_with_portfolio(state:&State,priority:Priority,hints:&[crate::preparation_portfolio::Hint])->Result<Advice> {
    advise_with_portfolio_allocation(state,priority,hints,crate::preparation_portfolio::Allocation::Always)
}
pub fn advise_with_portfolio_allocation(state:&State,priority:Priority,hints:&[crate::preparation_portfolio::Hint],
    allocation:crate::preparation_portfolio::Allocation)->Result<Advice> {
    if hints.len()>crate::preparation_portfolio::MAX_HINTS {return Err("Supply at most four reusable candidate hints".into());}
    advise_inner(state,priority,true,false,false,Some((hints,allocation)))
}
/// Explicit extra comparison. Default advice keeps its existing match budget.
pub fn advise_with_formation_candidate(state:&State,priority:Priority,health_candidate:bool)->Result<Advice> {
    advise_inner(state,priority,health_candidate,false,true,None)
}
fn health_review_needed(evaluation:&simulation_search::Evaluation,weights:&simulation::Objectives)->bool {
    if !evaluation.complete || evaluation.strategy.policy.native_health_review {return false;}
    let Some(outcome)=evaluation.outcomes.first() else {return false;};
    let cost=outcome.metrics.added_injury_days*100.*weights.injuries+outcome.metrics.red_cards*200.*weights.cards;
    // Allocate additional work only when the known health cost is at least
    // one result point under the requested preference, including Win priority.
    cost>0. && cost>=1000.*weights.winning
}
fn health_review_strategy(incumbent:&Strategy,priority:Priority)->Strategy {
    let mut review=incumbent.clone();
    // Retain the requested blend of health, development and match preferences.
    if review.policy.priority==Priority::Win && priority!=Priority::Win {
        review.policy.priority=priority;
    }
    review.policy.native_reply_review=true;review.policy.native_health_review=true;
    review.label=format!("{} / health response review",review.label);
    review
}
fn advise_inner(state:&State,priority:Priority,health_candidate:bool,health_placement:bool,formation_candidate:bool,
    hints:Option<(&[crate::preparation_portfolio::Hint],crate::preparation_portfolio::Allocation)>)->Result<Advice> {
    let state=human_perspective(state)?;
    let side=simulation_search::human_side(&state)?;
    let started=Instant::now();
    let key:[u8;32]=Sha256::digest(serde_json::to_vec(&(&state,priority,health_candidate,health_placement,formation_candidate,hints,
        crate::match_execution::private_fields(&state.contact_context))).map_err(|e|e.to_string())?).into();
    static CACHE:OnceLock<Mutex<reuse::Memory>>=OnceLock::new();
    let mut cache=CACHE.get_or_init(||Mutex::new(reuse::Memory::default())).lock().map_err(|e|e.to_string())?;
    if let Some(at)=cache.advice.iter().position(|(k,revision,_)|*k==key && *revision==cache.revision) {
        let entry=cache.advice.remove(at).unwrap();let mut out=entry.2.clone();cache.advice.push_front(entry);
        out.cache_hit=true;out.elapsed_ms=started.elapsed().as_millis() as u64;return Ok(out);
    }
    let policy=Options {beam_width:2,max_actions:3,replay_budget:72,results:1,priority,score_tactics:None,conditional_search:None,native_reply_review:false,native_health_review:false,setpiece_route_review:false,corner_route_review:false,..Default::default()};
    let evaluation_reuse=crate::simulation_reuse::Scope::enter();
    #[cfg(feature="preparation-prefix-reuse")]
    let _prefix_reuse=crate::simulation_prefix::Scope::enter();
    let rules=simulation::Rules {policies:[policy.clone(),policy.clone()],..Default::default()};
    let weights=scoring_objectives(priority);
    let mut action_objectives=rules.objectives[0];
    if priority==Priority::PlayerDevelopment {action_objectives.development=1.;}
    let seed=Strategy {talks:None,label:"Current squad".into(),policy,objectives:action_objectives,
        management:Default::default(),lineup:None,edits:vec![]};
    let compute_base=||->Result<reuse::Base> {
    #[cfg(feature="setpiece-no-change-inspection")]
    let _setpiece_inspection=crate::preparation_setpiece_inspection::Scope::enter();
    let mut result=simulation_search::optimize_collecting(std::slice::from_ref(&state),&seed,&rules,weights,
        &simulation_search::Options {generations:1,candidates_per_generation:6,elites:1,match_budget:7},health_placement)?;
    let mut selected=result.selected.ok_or("No preparation candidate completed its native-opponent match")?;
    // Keep all seven original candidates. Spend at most one further trial on
    // the conceding plan with greatest result-improvement potential.
    if let Some(target)=review_candidate(&state,&result.evaluations,selected,&weights) {
        let mut review=result.evaluations[target].strategy.clone();
        review.policy.native_reply_review=true;
        review.label=format!("{} / native response review",review.label);
        let budget=result.matches+1;
        if let Ok(evaluation)=simulation_search::evaluate_collecting(std::slice::from_ref(&state),review,1,&rules,
            &weights,&mut result.matches,budget,health_placement) {
            result.evaluations.push(evaluation);
            selected=simulation_search::ranked(&result.evaluations)[0];
        }
    }
    // Preserve all ordinary and goal-reviewed candidates. Health review is a
    // separate full-match trial; no finite-horizon health claim selects advice.
    if health_candidate && health_review_needed(&result.evaluations[selected],&weights) {
        let review=health_review_strategy(&result.evaluations[selected].strategy,priority);
        let budget=result.matches+1;
        if let Ok(evaluation)=simulation_search::evaluate_collecting(std::slice::from_ref(&state),review,1,&rules,
            &weights,&mut result.matches,budget,health_placement) {
            result.evaluations.push(evaluation);
        }
    }
    let specialist=crate::preparation_specialist::evaluate(&state,&mut result,&rules,&weights,health_placement)?;
    // Share one mechanics-trial allowance. Healthy plans and explicit Win
    // requests do not pay for a class assignment; all old plans stay eligible.
    let assignment=if health_candidate && specialist.is_none() {
        crate::preparation_assignment::evaluate(&state,&mut result,&rules,&weights,health_placement)?
    }else{None};
    // A local goal route can worsen the complete match. Test the explicit
    // policy separately; never replace the existing policy globally.
    let setpiece=if health_candidate {
        crate::preparation_setpiece::evaluate(&state,&mut result,&rules,&weights,health_placement)?
    }else{None};
    let corner=if health_candidate {
        crate::preparation_corner::evaluate(&state,&mut result,&rules,&weights,health_placement)?
    }else{None};
    let rest=if health_candidate {
        crate::preparation_rest::evaluate(&state,&mut result,&rules,&weights,health_placement)?
    }else{None};
    selected=simulation_search::ranked(&result.evaluations)[0];
    Ok((result,selected,specialist,assignment,setpiece,corner,rest))
    };
    // Portfolio changes reuse only exact completed base-search summaries.
    // No simulated State or RNG future is injected into a different match.
    let base_key:[u8;32]=Sha256::digest(serde_json::to_vec(&(&state,priority,health_candidate,health_placement,
        crate::match_execution::private_fields(&state.contact_context))).map_err(|e|e.to_string())?).into();
    let (mut result,mut selected,mut specialist,mut assignment,mut setpiece,mut corner,mut rest,base_reused_matches)=if let Some(value)=cache.base(&base_key) {
        let reused=value.0.matches;(value.0,value.1,value.2,value.3,value.4,value.5,value.6,reused)
    }else{
        let value=compute_base()?;cache.store_base(base_key,value.clone());(value.0,value.1,value.2,value.3,value.4,value.5,value.6,0)
    };
    let mut refinement=if health_placement {
        use crate::preparation_refinement::{self,Trial};
        let incumbent=&result.evaluations[selected];
        let outcome=&incumbent.outcomes[0];
        let cost=outcome.metrics.added_injury_days*100.*weights.injuries+outcome.metrics.red_cards*200.*weights.cards;
        let evidence=if cost>0. && cost>=1000.*weights.winning {outcome.injury_formation.clone()}else{None};
        let mut trial=Trial {evidence,reason:"No applicable material injury delivery".into(),..Default::default()};
        if let Some(candidate)=trial.evidence.as_ref().and_then(|e|preparation_refinement::proposal(&incumbent.strategy,e)) {
            let before=result.matches;let index=result.evaluations.len();let budget=before+1;
            match simulation_search::evaluate(std::slice::from_ref(&state),candidate,1,&rules,&weights,&mut result.matches,budget) {
                Ok(evaluation)=>{
                    trial.attempted=result.matches>before;trial.complete=evaluation.complete;trial.invalid=evaluation.invalid.clone();
                    trial.utility=evaluation.worst_utility;trial.replays=evaluation.outcomes.iter().map(|o|o.replays).sum();
                    trial.reason=if trial.invalid.is_some() {"Illegal formation rejected before match"}
                        else if !trial.complete {"Incomplete native match remains unknown"}else{"Completed combined utility comparison"}.into();
                    result.evaluations.push(evaluation);selected=simulation_search::ranked(&result.evaluations)[0];
                    trial.selected=selected==index;
                },
                Err(error)=>{trial.attempted=result.matches>before;trial.invalid=Some(error);trial.reason="Candidate evaluation failed; incumbent retained".into();},
            }
        }
        Some(trial)
    }else{None};
    let mut portfolio=hints.map(|(hints,allocation)|{
        let mut report=crate::preparation_portfolio::extend(&state,&mut result,&mut selected,&rules,&weights,hints,allocation)?;
        report.base_reused_matches=base_reused_matches;Ok::<_,String>(report)
    }).transpose()?;
    let mut formation=formation_candidate.then(||crate::preparation_formation::evaluate(&state,&mut result,&rules,&weights));
    let mut tactics=if health_candidate {crate::preparation_tactics::evaluate(&state,&mut result,&rules,&weights,health_placement)?}else{None};
    // Rank exact completed candidates before spending the conditional-search match.
    let early_reused_candidates=if health_candidate {cache.retain(reuse::state_key(&state)?,&mut result.evaluations,&weights)?}else{0};
    let mut chase=if health_candidate {crate::preparation_chase::evaluate(&state,&mut result,&rules,&weights,health_placement)?}else{None};
    let mut late_rest=if health_candidate {crate::preparation_late_rest::evaluate(&state,&mut result,&rules,&weights,health_placement)?}else{None};
    // Policy alternatives are compared after full Follow scoring, within its
    // existing budget. The ordinary-stage prototype added cost without benefit.
    let manager_changes=None;
    selected=simulation_search::ranked(&result.evaluations)[0];
    let formation_index=formation.as_ref().and_then(|r|r.trial.as_ref()).map(|trial|simulation_search::key(&trial.strategy))
        .transpose()?.and_then(|key|result.evaluations.iter().position(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)));
    let specialist_index=specialist.as_ref().map(|trial|simulation_search::key(&trial.proposal.strategy))
        .transpose()?.and_then(|key|result.evaluations.iter().position(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)));
    let assignment_index=assignment.as_ref().map(|trial|simulation_search::key(&trial.proposal.strategy))
        .transpose()?.and_then(|key|result.evaluations.iter().position(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)));
    let setpiece_index=setpiece.as_ref().map(|trial|simulation_search::key(&trial.strategy))
        .transpose()?.and_then(|key|result.evaluations.iter().position(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)));
    let corner_index=corner.as_ref().map(|trial|simulation_search::key(&trial.strategy))
        .transpose()?.and_then(|key|result.evaluations.iter().position(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)));
    let rest_index=rest.as_ref().map(|trial|simulation_search::key(&trial.strategy))
        .transpose()?.and_then(|key|result.evaluations.iter().position(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)));
    let late_rest_index=late_rest.as_ref().map(|trial|simulation_search::key(&trial.strategy))
        .transpose()?.and_then(|key|result.evaluations.iter().position(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)));
    let reused_candidates=early_reused_candidates+cache.retain(reuse::state_key(&state)?,&mut result.evaluations,&weights)?;
    let previous_selected=selected;
    selected=simulation_search::ranked(&result.evaluations)[0];
    if let Some(trial)=&mut specialist {trial.selected=specialist_index==Some(selected);}
    if let Some(trial)=&mut assignment {trial.selected=assignment_index==Some(selected);}
    if let Some(trial)=&mut setpiece {trial.selected=setpiece_index==Some(selected);}
    if let Some(trial)=&mut corner {trial.selected=corner_index==Some(selected);}
    if let Some(trial)=&mut rest {trial.selected=rest_index==Some(selected);}
    if let Some(trial)=&mut late_rest {trial.selected=late_rest_index==Some(selected);}
    for review in [&mut tactics,&mut chase].into_iter().flatten() {
        let winner=simulation_search::key(&result.evaluations[selected].strategy)?;
        for trial in &mut review.trials {trial.selected=simulation_search::key(&trial.strategy)?==winner;}
    }
    if let Some(trial)=formation.as_mut().and_then(|r|r.trial.as_mut()) {trial.selected=formation_index==Some(selected);}
    if selected!=previous_selected {
        if let Some(report)=&mut portfolio {for trial in &mut report.trials {trial.selected=false;}}
        if let Some(trial)=&mut refinement {trial.selected=false;}
    }
    let (lineup,benched)=lineup(&state,&result.evaluations[selected].strategy)?;
    let out=Advice {reserve_players:None,follow:None,manager_changes,late_rest,chase,tactics,formation,rest,corner,setpiece,assignment,specialist,portfolio,refinement,human_side:side as u8,priority,scoring_objectives:weights,club:name(&state,side),opponent:name(&state,1-side),baseline:plan(&result.evaluations[0],&state).ok(),
        selected:plan(&result.evaluations[selected],&state)?,lineup,benched,matches:result.matches,
        completed_candidates:result.evaluations.iter().filter(|e|e.complete).count(),
        elapsed_ms:started.elapsed().as_millis() as u64,cache_hit:false,reused_candidates,reused_base_matches:base_reused_matches,
        reused_match_evaluations:evaluation_reuse.hits(),
        excluded_candidates:result.evaluations.iter().filter(|e|!e.complete).count()};
    let revision=cache.revision;cache.advice.retain(|(k,_,_)|*k!=key);
    cache.advice.push_front((key,revision,out.clone()));cache.advice.truncate(2);Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn additional_health_trial_requires_material_requested_health_cost() {
        let balanced=scoring_objectives(Priority::Balanced);
        let mut evaluation=review_evaluation(3.,[0.,0.],9.,100,&balanced);
        assert!(!health_review_needed(&evaluation,&balanced));
        evaluation.outcomes[0].metrics.added_injury_days=10.;
        assert!(health_review_needed(&evaluation,&balanced));
        assert!(health_review_needed(&evaluation,&scoring_objectives(Priority::Win)));
        evaluation.outcomes[0].metrics.added_injury_days=7.;
        assert!(health_review_needed(&evaluation,&scoring_objectives(Priority::PositionalXp)));
        assert!(health_review_needed(&evaluation,&scoring_objectives(Priority::Energy)));
        evaluation.complete=false;assert!(!health_review_needed(&evaluation,&balanced));
        evaluation.complete=true;evaluation.strategy.policy.native_health_review=true;
        assert!(!health_review_needed(&evaluation,&scoring_objectives(Priority::Energy)));
    }
    #[test]
    fn health_trial_restores_requested_preferences_only_when_win_moves_suppress_health() {
        let weights=scoring_objectives(Priority::Balanced);
        let mut strategy=review_evaluation(3.,[1.,0.],56.,100,&weights).strategy;
        strategy.policy.priority=Priority::Win;
        let before=serde_json::to_value(&strategy).unwrap();
        for requested in [Priority::Balanced,Priority::PositionalXp,Priority::Energy,Priority::Win] {
            let review=health_review_strategy(&strategy,requested);
            assert_eq!(review.policy.priority,requested);
            assert!(review.policy.native_reply_review && review.policy.native_health_review);
            assert_eq!(serde_json::to_value(&strategy).unwrap(),before);
            assert_eq!(serde_json::to_value(&review.objectives).unwrap(),serde_json::to_value(&strategy.objectives).unwrap());
        }
        strategy.policy.priority=Priority::PositionalXp;
        assert_eq!(health_review_strategy(&strategy,Priority::Balanced).policy.priority,Priority::PositionalXp);
        assert!(health_review_needed(&review_evaluation(3.,[1.,0.],56.,100,&scoring_objectives(Priority::Win)),
            &scoring_objectives(Priority::Win)),"Win requests also review a material injury");
    }
    #[test]
    fn additional_health_trial_cannot_replace_a_better_complete_plan() {
        let weights=scoring_objectives(Priority::Balanced);
        let incumbent=review_evaluation(3.,[1.,0.],26.,100,&weights);
        let losing=review_evaluation(0.,[0.,1.],0.,50,&weights);
        let mut values=vec![incumbent,losing];
        assert_eq!(simulation_search::ranked(&values)[0],0,"A clean loss cannot beat this injured win");
        values[1]=review_evaluation(3.,[1.,0.],0.,110,&weights);
        assert_eq!(simulation_search::ranked(&values)[0],1,"A completed healthy win can improve the actual combined outcome");
        values[1].complete=false;assert_eq!(simulation_search::ranked(&values)[0],0);
        values[1]=review_evaluation(3.,[1.,0.],26.,101,&weights);
        assert_eq!(simulation_search::ranked(&values)[0],0,"Equal utility with more search work keeps the incumbent");
    }
    pub(super) fn review_evaluation(points:f64,score:[f32;2],injuries:f64,replays:usize,weights:&simulation::Objectives)->simulation_search::Evaluation {
        let metrics=crate::simulation_metrics::TeamMetrics {goals_scored:score[0] as f64,
            goals_conceded:score[1] as f64,added_injury_days:injuries,..Default::default()};
        let utility=metrics.utility(weights,points);let benefits=metrics.benefits(points);
        simulation_search::Evaluation {strategy:Strategy {label:"Review fixture".into(),policy:Default::default(),
            objectives:Default::default(),management:Default::default(),talks:None,lineup:None,edits:vec![]},
            generation:0,complete:true,worst_utility:Some(utility),mean_utility:Some(utility),worst_benefits:Some(benefits),invalid:None,
            outcomes:vec![simulation_search::Outcome {reserve_choice_opportunity:false,possession_exit_opportunity:false,manager_change_opportunity:false,late_chase_opportunity:false,late_lead_opportunity:false,late_rest_opportunity:false,rest_opportunity:false,opponent_corner_goal:false,setpiece_opportunity:false,injury_formation:None,reused_scenario:None,scenario:0,complete:true,stop:"Full-time".into(),
                failure:None,score,cup_result:None,utility,benefits,metrics,decisions:1,replays,elapsed_ms:0}]}
    }
    #[test]
    fn final_review_can_test_a_healthy_draw_instead_of_an_injured_win() {
        let state=kickoff();let weights=scoring_objectives(Priority::Balanced);
        let values=vec![review_evaluation(3.,[2.,1.],26.,100,&weights),review_evaluation(1.,[2.,2.],0.,100,&weights)];
        assert_eq!(simulation_search::ranked(&values)[0],1);
        assert_eq!(review_candidate(&state,&values,0,&weights),Some(1));
        let weights=scoring_objectives(Priority::Win);
        let values=vec![review_evaluation(3.,[2.,1.],26.,100,&weights),review_evaluation(1.,[2.,2.],0.,100,&weights)];
        assert_eq!(review_candidate(&state,&values,0,&weights),Some(1),"Win priority retains the injury cost");
    }
    #[test]
    fn review_prior_keeps_unknown_and_already_reviewed_plans_out_and_breaks_ties_by_cost() {
        let state=kickoff();let weights=scoring_objectives(Priority::Balanced);
        let mut values=vec![review_evaluation(1.,[1.,1.],0.,100,&weights),review_evaluation(1.,[1.,1.],0.,90,&weights)];
        assert_eq!(review_candidate(&state,&values,1,&weights),Some(1));
        values[1].complete=false;
        assert_eq!(review_candidate(&state,&values,0,&weights),Some(0));
        values[1].complete=true;values[1].strategy.policy.native_reply_review=true;
        assert_eq!(review_candidate(&state,&values,0,&weights),Some(0));
        let weights=simulation::Objectives {winning:0.,..Default::default()};
        let values=vec![review_evaluation(3.,[2.,0.],0.,100,&weights),review_evaluation(1.,[1.,1.],0.,90,&weights)];
        assert_eq!(review_candidate(&state,&values,0,&weights),None,"No result headroom when winning has zero weight");
    }
    #[test]
    fn review_prior_does_not_turn_a_two_goal_league_loss_into_a_hypothetical_win() {
        let state=kickoff();let weights=scoring_objectives(Priority::Balanced);
        let loss=review_evaluation(0.,[1.,3.],0.,100,&weights);
        assert_eq!(result_after_preventing_goal(&state,&loss.outcomes[0]),Some(0.));
        let loss=review_evaluation(0.,[1.,2.],0.,100,&weights);
        assert_eq!(result_after_preventing_goal(&state,&loss.outcomes[0]),Some(1.));
    }
    #[test]
    fn review_prior_uses_aggregate_rules_and_setup_club_mapping() {
        let mut state=kickoff();let weights=scoring_objectives(Priority::Balanced);
        state.cup=Some(crate::cup_fixture::StateContext {competition:"main_cup".into(),setup_clubs:[1,0],shootout:None,
            fixture:crate::cup_fixture::Fixture {round:"final".into(),part:0,part_count:1,away_goals:false,first_leg_score:None,group:None}});
        let drawn=review_evaluation(0.,[1.,1.],0.,100,&weights);
        assert_eq!(result_after_preventing_goal(&state,&drawn.outcomes[0]),Some(3.),"Native winner one maps to logical human zero");
        state.cup.as_mut().unwrap().setup_clubs=[0,1];
        let f=&mut state.cup.as_mut().unwrap().fixture;f.round="2".into();f.part=1;f.part_count=2;f.first_leg_score=Some([0.,3.]);
        let lost=review_evaluation(0.,[1.,2.],0.,100,&weights);
        assert_eq!(result_after_preventing_goal(&state,&lost.outcomes[0]),Some(0.),"The prior leg still prevents qualification");
        let f=&mut state.cup.as_mut().unwrap().fixture;f.first_leg_score=Some([1.,0.]);
        assert_eq!(result_after_preventing_goal(&state,&lost.outcomes[0]),Some(3.));
    }
    #[test]
    fn preparation_priorities_rank_completed_outcomes_without_changing_tactical_objectives() {
        use crate::simulation_metrics::TeamMetrics;
        let fit_loss=TeamMetrics::default();
        let injured_draw=TeamMetrics {added_injury_days:121.,..Default::default()};
        let balanced=scoring_objectives(Priority::Balanced);let win=scoring_objectives(Priority::Win);
        assert_eq!(serde_json::to_value(balanced).unwrap(),serde_json::to_value(simulation::Objectives::default()).unwrap());
        assert!(fit_loss.utility(&balanced,0.)>injured_draw.utility(&balanced,1.));
        assert!(injured_draw.utility(&win,1.)<fit_loss.utility(&win,0.));
        let training=TeamMetrics {positional_xp:200.,..Default::default()};
        let victory=TeamMetrics {goals_scored:1.,..Default::default()};
        assert!(victory.utility(&balanced,3.)>training.utility(&balanced,1.));
        assert!(training.utility(&scoring_objectives(Priority::PositionalXp),1.)>victory.utility(&scoring_objectives(Priority::PositionalXp),3.));
        let tired_win=TeamMetrics {energy_spent:500.,goals_scored:1.,..Default::default()};
        assert!(tired_win.utility(&balanced,3.)>fit_loss.utility(&balanced,1.));
        assert!(fit_loss.utility(&scoring_objectives(Priority::Energy),1.)>tired_win.utility(&scoring_objectives(Priority::Energy),3.));
        // Outcome preferences are separate from the objectives configured on
        // simulated human actions, avoiding a second application of the scale.
        assert_eq!(simulation::Rules::default().objectives[0].positional_xp,1.);
    }
    fn kickoff()->State {serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap()}
    fn away()->State {serde_json::from_str(include_str!("../../tests/fixtures/constructed-away-kickoff.json")).unwrap()}
    fn managed()->State {serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-preparation-kickoff.json")).unwrap()}
    #[test]
    fn manager_effect_summary_uses_the_deployed_human_side_and_existing_skill_assessment() {
        use crate::{manager_motivation::Kind,movement::SkillGate,simulation_adversarial::Talks};
        let mut blocked=0;
        for away in [false,true] {for kind in [Kind::Yell,Kind::Inspire,Kind::Relax,Kind::Important] {
            let state=crate::simulation_metrics::unlocked_preparation_fixture(away);
            let strategy=Strategy{label:"Manager explanation".into(),policy:Default::default(),objectives:Default::default(),
                management:Default::default(),lineup:None,edits:vec![],talks:Some(Talks{kickoff:Some(kind),halftime:None})};
            let prepared=simulation_search::deploy(&state,&strategy).unwrap();
            let assessment=crate::formation_matchup::assess_for_advice(&prepared).unwrap();
            let before=crate::match_checkpoint::state_digest(&prepared).unwrap();
            let summary=manager_plan_prepared(&prepared,&strategy,Some(&assessment)).unwrap().unwrap();
            let effects=summary.kickoff_effects.unwrap();assert_eq!(effects.kind,kind);
            let side=simulation_search::human_side(&prepared).unwrap();
            assert_eq!(effects.field_players,prepared.contact_context.restarts[side].roster.as_ref().unwrap().active.len());
            let audit=&prepared.manager_motivation.as_ref().unwrap().boundaries[0].effects[side];
            assert_eq!(effects.squad_energy_spent,audit.squad_energy_spent);
            assert_eq!(effects.inspiration_range.is_some(),kind==Kind::Inspire);
            let expected=assessment.opponent_finishing_skills.iter().filter(|p|matches!(p.budget.gate,SkillGate::MotivationStop|SkillGate::MotivationSkip))
                .map(|p|(&p.name,p.action)).collect::<Vec<_>>();
            assert_eq!(effects.goalkeeper_skill_blocks.iter().map(|p|(&p.player,p.action.as_str())).collect::<Vec<_>>(),expected);
            blocked+=effects.goalkeeper_skill_blocks.len();
            assert_eq!(before,crate::match_checkpoint::state_digest(&prepared).unwrap());
            let unknown=manager_plan_prepared(&prepared,&strategy,None).unwrap().unwrap().kickoff_effects.unwrap();
            assert!(unknown.goalkeeper_skill_blocks.is_empty(),"No invented protection when skill assessment is unavailable");
        }}
        assert!(blocked>0,"The fixture must exercise a real selected-state skill gate");
    }
    #[test]
    fn captured_paid_talks_preserve_field_effects_and_constrain_regeneration() {
        use crate::{manager_motivation::Kind,match_motivation::Context,simulation_adversarial::Talks};
        use std::sync::Arc;
        let fixture=managed();
        for away in [false,true] {for kind in [Kind::Yell,Kind::Inspire,Kind::Relax,Kind::Important] {
            let mut t=(**fixture.manager_motivation.as_ref().unwrap().preparation.as_ref().unwrap()).clone();
            t.account.levels=[2;4];t.account.fame=vec![100];t.kickoff=Some(kind);
            if away {
                t.base.sides.swap(0,1);t.base.draw_snapshot.human.swap(0,1);
                t.base.contact_context.restarts.swap(0,1);t.base.contact_context.game.teams.swap(0,1);
            }
            let mut ai=fixture.native_ai_snapshot.clone();
            if away {ai.as_mut().unwrap().teams.swap(0,1);}
            let context=|t:&Arc<crate::match_motivation::Preparation>|Context {
                account:t.account.clone(),ai_eligible:t.ai_eligible,ai_team:t.ai_team.clone(),
                league:t.league.clone(),cup:t.cup.clone(),boundaries:vec![],captured_kickoff:t.captured_kickoff,
                native_field_projection:false,preparation:Some(t.clone())};
            let unpaid=Arc::new(t.clone());
            let mut reference=crate::simulation_save::initialize_kickoff((*unpaid.base).clone(),Some(context(&unpaid)),Some(kind)).unwrap();
            reference.native_ai_snapshot=ai.clone();
            let mut after_payment=reference.manager_motivation.as_ref().unwrap().account.clone();
            let selected=after_payment.selected[0].unwrap();
            after_payment.processed=[false,false];after_payment.selected=[None,None];
            t.account=after_payment;t.captured_kickoff=Some(selected);
            let t=Arc::new(t);
            let mut observed=crate::simulation_save::initialize_kickoff((*t.base).clone(),Some(context(&t)),None).unwrap();
            observed.native_ai_snapshot=ai;
            observed.manager_motivation.as_ref().unwrap().validate_checkpoint(1).unwrap();
            let paid=&observed.manager_motivation.as_ref().unwrap().boundaries[0].payment;
            assert!(paid.already_paid);assert_eq!(paid.cost,0.);
            assert_eq!(serde_json::to_vec(&observed.manager_motivation.as_ref().unwrap().account).unwrap(),
                serde_json::to_vec(&reference.manager_motivation.as_ref().unwrap().account).unwrap());
            // Compare complete field state, including private caches and all RNG.
            let mut a=observed.clone();a.manager_motivation=None;
            reference.manager_motivation=None;
            assert_eq!(crate::match_checkpoint::state_digest(&a).unwrap(),crate::match_checkpoint::state_digest(&reference).unwrap());
            let mut strategy=Strategy{label:"Keep purchased talk".into(),policy:Default::default(),objectives:Default::default(),
                management:Default::default(),lineup:Some(simulation_search::current_lineup(&observed).unwrap()),edits:vec![],talks:None};
            let rebuilt=simulation_search::deploy(&observed,&strategy).unwrap();
            assert_eq!(crate::match_checkpoint::state_digest(&observed).unwrap(),crate::match_checkpoint::state_digest(&rebuilt).unwrap());
            let plan=manager_plan(&observed,&strategy).unwrap().unwrap();assert!(plan.kickoff.already_paid);
            for replacement in [None,Some(Kind::Yell),Some(Kind::Inspire),Some(Kind::Relax),Some(Kind::Important)] {
                strategy.talks=Some(Talks{kickoff:replacement,halftime:None});
                assert_eq!(simulation_search::deploy(&observed,&strategy).is_ok(),replacement==Some(kind));
            }
            // A portable execution packet must retain the paid-choice constraint.
            let packet=crate::match_execution::Snapshot::capture(&observed.contact_context).unwrap();
            let bytes=serde_json::to_vec(&(observed.clone(),packet)).unwrap();
            let (mut restored,packet):(State,crate::match_execution::Snapshot)=serde_json::from_slice(&bytes).unwrap();
            restored.contact_context=packet.restore(&restored.contact_context).unwrap();
            assert_eq!(crate::match_checkpoint::state_digest(&restored).unwrap(),crate::match_checkpoint::state_digest(&observed).unwrap());
        }}
    }
    #[test]
    fn managed_regeneration_rebuilds_the_paid_starting_xi_for_all_four_talks() {
        use crate::{manager_motivation::Kind,simulation_adversarial::LineupEdit};
        use std::sync::Arc;
        let captured=managed();
        for kind in [Kind::Yell,Kind::Inspire,Kind::Relax,Kind::Important] {
            // Explicitly synthetic capabilities: actual fixture profile has
            // these abilities locked. No source save or captured state changes.
            let mut template=(**captured.manager_motivation.as_ref().unwrap().preparation.as_ref().unwrap()).clone();
            template.account.levels=[2;4];template.account.fame=vec![100];template.kickoff=Some(kind);
            let template=Arc::new(template);
            let manager=crate::match_motivation::Context {
                account:template.account.clone(),ai_eligible:template.ai_eligible,ai_team:template.ai_team.clone(),
                league:template.league.clone(),cup:template.cup.clone(),boundaries:vec![],captured_kickoff:None,native_field_projection:false,preparation:Some(template.clone()),
            };
            let mut paid=crate::simulation_save::initialize_kickoff((*template.base).clone(),Some(manager),Some(kind)).unwrap();
            paid.native_ai_snapshot=captured.native_ai_snapshot.clone();
            let original=serde_json::to_value(&paid).unwrap();
            let old=paid.contact_context.restarts[0].roster.as_ref().unwrap();
            let outgoing=old.active.iter().find(|m|old.players[m.manage_id as usize].placement().unwrap()!=[3.,0.]).unwrap().manage_id as usize;
            let incoming=(0..old.players.len()).find(|i|!old.active.iter().any(|a|a.manage_id as usize==*i)
                && !old.players[*i].member("trauma").is_some_and(Value::truthy)
                && !crate::roster::card_status(&old.players[*i],old.match_id.as_deref().unwrap()).unwrap().banned).unwrap();
            let strategy=Strategy {talks:None,label:"Synthetic paid replacement".into(),policy:Default::default(),objectives:Default::default(),
                management:Default::default(),lineup:None,edits:vec![LineupEdit::Replace {outgoing,incoming}]};
            let rebuilt=simulation_search::deploy(&paid,&strategy).unwrap();
            let context=rebuilt.manager_motivation.as_ref().unwrap();
            assert!(Arc::ptr_eq(context.preparation.as_ref().unwrap(),&template));
            assert_eq!(serde_json::to_value(&context.account).unwrap(),original["manager_motivation"]["account"]);
            assert_eq!(context.boundaries.len(),1);
            assert_eq!(serde_json::to_value(&context.boundaries).unwrap(),original["manager_motivation"]["boundaries"]);
            assert_eq!(serde_json::to_value(&rebuilt.contact_context.campaign_generator).unwrap(),original["contact_context"]["campaign_generator"]);
            assert_eq!(serde_json::to_value(&rebuilt.contact_context.restarts[1]).unwrap(),original["contact_context"]["restarts"][1]);
            let roster=rebuilt.contact_context.restarts[0].roster.as_ref().unwrap();
            assert!(roster.active.iter().any(|m|m.manage_id as usize==incoming));
            assert!(!roster.active.iter().any(|m|m.manage_id as usize==outgoing));
            for man in &roster.active {
                let runtime=man.runtime.as_ref().unwrap();
                let count=runtime.patches.iter().filter(|p|p.id=="luck").count();
                assert_eq!(count,usize::from(matches!(kind,Kind::Yell|Kind::Important)));
            }
            let decoded:State=serde_json::from_value(serde_json::to_value(&paid).unwrap()).unwrap();
            let resumed=simulation_search::deploy(&decoded,&strategy).unwrap();
            assert_eq!(serde_json::to_value(&rebuilt).unwrap(),serde_json::to_value(resumed).unwrap());
            assert_eq!(serde_json::to_value(&paid).unwrap(),original);
            let mut talk_strategy=strategy.clone();
            talk_strategy.talks=Some(crate::simulation_adversarial::Talks {kickoff:Some(kind),halftime:None});
            let plan=manager_plan(&paid,&talk_strategy).unwrap().unwrap();
            assert_eq!(plan.kickoff.kind,Some(kind));assert!(plan.kickoff.cost>0.);
            assert_eq!(plan.halftime.cost,0.);
            assert_eq!(plan.halftime_choice,if kind==Kind::Important {Some(kind)} else {None});
        }
    }
    #[test]
    fn managed_preparation_rejects_missing_templates_and_active_native_plans() {
        let state=managed();validate(&state).unwrap();
        let mut old=state.clone();old.manager_motivation.as_mut().unwrap().preparation=None;
        assert!(validate(&old).unwrap_err().contains("template"));
        let mut active=state.clone();active.native_ai_snapshot.as_mut().unwrap().teams[1].armed=true;
        assert!(validate(&active).is_err());
    }
    #[test]
    fn managed_saved_edits_use_the_loaded_squad_and_preserve_previous_preparation() {
        use crate::simulation_adversarial::LineupEdit;
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-saved-unavailable-placements-kickoff.json")).unwrap();
        let r=state.contact_context.restarts[0].roster.as_ref().unwrap();
        assert_eq!(r.active.len(),9);
        assert_eq!(r.players.iter().filter(|p|p.placement().unwrap()[1]>=0.).count(),11);
        let original=serde_json::to_value(&state).unwrap();
        let mut strategy=Strategy {talks:None,label:"Actual saved squad".into(),policy:Default::default(),objectives:Default::default(),
            management:Default::default(),lineup:None,edits:vec![LineupEdit::Swap {first:8,second:9}]};
        let mut baseline=strategy.clone();baseline.edits.clear();
        let (shown,_)=lineup(&state,&baseline).unwrap();
        assert_eq!(shown.len(),9);assert!(!shown.iter().any(|p|[4,17].contains(&p.manage_id)));
        let swapped=simulation_search::deploy(&state,&strategy).unwrap();
        let after=swapped.contact_context.restarts[0].roster.as_ref().unwrap();
        assert_eq!(after.active.len(),9);
        assert_eq!(after.players[8].placement().unwrap(),r.players[9].placement().unwrap());
        strategy.edits=vec![LineupEdit::Replace {outgoing:15,incoming:5}];
        let replaced=simulation_search::deploy(&state,&strategy).unwrap();
        let after=replaced.contact_context.restarts[0].roster.as_ref().unwrap();
        assert!(after.active.iter().any(|m|m.manage_id==5));assert!(!after.active.iter().any(|m|m.manage_id==15));
        assert!(!after.active.iter().any(|m|[4,17].contains(&m.manage_id)));
        strategy.edits=vec![LineupEdit::Move {manage_id:8,offset:[0,0]}];
        for input in [&state,&replaced] {
            let same=simulation_search::deploy(input,&strategy).unwrap();
            assert_eq!(serde_json::to_value(same).unwrap(),serde_json::to_value(input).unwrap());
        }
        for changed in [&swapped,&replaced] {
            assert_eq!(serde_json::to_value(&changed.draw_snapshot).unwrap(),original["draw_snapshot"]);
            assert_eq!(serde_json::to_value(&changed.native_ai_snapshot).unwrap(),original["native_ai_snapshot"]);
            assert_eq!(serde_json::to_value(&changed.contact_context.campaign_generator).unwrap(),original["contact_context"]["campaign_generator"]);
            assert_eq!(changed.contact_context.restarts[1].roster.as_ref().unwrap().players,state.contact_context.restarts[1].roster.as_ref().unwrap().players);
        }
        assert_eq!(serde_json::to_value(&state).unwrap(),original);
    }
    #[test]
    fn coordinated_setup_is_scenario_relative_and_preserves_opponent_and_all_rng() {
        let strategy=Strategy {talks:None,label:"Coordinated preparation".into(),policy:Default::default(),
            objectives:Default::default(),management:Default::default(),lineup:None,
            edits:vec![crate::simulation_adversarial::LineupEdit::Setup {use_top:true,defense_preset:0}]};
        for input in [kickoff(),away()] {
            let state=human_perspective(&input).unwrap();
            let before=serde_json::to_value(&state).unwrap();
            let side=simulation_search::human_side(&state).unwrap();
            let deployed=simulation_search::deploy(&state,&strategy).unwrap();
            let selected=simulation_search::current_lineup(&deployed).unwrap();
            assert_eq!(selected.len(),11);
            let mut expected=state.contact_context.restarts[side].roster.as_ref().unwrap().clone();
            crate::formation_repair::setup(&mut expected,
                state.contact_context.restarts[1-side].roster.as_ref().unwrap(),
                crate::formation_repair::SetupOptions {use_top:true,..Default::default()},
                &mut state.contact_context.campaign_generator.clone(),&mut vec![]).unwrap();
            for p in &selected {
                assert_eq!(p.placement,expected.players[p.manage_id].placement().unwrap());
                assert_eq!(p.primary_class,expected.players[p.manage_id].selected_class().unwrap());
            }
            assert_eq!(serde_json::to_value(&deployed.draw_snapshot).unwrap(),before["draw_snapshot"]);
            assert_eq!(serde_json::to_value(&deployed.native_ai_snapshot).unwrap(),before["native_ai_snapshot"]);
            assert_eq!(serde_json::to_value(&deployed.contact_context.campaign_generator).unwrap(),before["contact_context"]["campaign_generator"]);
            assert_eq!(deployed.contact_context.restarts[1-side].roster.as_ref().unwrap().players,
                state.contact_context.restarts[1-side].roster.as_ref().unwrap().players);
            assert_eq!(serde_json::to_value(&state).unwrap(),before);
            let mut injured=state.clone();
            let unavailable=selected.iter().find(|p|p.placement!=[3.,0.]).unwrap().manage_id;
            let p=&mut injured.contact_context.restarts[side].roster.as_mut().unwrap().players[unavailable];
            p.put("trauma",Value::Number(5.)).unwrap();
            p.put("trauma_recover",Value::Number(5.)).unwrap();
            let adjusted=simulation_search::deploy(&injured,&strategy).unwrap();
            assert!(!simulation_search::current_lineup(&adjusted).unwrap().iter().any(|p|p.manage_id==unavailable));
            assert!(strategy.lineup.is_none(),"Do not freeze the first scenario's XI");
        }
    }
    #[test]
    fn away_perspective_changes_only_policy_mapping_not_native_state() {
        let state=away();let before=serde_json::to_value(&state).unwrap();
        let normalized=human_perspective(&state).unwrap();
        assert_eq!(simulation_search::human_side(&normalized).unwrap(),1);
        let mut expected=before.clone();expected["sides"]=serde_json::json!([1,0]);
        assert_eq!(serde_json::to_value(&normalized).unwrap(),expected);
        assert_eq!(serde_json::to_value(state).unwrap(),before);
    }
    #[test]
    fn away_deployment_changes_the_human_squad_without_touching_opponent_or_rng() {
        let state=human_perspective(&away()).unwrap();
        let mut lineup=simulation_search::current_lineup(&state).unwrap();
        let old=lineup[1].placement;
        let free=(1..10).flat_map(|y|(0..7).map(move|x|[x as f32,y as f32]))
            .find(|p|!lineup.iter().any(|m|m.placement==*p)).unwrap();
        lineup[1].placement=free;
        let strategy=Strategy {talks:None,label:"Away formation".into(),policy:Default::default(),objectives:Default::default(),
            management:Default::default(),lineup:Some(lineup),edits:vec![]};
        let prepared=simulation_search::deploy(&state,&strategy).unwrap();
        assert_eq!(prepared.contact_context.restarts[0].roster.as_ref().unwrap().players,
            state.contact_context.restarts[0].roster.as_ref().unwrap().players);
        assert_eq!(serde_json::to_value(&prepared.draw_snapshot).unwrap(),serde_json::to_value(&state.draw_snapshot).unwrap());
        assert_eq!(serde_json::to_value(&prepared.native_ai_snapshot).unwrap(),serde_json::to_value(&state.native_ai_snapshot).unwrap());
        assert_eq!(serde_json::to_value(&prepared.contact_context.campaign_generator).unwrap(),serde_json::to_value(&state.contact_context.campaign_generator).unwrap());
        let (display,_)=super::lineup(&state,&strategy).unwrap();
        assert!(display.iter().any(|m|m.placement==free && m.previous_placement==old));
        assert!(prepared.scene.players.iter().filter(|p|p.team==1).all(|p|p.id>=100));
        assert_eq!(free,[0.,1.]);
        let moved_id=strategy.lineup.as_ref().unwrap()[1].manage_id;
        let field_id=prepared.contact_context.restarts[1].roster.as_ref().unwrap().active.iter()
            .find(|m|m.manage_id as usize==moved_id).unwrap().field_id;
        let moved=prepared.scene.players.iter().find(|p|p.id==field_id).unwrap();
        assert_eq!([moved.x,moved.y],[10,6],"native away-side formation coordinates");
    }
    #[test]
    fn preparation_rejects_match_progress_and_pending_native_plans() {
        let state=kickoff();validate(&state).unwrap();
        let mut changed=state.clone();changed.contact_context.game.duration=2.;assert!(validate(&changed).is_err());
        let mut changed=state.clone();changed.native_ai_snapshot.as_mut().unwrap().teams[1].armed=true;assert!(validate(&changed).is_err());
        let mut changed=state.clone();changed.contact_context.restarts[0].roster.as_mut().unwrap().statistics.as_mut().unwrap()
            .trace.put("last_action_pass",Value::Text("action_pass".into())).unwrap();assert!(validate(&changed).is_err());
    }
    #[test]
    fn recommended_lineup_has_named_changes_without_mutating_the_capture() {
        let state=kickoff();let before=serde_json::to_value(&state).unwrap();
        let mut lineup=simulation_search::current_lineup(&state).unwrap();
        let player=lineup.iter_mut().find(|p|p.placement!=[3.,0.]).unwrap();
        let id=player.manage_id;
        let position=[player.placement[0],player.placement[1]+1.];player.placement=position;
        let strategy=Strategy {talks:None,label:"Formation test".into(),policy:Default::default(),objectives:Default::default(),
            management:Default::default(),lineup:Some(lineup),edits:vec![]};
        let (out,_)=super::lineup(&state,&strategy).unwrap();
        let changed=out.iter().find(|p|p.manage_id==id).unwrap();
        assert_eq!(changed.placement,position);assert_ne!(changed.previous_placement,position);assert!(!changed.name.is_empty());
        assert_eq!(serde_json::to_value(state).unwrap(),before);
    }
}

#[cfg(test)]
mod reserve_list_tests {
 use super::*;
 #[test]
 fn unchanged_lineup_still_lists_all_reserves_and_preserves_the_change_list(){
  let s:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
  let strategy=Strategy{label:"Unchanged".into(),policy:Default::default(),objectives:Default::default(),management:Default::default(),talks:None,lineup:None,edits:vec![]};
  let before=crate::match_checkpoint::state_digest(&s).unwrap();let (xi,changes)=lineup(&s,&strategy).unwrap();
  let names=reserve_players(&s,&strategy).unwrap();let side=simulation_search::human_side(&s).unwrap();
  assert_eq!(xi.len()+names.len(),s.contact_context.restarts[side].roster.as_ref().unwrap().players.len());
  assert!(!names.is_empty());assert!(changes.is_empty());assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
 }
}
