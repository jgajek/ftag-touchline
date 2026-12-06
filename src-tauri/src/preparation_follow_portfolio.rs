//! Reuse server-owned strategy knowledge, never a foreign-weight scored outcome.
use super::{Cache,Priority};
use crate::{format::Result,simulation::{State,Objectives},simulation_adversarial::Strategy,simulation_search::Evaluation};
use sha2::{Digest,Sha256};
use serde::Serialize;

pub struct Candidate {pub strategy:Strategy,pub key:[u8;32],source_priority:Priority,estimate:f64}
#[derive(Clone,Serialize)]
pub struct Report {
 pub source_priority:Priority,pub estimated_utility:f64,pub complete:bool,
 pub actual_utility:Option<f64>,pub selected:bool,
 #[serde(skip_serializing_if="Option::is_none")] pub extra_attempts:Option<usize>,
 #[serde(skip_serializing_if="Option::is_none")] pub reason:Option<String>,
 #[serde(skip)] pub(super) key:[u8;32],
}
pub(super) fn strategy_key(strategy:&Strategy)->Result<[u8;32]> {
 Ok(Sha256::digest(crate::simulation_search::key(strategy)?).into())
}
pub(super) fn binding(state:&State,health:bool,formation:bool)->Result<[u8;32]> {
 Ok(Sha256::digest(serde_json::to_vec(&("follow-priority-portfolio-v1",
  crate::match_checkpoint::state_digest(state)?,health,formation)).map_err(|e|e.to_string())?).into())
}
pub(super) fn propose(cache:&Cache,context:[u8;32],matching:[u8;32],priority:Priority,
 weights:&Objectives,threshold:Option<f64>,exclude:&[[u8;32]])->Result<Option<Candidate>> {
 weights.validate()?;
 let mut best:Option<Candidate>=None;
 for entry in &cache.advice {
  if entry.match_binding!=matching || entry.advice.priority==priority
   || !entry.advice.follow.as_ref().is_some_and(|r|r.scored) {continue;}
  let plan=&entry.advice.selected;let key=strategy_key(&plan.strategy)?;
  if exclude.contains(&key) || cache.transferred.contains(&(context,key)) {continue;}
  // An already selected exact strategy has already been evaluated under the
  // requested weights. Different foreign summaries do not justify repeating it.
  if cache.advice.iter().filter(|e|e.context==context)
   .any(|e|strategy_key(&e.advice.selected.strategy).ok()==Some(key)) {continue;}
  let result=crate::cup_match::result_points(plan.score,plan.cup_result.as_ref(),0);
  let estimate=plan.metrics.utility(weights,result);
  if !estimate.is_finite() || threshold.is_some_and(|v|estimate<=v) {continue;}
  if best.as_ref().is_none_or(|b|estimate>b.estimate) {
   best=Some(Candidate{strategy:plan.strategy.clone(),key,source_priority:entry.advice.priority,estimate});
  }
 }
 Ok(best)
}
pub(super) fn available_keys(cache:&Cache,matching:[u8;32],priority:Priority)->Result<Vec<[u8;32]>> {
 let mut keys=cache.advice.iter().filter(|e|e.match_binding==matching && e.advice.priority!=priority)
  .map(|e|strategy_key(&e.advice.selected.strategy)).collect::<Result<Vec<_>>>()?;
 keys.sort();keys.dedup();Ok(keys)
}
impl Candidate {
 pub(super) fn report(&self,evaluation:Option<&Evaluation>)->Report {
  let evaluation=evaluation.filter(|e|strategy_key(&e.strategy).ok()==Some(self.key));
  let complete=evaluation.is_some_and(|e|e.complete);
  Report{source_priority:self.source_priority,estimated_utility:self.estimate,complete,
   actual_utility:if complete {evaluation.and_then(|e|e.worst_utility)}else{None},selected:false,key:self.key,
   extra_attempts:None,reason:None}
 }
}

