//! Bounded preparation search scored under the actual live Follow policy.
use crate::{format::Result,simulation::{self,State,Rules,Objectives},simulation_adversarial::Strategy,
    simulation_search::{self,Evaluation,Outcome,Search,Options},follow_simulation,match_policy::Policy};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use std::{collections::VecDeque,time::Instant};
#[path="follow_manager_changes.rs"]
mod manager_changes;
pub use manager_changes::{Report as ManagerReview,compare as compare_manager_changes};
#[cfg(feature="wing-kickoff-review")]
#[path="follow_wing_kickoff.rs"]
mod wing_kickoff;
#[cfg(feature="wing-kickoff-review")]
pub use wing_kickoff::compare as compare_wing_kickoff;
#[cfg(feature="possession-exit-review")]
#[path="follow_possession_exit.rs"]
mod possession_exit;
#[cfg(feature="possession-exit-review")]
pub use possession_exit::compare as compare_possession_exit;
#[cfg(feature="follow-restart-review")]
#[path="follow_restart_changes.rs"]
mod restart_changes;
#[cfg(feature="follow-restart-review")]
pub use restart_changes::compare as compare_restart_changes;
#[path="follow_cached_preparation.rs"]
mod cached_preparation;
use cached_preparation::CachedPreparation;
#[derive(Clone,Default,Serialize)]
pub struct Work {
 pub control_matches:usize,pub resumed_continuations:usize,pub review_trials:usize,pub conservative_error_reservations:usize,
 pub completed_cache_hits:usize,pub retained_prefix_hits:usize,pub budget_deferrals:usize,pub worked_reported_forecasts:usize,
 pub reservation_inspections:usize,pub reservation_forecasts:usize,pub reservation_cache_hits:usize,
 #[cfg(feature="reserve-root-reuse")]
 pub reserve_prefix_hits:usize,
 #[cfg(feature="reserve-root-reuse")]
 pub reserve_prefix_skipped_forecasts:usize,
 #[cfg(feature="reserve-early-reuse")]
 pub reserve_early_prefix_hits:usize,
 #[cfg(feature="reserve-early-reuse")]
 pub reserve_early_skipped_forecasts:usize,
 #[cfg(feature="reserve-early-reuse")]
 pub reserve_control_continuations:usize,
 #[cfg(feature="reserve-early-reuse")]
 pub reserve_control_forecasts:usize,
 #[cfg(feature="reserve-early-reuse")]
 pub unmeasured_reserve_failures:usize,
}
struct Entry {key:[u8;32],prepared:CachedPreparation,outcomes:VecDeque<([u8;32],Outcome)>,bound:Option<([u8;32],follow_simulation::RemainingWork)>}
/// Bounded caller-owned memory. No process-global cache or cached unknown score.
#[derive(Default)]
pub struct Evaluator {entries:VecDeque<Entry>,observations:VecDeque<([u8;32],crate::opponent_observation::Actions)>,
 #[cfg(feature="possession-cache-isolation")] pub(super) tactical_cache:Option<Box<Evaluator>>,
 #[cfg(feature="possession-cache-isolation")] pub(super) single_entry:bool,
 review_pins:std::collections::BTreeSet<[u8;32]>,pub work:Work}
#[derive(Serialize)]
pub struct ResultSet {pub search:Search,pub work:Work,#[serde(skip_serializing_if="Option::is_none")] pub formation:Option<FormationCoverage>,
 #[serde(skip_serializing_if="Option::is_none")] pub manager_changes:Option<ManagerReview>}
#[derive(Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Refinement {Reserves,Broad,Coordinated,Complete}
#[derive(Clone,Serialize)]
pub struct FormationCoverage {pub initial_shape:[usize;4],pub attempted:usize,pub completed:usize,pub added:bool,
 #[serde(skip_serializing_if="Option::is_none")] pub diversity:Option<ShapeDiversity>,
 #[serde(skip_serializing_if="Option::is_none")] pub counterplay:Option<CounterplayReview>,
 #[serde(skip_serializing_if="Option::is_none")] pub reinforcement:Option<ReinforcementReview>,
 #[serde(skip_serializing_if="Option::is_none")] pub finishing_reserve:Option<FinishingReserveReview>,
 #[serde(skip_serializing_if="Option::is_none")] pub directed_attack:Option<AttackReview>}
#[derive(Clone,Serialize)]
pub struct FinishingReserveReview {pub parent:Option<Strategy>,pub incumbent:Option<Evaluation>,pub used_before:usize,
 pub inspected:usize,pub proposed:usize,pub inspection_ms:f64,pub trial:Option<AttackTrial>,pub stop:String}
#[derive(Clone,Serialize)]
pub struct AttackReview {pub incumbent:Option<Evaluation>,pub used_before:usize,pub prefix_evaluations:usize,
 pub inspected:usize,pub proposed:usize,pub trial:Option<AttackTrial>,pub stop:String,
 pub protected_response_units:usize,pub contribution_aware:bool,pub used_before_response:Option<usize>}
#[derive(Clone,Serialize)]
pub struct AttackTrial {pub proposal:crate::formation_attack::Proposal,pub evaluation_index:usize,
 pub selected:bool,pub comparison:Option<CounterplayComparison>}
#[derive(Clone,Serialize)]
pub struct ReinforcementTrial {pub proposal:crate::formation_reinforcement::Proposal,pub evaluation_index:usize,
 pub comparison:Option<CounterplayComparison>}
#[derive(Clone,Serialize)]
pub struct ReinforcementReview {pub incumbent:Option<Evaluation>,pub used_before:usize,pub inspected:usize,
 pub proposed:usize,pub trials:Vec<ReinforcementTrial>,pub stop:String}
#[derive(Clone,Serialize)]
pub struct ShapeDiversity {pub target:usize,pub attempted_shapes:Vec<[usize;4]>,pub completed_shapes:Vec<[usize;4]>,pub added_candidates:usize,pub stop:String}
#[derive(Clone,Serialize)]
pub struct CounterplayTrial {pub proposal:crate::formation_counterplay::Proposal,pub compared:bool,pub complete:bool,
 pub selected:bool,pub utility:Option<f64>,#[serde(skip_serializing_if="Option::is_none")] pub failure:Option<String>,
 #[serde(skip_serializing_if="Option::is_none")] pub comparison:Option<CounterplayComparison>}
/// Whole-match consequences relative to the completed pre-expert plan.
/// These are coupled replay differences, not an isolated effect of the screen.
#[derive(Clone,Serialize)]
pub struct CounterplayComparison {pub score_before:[f32;2],pub score_after:[f32;2],pub utility_delta:f64,
 pub qualified_before:Option<bool>,pub qualified_after:Option<bool>,pub metrics_delta:crate::simulation_metrics::TeamMetrics}
fn counterplay_comparison(before:&Evaluation,after:&Evaluation)->Option<CounterplayComparison> {
 if !before.complete || !after.complete || before.outcomes.len()!=1 || after.outcomes.len()!=1 {return None;}
 let a=&before.outcomes[0];let b=&after.outcomes[0];
 if !a.complete || !b.complete || a.failure.is_some() || b.failure.is_some() {return None;}
 let mut delta=crate::simulation_metrics::TeamMetrics::default();
 macro_rules! difference {($($field:ident),*)=>{$(delta.$field=b.metrics.$field-a.metrics.$field;)*};}
 difference!(development_xp,loan_appearances,goals_scored,goals_conceded,assists,saves,tackles,positional_xp,yellow_cards,red_cards,added_injury_days,
  energy_spent,shots,opponent_shots,opponent_corners);
 Some(CounterplayComparison{score_before:a.score,score_after:b.score,utility_delta:after.worst_utility?-before.worst_utility?,
  qualified_before:a.cup_result.as_ref().and_then(|c|c.qualified).map(|q|q==0),
  qualified_after:b.cup_result.as_ref().and_then(|c|c.qualified).map(|q|q==0),metrics_delta:delta})
}
#[derive(Clone,Serialize)]
pub struct CounterplayReview {pub inspected:usize,pub bonus_zone_pruned:usize,pub progression_rejected:usize,
 pub proposed:usize,pub static_limit_reached:bool,pub trials:Vec<CounterplayTrial>,pub stop:String,
 #[serde(skip_serializing_if="Option::is_none")] pub incumbent:Option<Evaluation>,
 #[serde(skip_serializing_if="Option::is_none")] pub observed_opponent:Option<crate::opponent_observation::Actions>}

fn expert_screen(states:&[State],rules:&Rules,weights:&Objectives,search:&mut Search,evaluator:&mut Evaluator,budget:usize)->CounterplayReview {
 let mut review=CounterplayReview{inspected:0,bonus_zone_pruned:0,progression_rejected:0,proposed:0,
  static_limit_reached:false,trials:vec![],stop:"Insufficient reserved budget".into(),incumbent:None,observed_opponent:None};
 let incumbent=simulation_search::ranked(&search.evaluations).first().copied();
 review.incumbent=incumbent.map(|index|search.evaluations[index].clone());
 if let Some(index)=incumbent {
  review.observed_opponent=evaluator.observed_opponent(&states[0],&search.evaluations[index].strategy,rules,weights).ok().flatten().cloned();
 }
 if budget.saturating_sub(search.matches)<5 {return review;}
 let Some(incumbent)=incumbent else{review.stop="No completed incumbent".into();return review;};
 #[cfg(feature="follow-power-order")]
 let model=crate::formation_counterplay::propose_tactical_power_aware(&states[0],&search.evaluations[incumbent].strategy,2);
 #[cfg(not(feature="follow-power-order"))]
 let model=crate::formation_counterplay::propose_tactical(&states[0],&search.evaluations[incumbent].strategy,2);
 let model=match model {
  Ok(model)=>model,Err(error)=>{review.stop=format!("Unavailable: {error}");return review;}
 };
 review.inspected=model.inspected;review.bonus_zone_pruned=model.bonus_zone_pruned;
 review.progression_rejected=model.rejected.get("Ordinary progression weakened").copied().unwrap_or(0);
 review.proposed=model.proposals.len();review.static_limit_reached=model.limit_reached;
 review.stop=if review.proposed==0 {"No admissible response"}else{"Completed bounded tactical review"}.into();
 let mut seen=search.evaluations.iter().filter_map(|e|simulation_search::key(&e.strategy).ok()).collect::<std::collections::BTreeSet<_>>();
 let mut indices=vec![];
 for proposal in model.proposals {
  if budget.saturating_sub(search.matches)<5 {review.stop="Insufficient reserved budget".into();break;}
  let key=match simulation_search::key(&proposal.strategy) {Ok(key)=>key,Err(_)=>continue};
  if !seen.insert(key) {continue;}
  let e=match evaluator.evaluate(states,proposal.strategy.clone(),2,rules,weights,&mut search.matches,budget) {
   Ok(e)=>e,Err(error)=>{review.stop=format!("Evaluation unavailable: {error}");break;}
  };
  let failure=e.invalid.clone().or_else(||e.outcomes.iter().find_map(|o|o.failure.as_ref().map(|f|f.message.clone())));
  let comparison=counterplay_comparison(&search.evaluations[incumbent],&e);
  review.trials.push(CounterplayTrial{proposal,compared:!e.outcomes.is_empty(),complete:e.complete,
   selected:false,utility:e.worst_utility,failure,comparison});
  let index=search.evaluations.len();indices.push(index);search.evaluations.push(e);
  while search.generations.len()<=2 {search.generations.push(vec![]);}
  search.generations[2].push(index);
 }
 let selected=simulation_search::ranked(&search.evaluations).first().copied();
 for (trial,index) in review.trials.iter_mut().zip(indices) {trial.selected=selected==Some(index);}
 review
}
fn digest<T:Serialize>(v:&T)->Result<[u8;32]>{Ok(Sha256::digest(serde_json::to_vec(v).map_err(|e|e.to_string())?).into())}
/// Experimental residual phase. It preserves every legacy evaluation and
/// spends only genuinely unused budget, with unknown prefixes left unranked.
fn reinforce(states:&[State],rules:&Rules,weights:&Objectives,search:&mut Search,evaluator:&mut Evaluator,budget:usize)->ReinforcementReview {
 let incumbent=simulation_search::ranked(&search.evaluations).first().copied();
 let mut review=ReinforcementReview{incumbent:incumbent.map(|i|search.evaluations[i].clone()),used_before:search.matches,
  inspected:0,proposed:0,trials:vec![],stop:"No remaining budget".into()};
 if search.matches>=budget {return review;}
 let Some(index)=incumbent else{review.stop="No completed incumbent".into();return review;};
 let model=match crate::formation_reinforcement::propose(&states[0],&search.evaluations[index].strategy,2) {
  Ok(model)=>model,Err(error)=>{review.stop=format!("Unavailable: {error}");return review;}
 };
 review.inspected=model.inspected;review.proposed=model.proposals.len();review.stop="Completed residual review".into();
 let mut seen=search.evaluations.iter().filter_map(|e|simulation_search::key(&e.strategy).ok()).collect::<std::collections::BTreeSet<_>>();
 for proposal in model.proposals {
  if search.matches>=budget {review.stop="Budget exhausted".into();break;}
  let key=match simulation_search::key(&proposal.strategy) {Ok(key)=>key,Err(_)=>continue};
  if !seen.insert(key) {continue;}
  let e=match evaluator.evaluate_remaining(states,proposal.strategy.clone(),3,rules,weights,&mut search.matches,budget) {
   Ok(e)=>e,Err(error)=>{review.stop=format!("Evaluation unavailable: {error}");break;}
  };
  if !e.complete && e.outcomes.is_empty() && e.invalid.is_none() {review.stop="Continuation deferred; outcome unknown".into();}
  let comparison=counterplay_comparison(&search.evaluations[index],&e);
  let evaluation_index=search.evaluations.len();search.evaluations.push(e);
  while search.generations.len()<=3 {search.generations.push(vec![]);}
  search.generations[3].push(evaluation_index);
  review.trials.push(ReinforcementTrial{proposal,evaluation_index,comparison});
 }
 review
}
fn prepared_key(state:&State,rules:&Rules)->Result<[u8;32]> {
 digest(&("follow-preparation-v3",crate::match_checkpoint::state_digest(state)?,rules))
}
fn observation_key(prepared:[u8;32],weights:[u8;32])->Result<[u8;32]> {
 digest(&("opponent-observation-v1",prepared,weights))
}
impl Evaluator {
 fn begin_review(&mut self) {self.review_pins=self.entries.iter().map(|e|e.key).collect();}
 fn remember_entry(&mut self,entry:Entry) {
  self.entries.push_front(entry);
  #[cfg(feature="possession-cache-isolation")]
  let capacity=if self.single_entry {1}else{4};
  #[cfg(not(feature="possession-cache-isolation"))]
  let capacity=4;
  while self.entries.len()>capacity {
   // A repeated scan must not evict all four reusable preparations before it
   // reaches them. Each old preparation is protected only until encountered.
   let index=self.entries.iter().rposition(|e|!self.review_pins.contains(&e.key)).expect("Fresh or consumed entry is unpinned");
   self.entries.remove(index);
  }
 }
 /// Small completed-trajectory summaries outlive the four large replay entries.
 /// A missing/evicted summary is unknown, never evidence of zero attempts.
 pub fn observed_opponent(&self,initial:&State,strategy:&Strategy,rules:&Rules,weights:&Objectives)->Result<Option<&crate::opponent_observation::Actions>> {
  weights.validate()?;
  let state=simulation_search::deploy(initial,strategy)?;let mut actual=rules.clone();strategy.configure_rules(&mut actual);actual.track_development|=weights.development>0.;
  simulation::validate(&state,&actual)?;
  let key=observation_key(prepared_key(&state,&actual)?,digest(weights)?)?;
  Ok(self.observations.iter().find(|(binding,_)|*binding==key).map(|(_,p)|p))
 }
 fn remember_observation(&mut self,key:[u8;32],profile:crate::opponent_observation::Actions) {
  if let Some(at)=self.observations.iter().position(|(binding,_)|*binding==key) {self.observations.remove(at);}
  self.observations.push_front((key,profile));self.observations.truncate(64);
 }
 pub fn evaluate(&mut self,states:&[State],strategy:Strategy,generation:usize,rules:&Rules,weights:&Objectives,matches:&mut usize,budget:usize)->Result<Evaluation> {
  self.evaluate_inner(states,strategy,generation,rules,weights,matches,budget,false)
 }
 /// Research entry point for leftover-budget evaluation. Collect at most one
 /// control prefix first, then reserve its source-derived remaining work.
 /// A prefix that cannot fit stays unknown and can be resumed by this owner.
 pub fn evaluate_remaining(&mut self,states:&[State],strategy:Strategy,generation:usize,rules:&Rules,weights:&Objectives,matches:&mut usize,budget:usize)->Result<Evaluation> {
  self.evaluate_inner(states,strategy,generation,rules,weights,matches,budget,true)
 }
 fn evaluate_inner(&mut self,states:&[State],strategy:Strategy,generation:usize,rules:&Rules,weights:&Objectives,matches:&mut usize,budget:usize,staged:bool)->Result<Evaluation> {
  weights.validate()?;
  if *matches>budget {return Err("Existing Follow work exceeds the caller's budget".into());}
  if states.is_empty() || states.len()>16 {return Err("Follow evaluation needs one to sixteen scenarios".into());}
  if rules.opponent!=simulation::Opponent::NativeAi {return Err("Follow evaluation requires the unchanged native AI opponent".into());}
  let mut result=Evaluation{strategy,generation,outcomes:vec![],complete:false,worst_utility:None,mean_utility:None,worst_benefits:None,invalid:None};
  let weight_key=digest(weights)?;
  for (scenario,initial) in states.iter().enumerate() {
   let state=match simulation_search::deploy(initial,&result.strategy) {Ok(s)=>s,Err(error)=>{result.invalid=Some(format!("Scenario {scenario}: {error}"));break;}};
   let mut actual_rules=rules.clone();result.strategy.configure_rules(&mut actual_rules);actual_rules.track_development|=weights.development>0.;simulation::validate(&state,&actual_rules)?;
   // Labels do not drive gameplay. Normalize them before creating the frozen
   // plan, so semantic reuse never replaces any stored plan or manager choice.
   let plan=Policy{label:"Follow preparation evaluation".into(),policy:result.strategy.policy.clone(),objectives:result.strategy.objectives,management:result.strategy.management};
   let key=prepared_key(&state,&actual_rules)?;
   let evidence_key=observation_key(key,weight_key)?;
   let mut entry=self.entries.iter().position(|e|e.key==key).and_then(|at|self.entries.remove(at));
   self.review_pins.remove(&key);
   if let Some(existing)=&entry {
    if let Some((_,old))=existing.outcomes.iter().find(|(k,_)|*k==weight_key) {
     let mut outcome=old.clone();outcome.reused_scenario=Some(old.scenario);outcome.scenario=scenario;outcome.elapsed_ms=0;
     self.work.completed_cache_hits+=1;result.outcomes.push(outcome);self.remember_entry(entry.take().unwrap());continue;
    }
   }
   let fresh=entry.is_none();
   let mut reserve=if staged {usize::from(fresh)}else if fresh {5}else if entry.as_ref().unwrap().prepared.has_review_root(){4}else{0};
   if budget.saturating_sub(*matches)<reserve {
    self.work.budget_deferrals+=1;if let Some(entry)=entry {self.remember_entry(entry);}break;
   }
   *matches+=reserve;let started=Instant::now();
   if fresh {
    #[cfg(feature="reserve-root-reuse")]
    let reused=match self.reserve_preparation(&state,&actual_rules,&plan,*weights) {
     Ok(p)=>p,Err(error)=>{
      #[cfg(feature="reserve-early-reuse")]
      {self.work.unmeasured_reserve_failures+=1;}
      *matches-=reserve-1;result.invalid=Some(error);break;
     }
    };
    #[cfg(not(feature="reserve-root-reuse"))]
    let reused:Option<cached_preparation::Reuse>=None;
    let prepared=if let Some(reused)=reused {
     #[cfg(feature="reserve-root-reuse")]
     if !reused.early {self.work.reserve_prefix_hits+=1;self.work.reserve_prefix_skipped_forecasts+=reused.skipped_reported_forecasts;}
     #[cfg(feature="reserve-early-reuse")]
     if reused.early {
      self.work.reserve_early_prefix_hits+=1;self.work.reserve_early_skipped_forecasts+=reused.skipped_reported_forecasts;
      self.work.reserve_control_continuations+=1;self.work.reserve_control_forecasts+=reused.remaining_control_forecasts;
     }
     self.work.worked_reported_forecasts+=reused.remaining_control_forecasts;
     CachedPreparation::Normal(reused.prepared)
    }else{
     self.work.control_matches+=1;
     let prepared=match CachedPreparation::collect(&state,&actual_rules,&plan,*weights) {
     Ok(p)=>p,Err(error)=>{*matches-=reserve-1;result.invalid=Some(error);break;},
     };
     self.work.worked_reported_forecasts+=prepared.control().game.replays;prepared
    };
    entry=Some(Entry{key,prepared,outcomes:VecDeque::new(),bound:None});
   }else {self.work.retained_prefix_hits+=1;}
   let mut entry=entry.unwrap();
   if staged {
    let remaining=if let Some((_,bound))=entry.bound.filter(|(key,_)|*key==weight_key) {
     self.work.reservation_cache_hits+=1;bound.attempts
    }else {
     let bound=match entry.prepared.remaining_work_bound(*weights) {Ok(n)=>n,Err(error)=>{
      result.invalid=Some(error);self.remember_entry(entry);break;
     }};
     self.work.reservation_inspections+=1;self.work.reservation_forecasts+=bound.inspection_forecasts;
     entry.bound=Some((weight_key,bound));bound.attempts
    };
    if budget.saturating_sub(*matches)<remaining {
     self.work.budget_deferrals+=1;self.remember_entry(entry);break;
    }
    *matches+=remaining;reserve+=remaining;
   }
   let resumed=match entry.prepared.review(*weights) {
    Ok(r)=>r,Err(error)=>{
     self.work.conservative_error_reservations+=reserve-usize::from(fresh);result.invalid=Some(error);
     self.remember_entry(entry);break;
    },
   };
   let extra=usize::from(resumed.retained_root)+resumed.evaluation.advisor.review_matches;
   if usize::from(fresh)+extra>reserve {return Err("Follow continuation exceeded its reserved work bound".into());}
   *matches-=reserve-(usize::from(fresh)+extra);
   self.work.resumed_continuations+=usize::from(resumed.retained_root);self.work.review_trials+=resumed.evaluation.advisor.review_matches;
   self.work.worked_reported_forecasts+=resumed.remaining_reported_forecasts;
   let mut report=resumed.evaluation.game;
   crate::simulation_metrics::include_preparation_energy(&state,&mut report.metrics)?;
   let observed=crate::opponent_observation::Actions::from_report(&report,1);
   let points=crate::cup_match::result_points(report.score,report.cup_result.as_ref(),0);
   // Historical complete Follow cost keeps tie-breaks independent of cache warmth.
   let historical_cost=report.replays;
   let outcome=Outcome{setpiece_opportunity:report.setpiece_opportunity,opponent_corner_goal:report.opponent_corner_goal,
    reserve_choice_opportunity:report.reserve_choice_opportunity,possession_exit_opportunity:report.possession_exit_opportunity,manager_change_opportunity:report.manager_change_opportunity,rest_opportunity:report.rest_opportunity,late_rest_opportunity:report.late_rest_opportunity,late_lead_opportunity:report.late_lead_opportunity,late_chase_opportunity:report.late_chase_opportunity,
    injury_formation:None,reused_scenario:None,scenario,complete:report.complete,stop:report.stop,failure:report.failure,
    score:report.score,cup_result:report.cup_result,utility:report.metrics[0].utility(weights,points),benefits:report.metrics[0].benefits(points),metrics:report.metrics[0].clone(),decisions:report.decisions,replays:historical_cost,elapsed_ms:started.elapsed().as_millis() as u64};
   if outcome.complete && outcome.failure.is_none() {
    if let Some(profile)=observed {self.remember_observation(evidence_key,profile);}
    entry.outcomes.push_front((weight_key,outcome.clone()));entry.outcomes.truncate(4);
   }
   self.remember_entry(entry);result.outcomes.push(outcome);
   if !result.outcomes.last().unwrap().complete || result.outcomes.last().unwrap().failure.is_some(){break;}
  }
  result.complete=result.outcomes.len()==states.len() && result.outcomes.iter().all(|o|o.complete && o.failure.is_none());
  if result.complete {
   result.worst_utility=Some(result.outcomes.iter().map(|o|o.utility).fold(f64::INFINITY,f64::min));
   result.mean_utility=Some(result.outcomes.iter().map(|o|o.utility).sum::<f64>()/states.len() as f64);
   let mut benefits=[f64::INFINITY;11];for o in &result.outcomes {for i in 0..11 {benefits[i]=benefits[i].min(o.benefits[i]);}}result.worst_benefits=Some(benefits);
  }
  Ok(result)
 }
}
pub fn optimize(states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options)->Result<ResultSet> {
 if options.match_budget<5 {return Err("Follow search needs at least five reserved attempt units".into());}
 let mut evaluator=Evaluator::default();
 let mut search=simulation_search::optimize_using(states,seed,rules,weights,options,false,None,
  &mut |states,strategy,generation,rules,weights,matches,budget,_|evaluator.evaluate(states,strategy,generation,rules,weights,matches,budget))?;
 if evaluator.work.budget_deferrals>0 {search.stop="Insufficient reserved Follow budget".into();}
 Ok(ResultSet{search,work:evaluator.work,formation:None,manager_changes:None})
}

/// Explicit reserve-only refinement. All other tactics and manager proposals
/// remain available through `optimize`; this mode spends a smaller caller budget.
pub fn optimize_replacements(states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options)->Result<ResultSet> {
 optimize_replacements_using(states,seed,rules,weights,options,&mut Evaluator::default())
}
fn optimize_replacements_using(states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options,evaluator:&mut Evaluator)->Result<ResultSet> {
 if options.match_budget<5 {return Err("Follow search needs at least five reserved attempt units".into());}
 evaluator.work=Work::default();
 let mut search=simulation_search::optimize_using(states,seed,rules,weights,options,false,Some(3),
  &mut |states,strategy,generation,rules,weights,matches,budget,_|evaluator.evaluate(states,strategy,generation,rules,weights,matches,budget))?;
 if evaluator.work.budget_deferrals>0 {search.stop="Insufficient reserved Follow budget".into();}
 Ok(ResultSet{search,work:std::mem::take(&mut evaluator.work),formation:None,manager_changes:None})
}
/// Reuse only this caller's bounded private preparations. Work describes this
/// invocation; historical outcome costs still drive deterministic tie-breaks.
pub fn refine(states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options,mode:Refinement,evaluator:&mut Evaluator)->Result<ResultSet> {
 evaluator.begin_review();
 let result=match mode {
  Refinement::Reserves=>optimize_replacements_using(states,seed,rules,weights,options,evaluator),
  Refinement::Broad=>optimize_formation_using(states,seed,rules,weights,options,true,false,AttackAllocation::Disabled,evaluator),
  Refinement::Coordinated=>optimize_formation_using(states,seed,rules,weights,options,true,false,AttackAllocation::Protected,evaluator),
  Refinement::Complete=>optimize_formation_budgeted(states,seed,rules,weights,options,true,false,AttackAllocation::Protected,evaluator,30),
 };
 evaluator.review_pins.clear();result
}
/// Research-only suffix: preserve the entire existing coordinated review, then
/// inspect one finishing-depth alternative from its original attacking parent.
/// Only genuinely unused attempt units may pay for this continuation. The old
/// completed candidates and their original ordering stay in the comparison.
/// Compare all remaining move priorities on the selected squad and formation.
/// Changing the action policy never changes the user's team objective weights.
pub fn compare_move_priorities(states:&[State],result:&mut ResultSet,rules:&Rules,weights:&Objectives,
 budget:usize,evaluator:&mut Evaluator)->Result<Option<ManagerReview>> {
 let Some(index)=simulation_search::ranked(&result.search.evaluations).first().copied() else{return Ok(None)};
 let seed=&result.search.evaluations[index].strategy;
 let mut proposals:Vec<_>=[crate::turn_search::Priority::Win,crate::turn_search::Priority::Balanced,
  crate::turn_search::Priority::PositionalXp,crate::turn_search::Priority::Energy,crate::turn_search::Priority::PlayerDevelopment].into_iter()
  .filter(|p|*p!=seed.policy.priority).map(|priority|{let mut candidate=seed.clone();
   candidate.policy.priority=priority;candidate.label=format!("{} / final move priority {priority:?}",seed.label);candidate}).collect();
 if weights.development>0. {
    let mut development=simulation_search::development_candidates(&states[0],seed)?;
    development.append(&mut proposals);proposals=development;
 }
 manager_changes::compare_proposals(states,result,rules,weights,budget,evaluator,proposals)
}
pub fn refine_with_finishing_reserve(states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options,evaluator:&mut Evaluator)->Result<ResultSet> {
 refine_with_finishing_mode(states,seed,rules,weights,options,Refinement::Coordinated,evaluator)
}
pub fn refine_with_finishing_mode(states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options,
 mode:Refinement,evaluator:&mut Evaluator)->Result<ResultSet> {
 let mut result=refine(states,seed,rules,weights,options,mode,evaluator)?;
 evaluator.work=result.work.clone();
 if let Some(coverage)=result.formation.as_mut() {
  let incumbent=simulation_search::ranked(&result.search.evaluations).first().copied();
  let parent=coverage.directed_attack.as_ref().and_then(|r|r.trial.as_ref().and(r.incumbent.as_ref())).map(|e|e.strategy.clone());
  let mut review=FinishingReserveReview{parent:parent.clone(),incumbent:incumbent.map(|i|result.search.evaluations[i].clone()),
   used_before:result.search.matches,inspected:0,proposed:0,inspection_ms:0.,trial:None,stop:"No unused budget".into()};
  if result.search.matches<options.match_budget {
   review.stop="No earlier attacking trial".into();
   if let (Some(parent),Some(index))=(parent,incumbent) {
    let start=Instant::now();let model=crate::formation_attack::propose_duty_aware(&states[0],&parent,1);
    review.inspection_ms=start.elapsed().as_secs_f64()*1000.;
    match model {
     Err(error)=>review.stop=format!("Unavailable: {error}"),
     Ok(model)=>{
      review.inspected=model.inspected;review.proposed=model.proposals.len();review.stop="No unseen finishing-depth proposal".into();
      if let Some(proposal)=model.proposals.into_iter().next() {
       let key=simulation_search::key(&proposal.strategy)?;
       if !result.search.evaluations.iter().any(|e|simulation_search::key(&e.strategy).ok().as_ref()==Some(&key)) {
        match evaluator.evaluate_remaining(states,proposal.strategy.clone(),3,rules,&weights,&mut result.search.matches,options.match_budget) {
         Err(error)=>review.stop=format!("Evaluation unavailable: {error}"),
         Ok(e)=>{
          review.stop=if e.complete {"Compared one finishing-depth alternative"}else{"Finishing-depth continuation is unknown; retained completed advice"}.into();
          let comparison=counterplay_comparison(&result.search.evaluations[index],&e);
          if !e.outcomes.is_empty() && proposal.shape_after!=coverage.initial_shape {
           coverage.attempted+=1;coverage.completed+=usize::from(e.complete);coverage.added=true;
           if let Some(d)=coverage.diversity.as_mut() {
            if !d.attempted_shapes.contains(&proposal.shape_after) {d.attempted_shapes.push(proposal.shape_after);d.attempted_shapes.sort();}
            if e.complete && !d.completed_shapes.contains(&proposal.shape_after) {d.completed_shapes.push(proposal.shape_after);d.completed_shapes.sort();}
           }
          }
          let evaluation_index=result.search.evaluations.len();result.search.evaluations.push(e);
          while result.search.generations.len()<=3 {result.search.generations.push(vec![]);}
          result.search.generations[3].push(evaluation_index);
          result.search.selected=simulation_search::ranked(&result.search.evaluations).first().copied();
          review.trial=Some(AttackTrial{proposal,evaluation_index,selected:result.search.selected==Some(evaluation_index),comparison});
         }
        }
       }
      }
     }
    }
   }
  }
  if let Some(trial)=coverage.directed_attack.as_mut().and_then(|r|r.trial.as_mut()) {trial.selected=result.search.selected==Some(trial.evaluation_index);}
  if let Some(counter)=coverage.counterplay.as_mut() {
   for trial in &mut counter.trials {
    trial.selected=trial.complete && result.search.selected.and_then(|i|result.search.evaluations.get(i))
     .is_some_and(|e|match (simulation_search::key(&e.strategy),simulation_search::key(&trial.proposal.strategy)) {(Ok(a),Ok(b))=>a==b,_=>false});
   }
  }
  coverage.finishing_reserve=Some(review);
 }
 result.work=std::mem::take(&mut evaluator.work);Ok(result)
}

/// Preserve the ordinary four-plan neighborhood, then reserve at most one
/// extra complete Follow trial for an actual change in positional role counts.
pub fn optimize_with_formation(
    states: &[State],
    seed: &Strategy,
    rules: &Rules,
    weights: Objectives,
    options: &Options,
) -> Result<ResultSet> {
    optimize_formation_inner(states, seed, rules, weights, options, false, false, AttackAllocation::Disabled)
}
/// Budgeted wider formation coverage. Keeps the existing shortlist and its
/// mandatory first shape, then uses remaining reserved budget for up to three
/// distinct changed role balances. Unknown games never replace a proven plan.
pub fn optimize_with_formation_diversity(
    states: &[State],
    seed: &Strategy,
    rules: &Rules,
    weights: Objectives,
    options: &Options,
) -> Result<ResultSet> {
    optimize_formation_inner(states, seed, rules, weights, options, true, false, AttackAllocation::Disabled)
}
/// Research-only integrated Broad experiment: append threat-directed reserve
/// changes after all existing comparisons, using only their unused budget.
pub fn optimize_with_reinforcement(states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options)->Result<ResultSet> {
    optimize_formation_inner(states,seed,rules,weights,options,true,true,AttackAllocation::Disabled)
}
/// Research-only allocation: one coordinated skill-route hypothesis before
/// generic shape diversity, within the same total work cap. This may displace
/// a useful generic shape or later defensive trial; matched controls must
/// measure that opportunity cost before production promotion.
pub fn optimize_with_directed_attack(states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options)->Result<ResultSet> {
    optimize_formation_inner(states,seed,rules,weights,options,true,false,AttackAllocation::Early)
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum AttackAllocation {Disabled,Early,Protected,Contributions}
/// Research ablation: reserve one five-unit expert-response opportunity only
/// when inserting an attacking trial. A changed incumbent can still change
/// the later response; this does not promise preservation of default advice.
pub fn optimize_with_protected_attack(states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options,contributions:bool)->Result<ResultSet> {
    optimize_formation_inner(states,seed,rules,weights,options,true,false,if contributions {AttackAllocation::Contributions}else{AttackAllocation::Protected})
}
fn optimize_formation_inner(
    states: &[State],
    seed: &Strategy,
    rules: &Rules,
    weights: Objectives,
    options: &Options,
    diverse: bool,
    reinforcement: bool,
    attack_allocation: AttackAllocation,
) -> Result<ResultSet> {
    optimize_formation_using(states,seed,rules,weights,options,diverse,reinforcement,attack_allocation,&mut Evaluator::default())
}
fn optimize_formation_using(
    states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options,
    diverse:bool,reinforcement:bool,attack_allocation:AttackAllocation,evaluator:&mut Evaluator,
) -> Result<ResultSet> {
    optimize_formation_budgeted(states,seed,rules,weights,options,diverse,reinforcement,attack_allocation,evaluator,5)
}
fn optimize_formation_budgeted(states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options,
 diverse:bool,reinforcement:bool,attack_allocation:AttackAllocation,evaluator:&mut Evaluator,setup_reserve:usize)->Result<ResultSet> {
    if states.len() != 1 || options.match_budget < 10 {
        return Err(
            "Formation coverage needs one kickoff and at least ten reserved attempt units".into(),
        );
    }
    let started = Instant::now();
    evaluator.work=Work::default();
    let base_options = Options {
        match_budget: options.match_budget.saturating_sub(setup_reserve),
        ..options.clone()
    };
    let mut search = simulation_search::optimize_using(
        states,
        seed,
        rules,
        weights,
        &base_options,
        false,
        None,
        &mut |states, strategy, generation, rules, weights, matches, budget, _| {
            evaluator.evaluate(
                states, strategy, generation, rules, weights, matches, budget,
            )
        },
    )?;
    let initial_shape = simulation_search::formation_shape(&states[0], seed)?;
    let mut coverage = FormationCoverage {
        initial_shape,
        attempted: 0,
        completed: 0,
        added: false,
        diversity: None,
        counterplay: None,
        reinforcement: None,
        finishing_reserve: None,
        directed_attack: None,
    };
    for e in &search.evaluations {
        if !e.outcomes.is_empty()
            && simulation_search::formation_shape(&states[0], &e.strategy)? != initial_shape
        {
            coverage.attempted += 1;
            coverage.completed += usize::from(e.complete);
        }
    }
    if coverage.attempted == 0 {
        let seen = search
            .evaluations
            .iter()
            .map(|e| simulation_search::key(&e.strategy))
            .collect::<Result<std::collections::BTreeSet<_>>>()?;
        if let Some(candidate) = simulation_search::formation_candidate(&states[0], seed, &seen)? {
            let e = evaluator.evaluate(
                states,
                candidate,
                1,
                rules,
                &weights,
                &mut search.matches,
                options.match_budget,
            )?;
            coverage.attempted += usize::from(!e.outcomes.is_empty());
            coverage.completed += usize::from(e.complete);
            coverage.added = true;
            let index = search.evaluations.len();
            search.evaluations.push(e);
            if search.generations.len() > 1 {
                search.generations[1].push(index);
            } else {
                search.generations.push(vec![index]);
            }
        }
    }
    let mut diversity_budget=options.match_budget;
    if attack_allocation!=AttackAllocation::Disabled {
        let protected=matches!(attack_allocation,AttackAllocation::Protected|AttackAllocation::Contributions);
        let attack_budget=options.match_budget.saturating_sub(if protected {5}else{0});
        let index=simulation_search::ranked(&search.evaluations).first().copied();
        let mut review=AttackReview{incumbent:index.map(|i|search.evaluations[i].clone()),used_before:search.matches,
            prefix_evaluations:search.evaluations.len(),inspected:0,proposed:0,trial:None,stop:"Insufficient reserved budget".into(),
            protected_response_units:0,contribution_aware:attack_allocation==AttackAllocation::Contributions,used_before_response:None};
        if attack_budget.saturating_sub(search.matches)>=5 {
            if let Some(index)=index {
                let model=if attack_allocation==AttackAllocation::Contributions {
                    crate::formation_attack::propose_contribution_aware(&states[0],&search.evaluations[index].strategy,1,&search.evaluations[index].outcomes[0].metrics,&weights)
                }else{crate::formation_attack::propose(&states[0],&search.evaluations[index].strategy,1)};
                match model {
                    Err(error)=>review.stop=format!("Unavailable: {error}"),
                    Ok(model)=>{
                        review.inspected=model.inspected;review.proposed=model.proposals.len();
                        review.stop="No unseen admissible attacking setup".into();
                        if let Some(proposal)=model.proposals.into_iter().next() {
                            let key=simulation_search::key(&proposal.strategy)?;
                            let seen=search.evaluations.iter().any(|e|simulation_search::key(&e.strategy).ok().as_ref()==Some(&key));
                            if !seen {
                                let e=evaluator.evaluate(states,proposal.strategy.clone(),1,rules,&weights,&mut search.matches,attack_budget)?;
                                if protected {diversity_budget=attack_budget;review.protected_response_units=5;}
                                let comparison=counterplay_comparison(&search.evaluations[index],&e);
                                coverage.attempted+=usize::from(!e.outcomes.is_empty() && proposal.shape_after!=initial_shape);
                                coverage.completed+=usize::from(e.complete && proposal.shape_after!=initial_shape);
                                coverage.added|=!e.outcomes.is_empty();
                                let evaluation_index=search.evaluations.len();search.evaluations.push(e);
                                while search.generations.len()<=1 {search.generations.push(vec![]);}
                                search.generations[1].push(evaluation_index);
                                review.trial=Some(AttackTrial{proposal,evaluation_index,selected:false,comparison});
                                review.stop="Compared one coordinated attacking setup".into();
                            }
                        }
                    }
                }
            }else {review.stop="No completed incumbent".into();}
        }
        coverage.directed_attack=Some(review);
    }
    if diverse {
        use std::collections::BTreeSet;
        let target = 3usize;
        let mut shapes = BTreeSet::from([initial_shape]);
        let mut completed = BTreeSet::new();
        for e in &search.evaluations {
            if e.outcomes.is_empty() && e.invalid.is_none() {
                continue;
            }
            if let Ok(shape) = simulation_search::formation_shape(&states[0], &e.strategy) {
                shapes.insert(shape);
                if e.complete && shape != initial_shape {
                    completed.insert(shape);
                }
            }
        }
        let mut added_candidates = 0;
        let mut stop = "Target reached";
        let needed = target.saturating_sub(shapes.len() - 1);
        if needed > 0 {
            if diversity_budget.saturating_sub(search.matches) < 5 {
                stop = "Insufficient reserved budget";
            } else {
                let seen = search
                    .evaluations
                    .iter()
                    .map(|e| simulation_search::key(&e.strategy))
                    .collect::<Result<BTreeSet<_>>>()?;
                let candidates = simulation_search::distinct_formation_candidates(
                    &states[0], seed, &seen, &shapes, needed,
                )?;
                stop = "No unseen legal shape";
                for (shape, candidate) in candidates {
                    if diversity_budget.saturating_sub(search.matches) < 5 {
                        stop = "Insufficient reserved budget";
                        break;
                    }
                    let e = evaluator.evaluate(
                        states,
                        candidate,
                        1,
                        rules,
                        &weights,
                        &mut search.matches,
                        diversity_budget,
                    )?;
                    shapes.insert(shape);
                    if e.complete {
                        completed.insert(shape);
                    }
                    coverage.attempted += usize::from(!e.outcomes.is_empty());
                    coverage.completed += usize::from(e.complete);
                    let index = search.evaluations.len();
                    search.evaluations.push(e);
                    added_candidates += 1;
                    if search.generations.len() > 1 {
                        search.generations[1].push(index);
                    } else {
                        search.generations.push(vec![index]);
                    }
                    if shapes.len() - 1 >= target {
                        stop = "Target reached";
                        break;
                    }
                }
            }
        }
        coverage.added |= added_candidates > 0;
        shapes.remove(&initial_shape);
        coverage.diversity = Some(ShapeDiversity {
            target,
            attempted_shapes: shapes.into_iter().collect(),
            completed_shapes: completed.into_iter().collect(),
            added_candidates,
            stop: stop.into(),
        });
    }
    if diverse {
        if let Some(review)=&mut coverage.directed_attack {review.used_before_response=Some(search.matches);}
        let counterplay=expert_screen(states,rules,&weights,&mut search,evaluator,options.match_budget);
        for trial in &counterplay.trials {
            let shape=trial.proposal.shape_after;
            if trial.compared && shape!=initial_shape {
                coverage.attempted+=1;coverage.completed+=usize::from(trial.complete);coverage.added=true;
                if let Some(diversity)=&mut coverage.diversity {
                    if !diversity.attempted_shapes.contains(&shape) {diversity.attempted_shapes.push(shape);diversity.attempted_shapes.sort();}
                    if trial.complete && !diversity.completed_shapes.contains(&shape) {diversity.completed_shapes.push(shape);diversity.completed_shapes.sort();}
                }
            }
        }
        coverage.counterplay=Some(counterplay);
    }
    if reinforcement {
        let review=reinforce(states,rules,&weights,&mut search,evaluator,options.match_budget);
        for trial in &review.trials {
            let e=&search.evaluations[trial.evaluation_index];
            coverage.attempted+=usize::from(!e.outcomes.is_empty());coverage.completed+=usize::from(e.complete);
            coverage.added|=!e.outcomes.is_empty();
        }
        coverage.reinforcement=Some(review);
    }
    let order = simulation_search::ranked(&search.evaluations);
    search.selected = order.first().copied();
    if let Some(trial)=coverage.directed_attack.as_mut().and_then(|r|r.trial.as_mut()) {trial.selected=search.selected==Some(trial.evaluation_index);}
    search.pareto_front = order
        .iter()
        .copied()
        .filter(|&a| {
            !order.iter().any(|&b| {
                simulation_search::dominates(&search.evaluations[b],&search.evaluations[a],&search.scoring_objectives)
            })
        })
        .collect();
    search.reused_matches = search
        .evaluations
        .iter()
        .flat_map(|e| &e.outcomes)
        .filter(|o| o.reused_scenario.is_some())
        .count();
    search.settings = options.clone();
    search.elapsed_ms = started.elapsed().as_millis() as u64;
    if evaluator.work.budget_deferrals > 0 {
        search.stop = "Insufficient reserved Follow budget".into();
    }
    Ok(ResultSet {
        search,
        work: std::mem::take(&mut evaluator.work),
        formation: Some(coverage),
        manager_changes:None,
    })
}

#[cfg(test)]
mod tests {
 #[test]
 fn follow_preparation_includes_upfront_yell_energy_once_when_reusing_a_control() {
  use crate::simulation_adversarial::Talks;
  for away in [false,true] {
   let initial=crate::simulation_metrics::unlocked_preparation_fixture(away);
   let strategy=Strategy{label:"Yell accounting".into(),policy:crate::turn_search::Options{beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()},
    objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![],talks:Some(Talks{kickoff:Some(crate::manager_motivation::Kind::Yell),halftime:None})};
   let prepared=simulation_search::deploy(&initial,&strategy).unwrap();let side=simulation_search::human_side(&prepared).unwrap();
   let cost=prepared.manager_motivation.as_ref().unwrap().boundaries[0].effects[side].squad_energy_spent;
   let mut rules=Rules{max_decisions:1,..Default::default()};strategy.configure_rules(&mut rules);
   let plan=Policy{label:"Follow preparation evaluation".into(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
   let direct=follow_simulation::run(&prepared,&rules,&plan,Objectives::default(),true).unwrap();
   let mut evaluator=Evaluator::default();let mut matches=0;
   for _ in 0..2 {
    let outcome=evaluator.evaluate(std::slice::from_ref(&initial),strategy.clone(),0,&rules,&Objectives::default(),&mut matches,10).unwrap();
    assert_eq!(outcome.outcomes[0].metrics.energy_spent,direct.game.metrics[0].energy_spent+cost);
   }
   assert!(evaluator.work.retained_prefix_hits>0);
  }
 }
 use super::*;
 fn state()->State {serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap()}
 fn strategy()->Strategy {Strategy{label:"Follow test".into(),policy:crate::turn_search::Options{beam_width:1,max_actions:1,replay_budget:4,..Default::default()},objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![],talks:None}}
 #[test]
 fn review_reuse_survives_a_longer_scan_without_caching_unknown_scores() {
  let s=state();let frozen=crate::match_checkpoint::state_digest(&s).unwrap();let r=Rules{max_decisions:1,..Default::default()};
  let w=Objectives::default();let mut e=Evaluator::default();let mut used=0;
  let policy=|n|{let mut p=strategy();p.policy.replay_budget+=n;p};
  for n in 0..4 {e.evaluate(std::slice::from_ref(&s),policy(n),0,&r,&w,&mut used,30).unwrap();}
  assert_eq!(e.entries.len(),4);assert_eq!(e.work.control_matches,4);
  e.begin_review();
  for n in 4..6 {e.evaluate(std::slice::from_ref(&s),policy(n),0,&r,&w,&mut used,30).unwrap();assert_eq!(e.entries.len(),4);}
  for n in 0..4 {
   let result=e.evaluate(std::slice::from_ref(&s),policy(n),0,&r,&w,&mut used,30).unwrap();
   assert!(!result.complete && result.worst_utility.is_none());
  }
  assert_eq!(e.work.control_matches,6);assert_eq!(e.work.retained_prefix_hits,4);assert_eq!(e.work.completed_cache_hits,0);
  assert_eq!(e.entries.len(),4);assert!(e.review_pins.is_empty());
  assert_eq!(frozen,crate::match_checkpoint::state_digest(&s).unwrap());
 }
 #[test]
 fn successive_refinements_report_only_their_own_new_work() {
  let s=state();let r=Rules{max_decisions:1,..Default::default()};let mut e=Evaluator::default();
  let options=Options{generations:1,candidates_per_generation:1,elites:1,match_budget:5};
  let first=refine(std::slice::from_ref(&s),&strategy(),&r,Default::default(),&options,Refinement::Reserves,&mut e).unwrap();
  let second=refine(std::slice::from_ref(&s),&strategy(),&r,Default::default(),&options,Refinement::Reserves,&mut e).unwrap();
  assert!(first.work.control_matches>0);
  // Reuse frees budget for a formerly deferred neighbour, so the second
  // review can do new work. Its profile must exclude the first review's work.
  assert_eq!(second.work.control_matches,second.search.matches);
  assert!(second.work.retained_prefix_hits>0);assert_eq!(second.work.completed_cache_hits,0);
  assert!(second.search.selected.is_none());assert_eq!(e.work.control_matches,0);assert!(e.review_pins.is_empty());
 }
 #[test]
 fn observations_are_bound_and_readable_without_a_retained_game() {
  let s=state();let p=strategy();let r=Rules::default();let w=Objectives::default();
  let before=crate::match_checkpoint::state_digest(&s).unwrap();let mut e=Evaluator::default();
  let deployed=simulation_search::deploy(&s,&p).unwrap();let mut actual=r.clone();p.configure_rules(&mut actual);
  let key=observation_key(prepared_key(&deployed,&actual).unwrap(),digest(&w).unwrap()).unwrap();
  let profile=crate::opponent_observation::Actions::collect(true,false,1,[crate::opponent_observation::Action{team:1,period:2,minute:81.,action:"cross"}]).unwrap();
  e.remember_observation(key,profile.clone());assert!(e.entries.is_empty());
  assert_eq!(e.observed_opponent(&s,&p,&r,&w).unwrap(),Some(&profile));
  let mut label=p.clone();label.label="Same policy, another description".into();
  assert_eq!(e.observed_opponent(&s,&label,&r,&w).unwrap(),Some(&profile));
  let mut rng=s.clone();rng.draw_snapshot.generator.next();assert!(e.observed_opponent(&rng,&p,&r,&w).unwrap().is_none());
  let mut policy=p.clone();policy.policy.max_actions+=1;assert!(e.observed_opponent(&s,&policy,&r,&w).unwrap().is_none());
  let mut weights=w;weights.winning+=1.;assert!(e.observed_opponent(&s,&p,&r,&weights).unwrap().is_none());
  let mut moved=p.clone();moved.edits.push(crate::simulation_adversarial::LineupEdit::Move{manage_id:15,offset:[2,-4]});
  assert!(e.observed_opponent(&s,&moved,&r,&w).unwrap().is_none());
  assert_eq!(e.work.control_matches,0);assert_eq!(e.work.worked_reported_forecasts,0);
  assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
 }
 #[test]
 fn partial_match_does_not_publish_a_complete_opponent_profile() {
  let s=state();let p=strategy();let rules=Rules{max_decisions:1,..Default::default()};let w=Objectives::default();
  let mut e=Evaluator::default();let mut used=0;
  let result=e.evaluate(&[s.clone()],p.clone(),0,&rules,&w,&mut used,5).unwrap();
  assert!(!result.complete);assert!(e.observed_opponent(&s,&p,&rules,&w).unwrap().is_none());
 }
 #[test]
 fn insufficient_budget_does_not_start_a_match() {
  let mut e=Evaluator::default();let mut used=0;
  let result=e.evaluate(&[state()],strategy(),0,&Rules::default(),&Objectives::default(),&mut used,4).unwrap();
  assert!(!result.complete);assert!(result.worst_utility.is_none());assert_eq!(used,0);assert_eq!(e.work.control_matches,0);assert_eq!(e.work.budget_deferrals,1);
 }
 #[test]
 fn staged_rootless_unknown_is_charged_once_and_never_becomes_a_completed_cache_hit() {
  let s=state();let before=crate::match_checkpoint::state_digest(&s).unwrap();let p=strategy();
  let r=Rules{max_decisions:1,..Default::default()};let mut e=Evaluator::default();let mut used=0;
  let no_work=e.evaluate_remaining(&[s.clone()],p.clone(),0,&r,&Objectives::default(),&mut used,0).unwrap();
  assert!(!no_work.complete && no_work.worst_utility.is_none());assert_eq!(used,0);assert_eq!(e.work.control_matches,0);
  let a=e.evaluate_remaining(&[s.clone()],p.clone(),0,&r,&Objectives::default(),&mut used,1).unwrap();
  assert!(!a.complete && a.worst_utility.is_none());assert_eq!(used,1);assert_eq!(e.work.control_matches,1);
  let b=e.evaluate_remaining(&[s.clone()],p,0,&r,&Objectives::default(),&mut used,1).unwrap();
  assert!(!b.complete && b.worst_utility.is_none());assert_eq!(used,1);
  assert_eq!(e.work.control_matches,1);assert_eq!(e.work.retained_prefix_hits,1);assert_eq!(e.work.completed_cache_hits,0);
  assert_eq!(e.work.reservation_inspections,1);assert_eq!(e.work.reservation_forecasts,0);assert_eq!(e.work.reservation_cache_hits,1);
  assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
 }
 #[test]
 fn expert_screening_skips_exhausted_budget_and_unknown_incumbents() {
  let s=state();let seed=strategy();let rules=Rules{max_decisions:1,..Default::default()};
  let mut evaluator=Evaluator::default();let mut used=0;
  let evaluation=evaluator.evaluate(&[s.clone()],seed,0,&rules,&Objectives::default(),&mut used,5).unwrap();
  assert!(!evaluation.complete);
  let mut search=Search{scenario_count:1,scoring_objectives:Default::default(),settings:Default::default(),evaluations:vec![evaluation],
   selected:None,pareto_front:vec![],generations:vec![vec![0]],matches:used,duplicate_candidates:0,reused_matches:0,stop:String::new(),elapsed_ms:0};
  let before=serde_json::to_value((&search,&evaluator.work)).unwrap();
  let a=expert_screen(&[s.clone()],&rules,&Objectives::default(),&mut search,&mut evaluator,used);
  assert_eq!(a.stop,"Insufficient reserved budget");assert_eq!(a.inspected,0);assert!(a.trials.is_empty());
  let b=expert_screen(&[s.clone()],&rules,&Objectives::default(),&mut search,&mut evaluator,100);
  assert_eq!(b.stop,"No completed incumbent");assert_eq!(b.inspected,0);assert!(b.trials.is_empty());
  let c=reinforce(&[s.clone()],&rules,&Objectives::default(),&mut search,&mut evaluator,used);
  assert_eq!(c.stop,"No remaining budget");assert_eq!(c.inspected,0);assert!(c.trials.is_empty());
  let d=reinforce(&[s],&rules,&Objectives::default(),&mut search,&mut evaluator,100);
  assert_eq!(d.stop,"No completed incumbent");assert_eq!(d.inspected,0);assert!(d.trials.is_empty());
  assert_eq!(before,serde_json::to_value((&search,&evaluator.work)).unwrap());
 }
 #[test]
 fn screening_tradeoffs_keep_training_costs_and_unknowns_visible() {
  let mut evaluator=Evaluator::default();let mut used=0;
  let mut before=evaluator.evaluate(&[state()],strategy(),0,&Rules{max_decisions:1,..Default::default()},&Objectives::default(),&mut used,5).unwrap();
  let mut after=before.clone();
  assert!(counterplay_comparison(&before,&after).is_none());
  before.complete=true;before.worst_utility=Some(3021.);before.outcomes[0].complete=true;before.outcomes[0].failure=None;
  before.outcomes[0].score=[3.,3.];
  before.outcomes[0].metrics=crate::simulation_metrics::TeamMetrics{positional_xp:149.,opponent_shots:6.,tackles:3.,energy_spent:89.,..Default::default()};
  after=before.clone();after.outcomes[0].score=[3.,2.];
  after.outcomes[0].metrics=crate::simulation_metrics::TeamMetrics{positional_xp:91.,opponent_shots:5.,tackles:2.,energy_spent:91.,..Default::default()};
  let unchanged=serde_json::to_value((&before,&after)).unwrap();
  let comparison=counterplay_comparison(&before,&after).unwrap();
  assert_eq!(comparison.utility_delta,0.);assert_eq!(comparison.metrics_delta.positional_xp,-58.);
  assert_eq!(comparison.metrics_delta.opponent_shots,-1.);assert_eq!(comparison.metrics_delta.tackles,-1.);
  assert_eq!(comparison.metrics_delta.energy_spent,2.);assert_eq!(comparison.score_after,[3.,2.]);
  assert!(comparison.metrics_delta.players.is_empty());
  assert_eq!(unchanged,serde_json::to_value((&before,&after)).unwrap());
  after.complete=false;assert!(counterplay_comparison(&before,&after).is_none());
  after.complete=true;after.outcomes[0].complete=false;assert!(counterplay_comparison(&before,&after).is_none());
  after.outcomes[0].complete=true;after.outcomes.push(after.outcomes[0].clone());assert!(counterplay_comparison(&before,&after).is_none());
 }
 #[test]
 fn formation_pass_preserves_existing_proposals_and_keeps_partial_games_unranked() {
  for text in [include_str!("../../tests/fixtures/native-continuous-kickoff-before.json"),include_str!("../../tests/fixtures/managed-virtual-preparation-kickoff.json")] {
   let s:State=serde_json::from_str(text).unwrap();let before=crate::match_checkpoint::state_digest(&s).unwrap();
   let r=Rules{max_decisions:1,..Default::default()};let seed=strategy();
   let old=optimize(&[s.clone()],&seed,&r,Default::default(),&Options{generations:1,candidates_per_generation:4,elites:1,match_budget:25}).unwrap();
   let new=optimize_with_formation(&[s.clone()],&seed,&r,Default::default(),&Options{generations:1,candidates_per_generation:4,elites:1,match_budget:30}).unwrap();
   assert!(new.search.evaluations.len()>=old.search.evaluations.len());assert!(new.search.evaluations.len()<=old.search.evaluations.len()+1);
   for (a,b) in old.search.evaluations.iter().zip(&new.search.evaluations) {
    assert_eq!(simulation_search::key(&a.strategy).unwrap(),simulation_search::key(&b.strategy).unwrap());
    for (a,b) in a.outcomes.iter().zip(&b.outcomes) {assert_eq!(serde_json::to_value((&a.score,&a.metrics,a.utility,a.complete)).unwrap(),serde_json::to_value((&b.score,&b.metrics,b.utility,b.complete)).unwrap());}
   }
   assert!(new.search.selected.is_none());assert_eq!(new.formation.as_ref().unwrap().completed,0);assert!(new.formation.as_ref().unwrap().attempted>0);
   assert!(new.search.matches<=30);assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
  }
 }
 #[test]
 fn diverse_formation_keeps_legacy_candidates_and_unknowns_unranked() {
  let s=state();let before=crate::match_checkpoint::state_digest(&s).unwrap();let seed=strategy();
  let rules=Rules{max_decisions:1,..Default::default()};let options=Options{generations:1,candidates_per_generation:4,elites:1,match_budget:30};
  let old=optimize_with_formation(&[s.clone()],&seed,&rules,Default::default(),&options).unwrap();
  let new=optimize_with_formation_diversity(&[s.clone()],&seed,&rules,Default::default(),&options).unwrap();
  assert!(new.search.evaluations.len()>old.search.evaluations.len());
  for (a,b) in old.search.evaluations.iter().zip(&new.search.evaluations) {
   assert_eq!(simulation_search::key(&a.strategy).unwrap(),simulation_search::key(&b.strategy).unwrap());
   assert_eq!(serde_json::to_value((&a.outcomes[0].score,&a.outcomes[0].metrics,a.complete)).unwrap(),serde_json::to_value((&b.outcomes[0].score,&b.outcomes[0].metrics,b.complete)).unwrap());
  }
  let diversity=new.formation.as_ref().unwrap().diversity.as_ref().unwrap();
  assert_eq!(diversity.attempted_shapes.len(),3);assert!(diversity.completed_shapes.is_empty());
  assert!(diversity.added_candidates<=3);assert!(new.search.selected.is_none());assert!(new.search.matches<=options.match_budget);
  assert_eq!(before,crate::match_checkpoint::state_digest(&s).unwrap());
 }
 #[test]
 fn unknown_no_root_outcome_remains_unranked_and_is_not_a_completed_cache_hit() {
  let mut e=Evaluator::default();let mut used=0;let r=Rules{max_decisions:1,..Default::default()};
  let a=e.evaluate(&[state()],strategy(),0,&r,&Objectives::default(),&mut used,5).unwrap();
  assert_eq!(used,1);assert!(!a.complete);assert!(a.worst_utility.is_none());
  let b=e.evaluate(&[state()],strategy(),0,&r,&Objectives::default(),&mut used,5).unwrap();
  assert_eq!(used,1);assert!(!b.complete);assert!(b.worst_utility.is_none());assert_eq!(e.work.completed_cache_hits,0);assert_eq!(e.work.retained_prefix_hits,1);
 }
 #[test]
 fn invalid_inputs_are_rejected_without_any_work() {
  let mut e=Evaluator::default();let mut used=0;
  assert!(e.evaluate(&[],strategy(),0,&Rules::default(),&Objectives::default(),&mut used,5).is_err());
  let r=Rules{opponent:simulation::Opponent::DiagnosticPlanner,..Default::default()};
  assert!(e.evaluate(&[state()],strategy(),0,&r,&Objectives::default(),&mut used,5).is_err());
  assert_eq!(used,0);assert_eq!(e.work.control_matches,0);
 }
 #[test]
 fn retained_context_ignores_labels_but_separates_policy_rules_and_rng() {
  let s=state();let r=Rules{max_decisions:1,..Default::default()};let mut e=Evaluator::default();let mut used=0;
  let mut p=strategy();let weights=Objectives::default();
  e.evaluate(&[s.clone()],p.clone(),0,&r,&weights,&mut used,25).unwrap();
  p.label="Same physical plan, different provenance".into();
  e.evaluate(&[s.clone()],p.clone(),0,&r,&weights,&mut used,25).unwrap();
  assert_eq!(e.work.control_matches,1);assert_eq!(e.work.retained_prefix_hits,1);
  p.objectives.energy=4.;
  e.evaluate(&[s.clone()],p.clone(),0,&r,&weights,&mut used,25).unwrap();
  assert_eq!(e.work.control_matches,2);
  let changed_rules=Rules{max_decisions:2,..r.clone()};
  e.evaluate(&[s.clone()],p.clone(),0,&changed_rules,&weights,&mut used,25).unwrap();
  assert_eq!(e.work.control_matches,3);
  let mut changed_rng=s;changed_rng.draw_snapshot.generator.words[0]^=1;
  e.evaluate(&[changed_rng],p,0,&r,&weights,&mut used,25).unwrap();
  assert_eq!(e.work.control_matches,4);assert_eq!(used,4);
 }
}

#[cfg(test)]
mod complete_priority_tests {
 use super::*;
 #[test]
 fn final_priority_comparison_keeps_objectives_fixed_and_never_selects_incomplete_games(){
  let state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
  let search=crate::preparation_manager_changes::tests::search();let weights=search.scoring_objectives;
  let original=serde_json::to_value(&search.evaluations[0]).unwrap();
  let mut result=ResultSet{search,work:Default::default(),formation:None,manager_changes:None};
  let report=compare_move_priorities(&[state],&mut result,&Rules{max_decisions:1,..Default::default()},&weights,20,&mut Evaluator::default()).unwrap().unwrap();
  assert_eq!(report.trials.len(),4);assert!(report.trials.iter().all(|t|!t.complete&&!t.selected));
  assert_eq!(result.search.selected,Some(0));assert_eq!(original,serde_json::to_value(&result.search.evaluations[0]).unwrap());
  assert_eq!(serde_json::to_value(weights).unwrap(),serde_json::to_value(result.search.scoring_objectives).unwrap());
  assert!(result.search.matches<=20);
 }
}