#[cfg(feature="follow-priority-cache")]
impl Candidate {
 // A foreign summary only nominates a hypothesis. Its complete native replay
 // under the requested objectives must beat the trusted private incumbent.
 pub(super) fn refresh(&self,state:&State,out:&mut crate::preparation_advice::Advice,
  rules:&crate::simulation::Rules,budget:usize,evaluator:&mut crate::follow_search::Evaluator) {
  evaluator.work=Default::default();let mut attempts=0;
  let evaluation=evaluator.evaluate_remaining(std::slice::from_ref(state),self.strategy.clone(),0,rules,
   &out.scoring_objectives,&mut attempts,budget);
  let mut report=self.report(evaluation.as_ref().ok());
  report.extra_attempts=Some(attempts);
  report.reason=Some(match &evaluation {
   Err(error)=>format!("Evaluation unavailable; retained completed plan: {error}"),
   Ok(e) if e.invalid.is_some()=>format!("Unavailable: {}",e.invalid.as_ref().unwrap()),
   Ok(e) if !e.complete=>"Incomplete native continuation remains unscored; retained completed plan".into(),
   Ok(_)=>"Completed learned-plan comparison under requested objectives".into(),
  });
  if let Ok(e)=&evaluation {
   if e.complete && e.worst_utility.is_some_and(|u|u>out.selected.utility) {
    let replacement=crate::preparation_advice::plan(e,state).and_then(|plan|
     crate::preparation_advice::lineup(state,&plan.strategy).map(|lineup|(plan,lineup)));
    match replacement {
     Ok((plan,(lineup,benched)))=>{out.selected=plan;out.lineup=lineup;out.benched=benched;report.selected=true;},
     Err(error)=>report.reason=Some(format!("Plan presentation unavailable; retained completed plan: {error}")),
    }
   }
  }
  let complete=usize::from(report.complete);
  let review=out.follow.as_mut().expect("refresh requires a server-owned completed Follow plan");
  review.preparation_matches=0;review.attempts=attempts;review.candidates=2;
  review.completed=1+complete;review.excluded=1-complete;review.reused_plan=!report.selected;
  review.improved=out.baseline.as_ref().is_some_and(|p|out.selected.utility>p.utility);
  review.seeded_from_retained=false;review.priority_transfer=Some(report);
  review.formation=None;review.manager_changes=None;review.work=Some(std::mem::take(&mut evaluator.work));
  #[cfg(feature="possession-exit-review")]
  {review.possession_exit=None;}
  #[cfg(feature="wing-kickoff-review")]
  {review.wing_kickoff=None;}
  out.matches=attempts;out.completed_candidates=review.completed;out.excluded_candidates=review.excluded;
  out.reused_candidates=usize::from(review.reused_plan);out.reused_base_matches=0;out.reused_match_evaluations=0;
 }
}

#[cfg(feature="follow-priority-append")]
impl Candidate {
 pub(super) fn append(&self,states:&[State],result:&mut crate::follow_search::ResultSet,
  rules:&crate::simulation::Rules,weights:&Objectives,budget:usize,evaluator:&mut crate::follow_search::Evaluator)
  ->Result<(Report,bool)> {
  if let Some(e)=result.search.evaluations.iter().find(|e|e.complete && strategy_key(&e.strategy).ok()==Some(self.key)) {
   let mut report=self.report(Some(e));report.extra_attempts=Some(0);report.reason=Some("Already evaluated under requested objectives".into());
   return Ok((report,true));
  }
  let mut report=self.report(None);report.extra_attempts=Some(0);
  if result.search.matches>=budget {report.reason=Some("No unused Follow budget; ordinary review retained".into());return Ok((report,false));}
  let started=std::time::Instant::now();let before=result.search.matches;
  evaluator.work=result.work.clone();let generation=result.search.generations.len();
  let evaluation=evaluator.evaluate_remaining(states,self.strategy.clone(),generation,rules,weights,&mut result.search.matches,budget);
  let considered=match evaluation {
   Ok(e)=>{
    report=self.report(Some(&e));
    report.reason=Some(if let Some(error)=&e.invalid {format!("Unavailable: {error}")}
     else if let Some(failure)=e.outcomes.iter().find_map(|o|o.failure.as_ref()) {format!("Native continuation unknown: {}",failure.message)}
     else if e.complete {"Completed additional requested-objective comparison".into()}
     else if !e.outcomes.is_empty() {"Incomplete native continuation remains unscored".into()}
     else {"Insufficient unused budget; continuation remains unscored".into()});
    let considered=e.complete || e.invalid.is_some() || !e.outcomes.is_empty();
    let index=result.search.evaluations.len();result.search.evaluations.push(e);result.search.generations.push(vec![index]);considered
   },
   Err(error)=>{report.reason=Some(format!("Evaluation unavailable; ordinary review retained: {error}"));true},
  };
  report.extra_attempts=Some(result.search.matches-before);
  result.work=std::mem::take(&mut evaluator.work);result.search.elapsed_ms+=started.elapsed().as_millis() as u64;
  let order=crate::simulation_search::ranked(&result.search.evaluations);result.search.selected=order.first().copied();
  result.search.pareto_front=order.iter().copied().filter(|&a|!order.iter().any(|&b|
   crate::simulation_metrics::dominates(&result.search.evaluations[b].worst_benefits.unwrap(),&result.search.evaluations[a].worst_benefits.unwrap()))).collect();
  result.search.reused_matches=result.search.evaluations.iter().flat_map(|e|&e.outcomes).filter(|o|o.reused_scenario.is_some()).count();
  if let Some(manager)=&mut result.manager_changes {
   for t in &mut manager.trials {t.selected=t.evaluation_index.is_some() && t.evaluation_index==result.search.selected;}
  }
  if let Some(coverage)=&mut result.formation {
   for t in [coverage.directed_attack.as_mut().and_then(|r|r.trial.as_mut()),coverage.finishing_reserve.as_mut().and_then(|r|r.trial.as_mut())].into_iter().flatten() {
    t.selected=result.search.selected==Some(t.evaluation_index);
   }
   if let Some(counterplay)=&mut coverage.counterplay {
    let selected=result.search.selected.map(|i|strategy_key(&result.search.evaluations[i].strategy)).transpose()?;
    for t in &mut counterplay.trials {t.selected=t.complete && selected==Some(strategy_key(&t.proposal.strategy)?);}
   }
  }
  Ok((report,considered))
 }
}

#[cfg(test)]
mod tests {
 use super::*;
 use crate::preparation_advice::Advice;
 fn advice()->Advice {
  let search=crate::preparation_manager_changes::tests::search();
  let e=&search.evaluations[0];let o=&e.outcomes[0];
  Advice{reserve_players:None,follow:Some(super::super::Review{move_priorities:None,mode:super::super::Mode::Broad,scored:true,improved:false,reused_plan:false,
   formation_candidate:false,preparation_matches:1,attempts:1,candidates:1,completed:1,excluded:0,
   seeded_from_retained:false,priority_transfer:None,formation:None,work:None,manager_changes:None,
   #[cfg(feature="possession-exit-review")] possession_exit:None,
   #[cfg(feature="wing-kickoff-review")] wing_kickoff:None}),
   tactics:None,chase:None,formation:None,rest:None,late_rest:None,manager_changes:None,corner:None,setpiece:None,
   assignment:None,specialist:None,portfolio:None,refinement:None,human_side:0,priority:Priority::Balanced,
   scoring_objectives:search.scoring_objectives,club:"Human".into(),opponent:"AI".into(),baseline:None,
   selected:crate::preparation_advice::Plan{opening:None,matchup:None,score:o.score,utility:o.utility,metrics:o.metrics.clone(),
    strategy:e.strategy.clone(),replays:o.replays,cup_result:None,manager:None},
   lineup:vec![],benched:vec![],matches:1,completed_candidates:1,elapsed_ms:0,cache_hit:false,
   reused_candidates:0,reused_base_matches:0,reused_match_evaluations:0,excluded_candidates:0}
 }
 #[test]
 fn transfer_requires_exact_private_binding_and_new_unscored_hypothesis() {
  let state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
  let matching=binding(&state,true,false).unwrap();let context=[2;32];let mut altered=state.clone();
  altered.draw_snapshot.generator.words[0]^=1;let other=binding(&altered,true,false).unwrap();assert_ne!(matching,other);
  let mut cache=Cache::default();cache.advice.push_back(super::super::Entry{context:[1;32],mode:super::super::Mode::Broad,
   advice:advice(),match_binding:matching,foreign_keys:vec![]});
  let weights=Objectives::default();
  let p=propose(&cache,context,matching,Priority::PositionalXp,&weights,None,&[]).unwrap().unwrap();
  let report=p.report(None);assert!(!report.complete && !report.selected && report.actual_utility.is_none());
  assert!(report.estimated_utility>0.);
  assert!(propose(&cache,context,other,Priority::PositionalXp,&weights,None,&[]).unwrap().is_none());
  assert!(propose(&cache,context,matching,Priority::Balanced,&weights,None,&[]).unwrap().is_none());
  assert!(propose(&cache,context,matching,Priority::PositionalXp,&weights,Some(p.estimate),&[]).unwrap().is_none());
  assert!(propose(&cache,context,matching,Priority::PositionalXp,&weights,None,&[p.key]).unwrap().is_none());
  cache.transferred.push_back((context,p.key));
  assert!(propose(&cache,context,matching,Priority::PositionalXp,&weights,None,&[]).unwrap().is_none());
  cache.transferred.clear();cache.advice[0].advice.follow.as_mut().unwrap().scored=false;
  assert!(propose(&cache,context,matching,Priority::PositionalXp,&weights,None,&[]).unwrap().is_none());
 }
 #[cfg(feature="follow-priority-append")]
 #[test]
 fn appended_unknown_or_unfunded_trial_keeps_completed_ordinary_plan() {
  let state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
  let mut strategy=advice().selected.strategy;strategy.policy.replay_budget=1;strategy.policy.max_actions=1;
  let candidate=Candidate{key:strategy_key(&strategy).unwrap(),strategy,source_priority:Priority::Balanced,estimate:9999.};
  let make=||crate::follow_search::ResultSet{search:crate::preparation_manager_changes::tests::search(),work:Default::default(),formation:None,manager_changes:None};
  let mut result=make();let mut evaluator=crate::follow_search::Evaluator::default();let weights=Objectives::default();
  let (report,considered)=candidate.append(std::slice::from_ref(&state),&mut result,&Default::default(),&weights,1,&mut evaluator).unwrap();
  assert!(!considered && !report.complete && report.actual_utility.is_none());assert_eq!(report.extra_attempts,Some(0));
  assert_eq!(result.search.selected,Some(0));assert_eq!(result.search.evaluations.len(),1);assert_eq!(evaluator.work.control_matches,0);
  let mut result=make();let rules=crate::simulation::Rules{max_decisions:1,..Default::default()};
  let (report,considered)=candidate.append(std::slice::from_ref(&state),&mut result,&rules,&weights,6,&mut evaluator).unwrap();
  assert!(considered && !report.complete && !report.selected && report.actual_utility.is_none());
  assert_eq!(report.extra_attempts,Some(1));assert_eq!(result.search.matches,2);assert_eq!(result.search.selected,Some(0));
  assert_eq!(result.search.evaluations[0].worst_utility,Some(3000.));
 }
 #[cfg(feature="follow-priority-cache")]
 #[test]
 fn refreshed_unknown_trial_cannot_replace_completed_incumbent() {
  let state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
  let mut out=advice();let before=serde_json::to_value(&out.selected).unwrap();
  let mut strategy=out.selected.strategy.clone();strategy.policy.replay_budget=1;strategy.policy.max_actions=1;
  let candidate=Candidate{key:strategy_key(&strategy).unwrap(),strategy,source_priority:Priority::Win,estimate:9999.};
  let rules=crate::simulation::Rules{max_decisions:1,..Default::default()};
  let mut evaluator=crate::follow_search::Evaluator::default();candidate.refresh(&state,&mut out,&rules,6,&mut evaluator);
  assert_eq!(serde_json::to_value(&out.selected).unwrap(),before);
  let review=out.follow.unwrap();let report=review.priority_transfer.unwrap();
  assert!(!report.complete && !report.selected && report.actual_utility.is_none());
  assert!(review.reused_plan);assert!(review.attempts<=6);assert_eq!(review.completed,1);assert_eq!(review.excluded,1);
 }
}
