//! Product preparation refinement under the same full-match Follow evaluator.
use crate::{format::Result,preparation_advice::{self,Advice},simulation::{State,Rules},simulation_search::Options,turn_search::Priority};
use serde::Serialize;
use sha2::{Digest,Sha256};
use std::{collections::VecDeque,sync::{Mutex,OnceLock},time::Instant};
pub use crate::follow_search::Refinement as Mode;
#[cfg(feature="follow-priority-portfolio")]
#[path="preparation_follow_portfolio.rs"]
mod priority_portfolio;
#[derive(Clone,Serialize)]
pub struct Review {
 #[serde(skip_serializing_if="Option::is_none")] pub move_priorities:Option<crate::follow_search::ManagerReview>,
 pub mode:Mode,pub scored:bool,pub improved:bool,pub reused_plan:bool,pub formation_candidate:bool,
 #[cfg(feature="wing-kickoff-review")]
 #[serde(skip_serializing_if="Option::is_none")] pub wing_kickoff:Option<crate::follow_search::ManagerReview>,
 pub preparation_matches:usize,pub attempts:usize,pub candidates:usize,pub completed:usize,pub excluded:usize,
 #[cfg(feature="follow-incumbent-seed")] pub seeded_from_retained:bool,
 #[cfg(feature="follow-priority-portfolio")]
 #[serde(skip_serializing_if="Option::is_none")] pub priority_transfer:Option<priority_portfolio::Report>,
 #[serde(skip_serializing_if="Option::is_none")] pub formation:Option<crate::follow_search::FormationCoverage>,
 #[serde(skip_serializing_if="Option::is_none")] pub work:Option<crate::follow_search::Work>,
 #[serde(skip_serializing_if="Option::is_none")] pub manager_changes:Option<crate::follow_search::ManagerReview>,
 #[cfg(feature="possession-exit-review")]
 #[serde(skip_serializing_if="Option::is_none")] pub possession_exit:Option<crate::follow_search::ManagerReview>,
}
struct Entry {context:[u8;32],mode:Mode,advice:Advice,
 #[cfg(feature="follow-priority-portfolio")] match_binding:[u8;32],
 #[cfg(feature="follow-priority-portfolio")] foreign_keys:Vec<[u8;32]>}
#[derive(Default)]
struct Cache {advice:VecDeque<Entry>,evaluator:Option<([u8;32],crate::follow_search::Evaluator)>,
 #[cfg(feature="follow-priority-portfolio")] transferred:VecDeque<([u8;32],[u8;32])>}
#[cfg(any(test,feature="follow-priority-cache"))]
const CACHED_CONTEXTS:usize=4;
// Each exact private context has three public refinement modes. Evict whole
// contexts, not individual modes: otherwise changing priorities can silently
// discard the stronger completed plan used when returning to a cheaper mode.
#[cfg(any(test,feature="follow-priority-cache"))]
fn retain_recent_contexts<T>(entries:&mut VecDeque<T>,context:impl Fn(&T)->[u8;32]) {
 let mut retained=Vec::with_capacity(CACHED_CONTEXTS);
 for entry in entries.iter() {
  let key=context(entry);
  if !retained.contains(&key) && retained.len()<CACHED_CONTEXTS {retained.push(key);}
 }
 entries.retain(|e|retained.contains(&context(e)));
}
fn context(state:&State,priority:Priority,health:bool,formation:bool)->Result<[u8;32]> {
 Ok(Sha256::digest(serde_json::to_vec(&("preparation-follow-v15",crate::match_checkpoint::state_digest(state)?,priority,health,formation)).map_err(|e|e.to_string())?).into())
}
// Only advice computed for the identical private kickoff and preferences may
// enter this comparison. Never reconstruct a completed outcome from client JSON.
fn inherit_better(out:&mut Advice,known:&Advice) {
 if !out.follow.as_ref().is_some_and(|r|r.scored) || known.selected.utility<=out.selected.utility {return;}
 out.selected=known.selected.clone();out.lineup=known.lineup.clone();out.benched=known.benched.clone();out.reserve_players=known.reserve_players.clone();
 let review=out.follow.as_mut().unwrap();
 if !review.reused_plan {review.candidates+=1;review.completed+=1;out.completed_candidates+=1;out.reused_candidates+=1;}
 review.reused_plan=true;review.improved=out.baseline.as_ref().is_some_and(|p|out.selected.utility>p.utility);
 #[cfg(feature="follow-priority-portfolio")]
 if let Some(transfer)=&mut review.priority_transfer {transfer.selected=false;}
 if let Some(priority)=&mut review.move_priorities {for trial in &mut priority.trials {trial.selected=false;}}
 if let Some(manager)=&mut review.manager_changes {for trial in &mut manager.trials {trial.selected=false;}}
 #[cfg(feature="wing-kickoff-review")]
 if let Some(wing)=&mut review.wing_kickoff {for trial in &mut wing.trials {trial.selected=false;}}
 #[cfg(feature="possession-exit-review")]
 if let Some(tactic)=&mut review.possession_exit {for trial in &mut tactic.trials {trial.selected=false;}}
 if let Some(counterplay)=review.formation.as_mut().and_then(|f|f.counterplay.as_mut()) {
  for trial in &mut counterplay.trials {trial.selected=false;}
 }
 if let Some(trial)=review.formation.as_mut().and_then(|f|f.directed_attack.as_mut()).and_then(|r|r.trial.as_mut()) {trial.selected=false;}
 if let Some(trial)=review.formation.as_mut().and_then(|f|f.finishing_reserve.as_mut()).and_then(|r|r.trial.as_mut()) {trial.selected=false;}
}
pub fn advise(initial:&State,priority:Priority,health:bool,formation:bool,mode:Mode)->Result<Advice> {
 let state=preparation_advice::human_perspective(initial)?;let started=Instant::now();let key=context(&state,priority,health,formation)?;
 static CACHE:OnceLock<Mutex<Cache>>=OnceLock::new();
 let mut cache=CACHE.get_or_init(||Mutex::new(Cache::default())).lock().map_err(|e|e.to_string())?;
 let known=cache.advice.iter().filter(|e|e.context==key).max_by(|a,b|a.advice.selected.utility.total_cmp(&b.advice.selected.utility)).map(|e|e.advice.clone());
 #[cfg(feature="follow-priority-portfolio")]
 let match_binding=priority_portfolio::binding(&state,health,formation)?;
 #[cfg(any(feature="follow-priority-preparations",all(feature="follow-priority-reuse",not(feature="follow-priority-cache"))))]
 let evaluator_binding=match_binding;
 #[cfg(all(not(feature="follow-priority-preparations"),any(not(feature="follow-priority-reuse"),feature="follow-priority-cache")))]
 let evaluator_binding=key;
 #[cfg(feature="follow-priority-portfolio")]
 let warm_transfer=known.as_ref().map(|prior|priority_portfolio::propose(&cache,key,match_binding,priority,
  &prior.scoring_objectives,Some(prior.selected.utility),
  cache.advice.iter().find(|e|e.context==key && e.mode==mode).map_or(&[],|e|e.foreign_keys.as_slice()))).transpose()?.flatten();
 if let Some(at)=cache.advice.iter().position(|e|e.context==key && e.mode==mode) {
  #[cfg(feature="follow-priority-cache")]
  if let Some(candidate)=&warm_transfer {
   let foreign_keys=priority_portfolio::available_keys(&cache,match_binding,priority)?;
   let mut entry=cache.advice.remove(at).unwrap();
   if let Some(prior)=known.as_ref() {inherit_better(&mut entry.advice,prior);}
   let mut evaluator=match cache.evaluator.take() {Some((binding,e)) if binding==evaluator_binding=>e,_=>Default::default()};
   candidate.refresh(&state,&mut entry.advice,&Rules::default(),if mode==Mode::Reserves {15}else if mode==Mode::Complete {135}else{30},&mut evaluator);
   cache.evaluator=Some((evaluator_binding,evaluator));
   cache.transferred.push_front((key,candidate.key));cache.transferred.truncate(16);
   entry.foreign_keys=foreign_keys;entry.advice.cache_hit=false;
   entry.advice.elapsed_ms=started.elapsed().as_millis() as u64;
   if mode==Mode::Complete {entry.advice.reserve_players=Some(preparation_advice::reserve_players(&state,&entry.advice.selected.strategy)?);}
  let out=entry.advice.clone();cache.advice.push_front(entry);return Ok(out);
  }
  #[cfg(feature="follow-priority-portfolio")]
  let reuse=warm_transfer.is_none();
  #[cfg(not(feature="follow-priority-portfolio"))]
  let reuse=true;
  if reuse {
  let mut entry=cache.advice.remove(at).unwrap();if let Some(known)=known {inherit_better(&mut entry.advice,&known);}
  entry.advice.cache_hit=true;entry.advice.elapsed_ms=started.elapsed().as_millis() as u64;
  if let Some(review)=&mut entry.advice.follow {review.work=None;}
  if mode==Mode::Complete {entry.advice.reserve_players=Some(preparation_advice::reserve_players(&state,&entry.advice.selected.strategy)?);}
  let out=entry.advice.clone();cache.advice.push_front(entry);return Ok(out);
  }
  // Keep the completed incumbent in `known`, but re-evaluate this mode when
  // a newly available foreign strategy has not yet been tried under its weights.
  #[cfg(feature="follow-priority-portfolio")]
  cache.advice.remove(at);
 }
 let mut out=if formation {preparation_advice::advise_with_formation_candidate(&state,priority,health)?}
  else if health {preparation_advice::advise_with_health_candidate(&state,priority)?}else{preparation_advice::advise(&state,priority)?};
 let settings=if mode==Mode::Complete {Options{generations:2,candidates_per_generation:12,elites:2,match_budget:100}}
 else {Options{generations:1,candidates_per_generation:if mode==Mode::Reserves {2}else{4},elites:1,match_budget:if mode==Mode::Reserves {15}else{30}}};
 #[cfg(all(feature="follow-priority-portfolio",not(feature="follow-priority-cache")))]
 let transfer=if known.is_some() {warm_transfer}else{
  priority_portfolio::propose(&cache,key,match_binding,priority,&out.scoring_objectives,None,&[])?
 };
 #[cfg(feature="follow-priority-portfolio")]
 let foreign_keys=priority_portfolio::available_keys(&cache,match_binding,priority)?;
 #[cfg(all(feature="follow-priority-portfolio",not(feature="follow-priority-append"),not(feature="follow-priority-cache")))]
 if let Some(candidate)=&transfer {
  cache.transferred.push_front((key,candidate.key));cache.transferred.truncate(16);
 }
 // Keep four preparations for one exact private kickoff. The offline reuse
 // variant retains them across preferences; Evaluator still keys outcomes and
 // remaining-work bounds by the requested objectives and reviews under them.
 let mut evaluator=match cache.evaluator.take() {Some((binding,e)) if binding==evaluator_binding=>e,_=>Default::default()};
 let seed=&out.selected.strategy;
 // A completed same-kickoff plan can seed the next refinement without
 // reconstructing its private replay. Every new candidate is still evaluated
 // under the current objectives and ordinary caller budget.
 #[cfg(all(feature="follow-incumbent-seed",not(feature="follow-priority-cache")))]
 let (seed,seeded_from_retained)=match known.as_ref() {
  Some(prior) if crate::simulation_search::key(&prior.selected.strategy)?!=crate::simulation_search::key(seed)? =>(&prior.selected.strategy,true),
  _=>(seed,false),
 };
 #[cfg(feature="follow-priority-cache")]
 let seeded_from_retained=false;
 #[cfg(all(feature="follow-priority-portfolio",not(feature="follow-priority-append"),not(feature="follow-priority-cache")))]
 let seed=transfer.as_ref().map_or(seed,|candidate|&candidate.strategy);
 #[cfg(all(feature="follow-priority-portfolio",not(feature="follow-priority-append"),not(feature="follow-priority-cache")))]
 let seeded_from_retained=seeded_from_retained && transfer.is_none();
 let result=if mode==Mode::Complete {
  crate::follow_search::refine_with_finishing_mode(std::slice::from_ref(&state),seed,&Rules::default(),out.scoring_objectives,&settings,mode,&mut evaluator)
 }else if mode==Mode::Coordinated {
  crate::follow_search::refine_with_finishing_reserve(std::slice::from_ref(&state),seed,&Rules::default(),out.scoring_objectives,&settings,&mut evaluator)
 }else {
  crate::follow_search::refine(std::slice::from_ref(&state),seed,&Rules::default(),out.scoring_objectives,&settings,mode,&mut evaluator)
 };
 #[cfg(all(feature="follow-priority-append",not(feature="follow-priority-cache")))]
 let mut appended_transfer=None;
 #[cfg(feature="possession-exit-review")]
 let mut possession_exit=None;
 #[cfg(feature="wing-kickoff-review")]
 let mut wing_kickoff=None;
 #[cfg(all(feature="possession-exit-review",not(feature="coordinated-tactic-order")))]
 let defer_tactic=false;
 #[cfg(all(feature="possession-exit-review",feature="coordinated-tactic-order"))]
 // Reuse a completed same-context wing plan before testing its tactics.
 let defer_tactic=mode==Mode::Coordinated && known.as_ref().is_some_and(|a|
  crate::simulation_search::key(&a.selected.strategy).ok().is_some_and(|key|
   a.follow.as_ref().and_then(|r|r.wing_kickoff.as_ref()).is_some_and(|r|
    r.trials.iter().any(|t|t.complete && t.selected && t.utility==Some(a.selected.utility)
     && crate::simulation_search::key(&t.strategy).ok().as_ref()==Some(&key)))));
 let policy_budget=settings.match_budget+if mode==Mode::Complete {15}else{0};
 let mut move_priorities=None;
 let result=result.and_then(|mut result|{
  crate::follow_search::compare_manager_changes(std::slice::from_ref(&state),&mut result,&Rules::default(),&out.scoring_objectives,policy_budget,&mut evaluator)?;
  #[cfg(feature="possession-exit-review")]
  if !defer_tactic {
   possession_exit=crate::follow_search::compare_possession_exit(std::slice::from_ref(&state),&mut result,&Rules::default(),&out.scoring_objectives,policy_budget,&mut evaluator)?;
  }
  #[cfg(feature="wing-kickoff-review")]
  if mode!=Mode::Reserves {wing_kickoff=crate::follow_search::compare_wing_kickoff(std::slice::from_ref(&state),&mut result,&Rules::default(),&out.scoring_objectives,policy_budget,&mut evaluator)?;}
  #[cfg(all(feature="possession-exit-review",feature="coordinated-tactic-order"))]
  if defer_tactic {
   possession_exit=crate::follow_search::compare_possession_exit(std::slice::from_ref(&state),&mut result,&Rules::default(),&out.scoring_objectives,policy_budget,&mut evaluator)?;
  }
  #[cfg(all(feature="follow-priority-append",not(feature="follow-priority-cache")))]
  if let Some(candidate)=&transfer {
   let (report,considered)=candidate.append(std::slice::from_ref(&state),&mut result,&Rules::default(),
    &out.scoring_objectives,policy_budget,&mut evaluator)?;
   if considered {cache.transferred.push_front((key,candidate.key));cache.transferred.truncate(16);}
   appended_transfer=Some(report);
  }
  if mode==Mode::Complete {
   // Reserve a separate bounded allowance so formation comparisons cannot
   // silently starve the final priority comparison.
   move_priorities=crate::follow_search::compare_move_priorities(std::slice::from_ref(&state),&mut result,
    &Rules::default(),&out.scoring_objectives,policy_budget+if priority==Priority::PlayerDevelopment {35}else{25},&mut evaluator)?;
  }
  #[cfg(feature="wing-kickoff-review")]
  {
   // Later comparisons can replace the winner reported by an earlier stage.
   let selected=result.search.selected;
   let refresh=|report:&mut crate::follow_search::ManagerReview| {
    for trial in &mut report.trials {trial.selected=trial.evaluation_index.is_some() && trial.evaluation_index==selected;}
   };
   if let Some(report)=&mut result.manager_changes {refresh(report);}
   #[cfg(feature="possession-exit-review")]
   if let Some(report)=&mut possession_exit {refresh(report);}
   if let Some(report)=&mut wing_kickoff {refresh(report);}
  }
  Ok(result)
 });
 cache.evaluator=Some((evaluator_binding,evaluator));
 let result=result?;let manager_changes=result.manager_changes;let work=result.work;let formation_coverage=result.formation;let result=result.search;
 let completed=result.evaluations.iter().filter(|e|e.complete).count();
 let scored=result.selected.is_some() || known.is_some();
 #[cfg(all(feature="follow-priority-portfolio",not(feature="follow-priority-append"),not(feature="follow-priority-cache")))]
 let priority_transfer=transfer.as_ref().map(|candidate|candidate.report(result.evaluations.first()));
 #[cfg(all(feature="follow-priority-append",not(feature="follow-priority-cache")))]
 let priority_transfer=appended_transfer;
 #[cfg(feature="follow-priority-cache")]
 let priority_transfer=None;
 let mut review=Review{move_priorities,mode,scored,improved:false,reused_plan:false,formation_candidate:formation,preparation_matches:out.matches,
  #[cfg(feature="wing-kickoff-review")] wing_kickoff,
  #[cfg(feature="possession-exit-review")] possession_exit,
  #[cfg(feature="follow-incumbent-seed")] seeded_from_retained,
  #[cfg(feature="follow-priority-portfolio")] priority_transfer,
  attempts:result.matches,candidates:result.evaluations.len(),completed,excluded:result.evaluations.len()-completed,formation:formation_coverage,work:Some(work),manager_changes};
 if scored {
  if let Some(selected)=result.selected {
   out.baseline=preparation_advice::plan(&result.evaluations[0],&state).ok();
   out.selected=preparation_advice::plan(&result.evaluations[selected],&state)?;
   (out.lineup,out.benched)=preparation_advice::lineup(&state,&out.selected.strategy)?;
  }else {
   // A failed new search must not discard a proven plan from another mode.
   let prior=known.as_ref().unwrap();out.baseline=prior.baseline.clone();out.selected=prior.selected.clone();
   out.lineup=prior.lineup.clone();out.benched=prior.benched.clone();
   review.reused_plan=true;review.candidates+=1;review.completed+=1;
  }
  review.improved=out.baseline.as_ref().is_some_and(|p|out.selected.utility>p.utility);
  // Prior-stage trial flags describe a different comparison basis. The actual
  // chosen policy still contains every selected tactics/manager instruction.
  out.manager_changes=None;out.tactics=None;out.chase=None;out.formation=None;out.rest=None;out.late_rest=None;out.corner=None;out.setpiece=None;
  out.assignment=None;out.specialist=None;out.portfolio=None;out.refinement=None;
  out.matches=result.matches;out.completed_candidates=review.completed;out.excluded_candidates=review.excluded;
  out.reused_candidates=usize::from(review.reused_plan);out.reused_base_matches=0;out.reused_match_evaluations=0;
 }
 out.follow=Some(review);if let Some(known)=known {inherit_better(&mut out,&known);}
 #[cfg(feature="follow-priority-portfolio")]
 if let Some(transfer)=out.follow.as_mut().and_then(|r|r.priority_transfer.as_mut()) {
  transfer.selected=transfer.complete && priority_portfolio::strategy_key(&out.selected.strategy)?==transfer.key;
 }
 if mode==Mode::Complete {out.reserve_players=Some(preparation_advice::reserve_players(&state,&out.selected.strategy)?);}
 out.elapsed_ms=started.elapsed().as_millis() as u64;out.cache_hit=false;
 if scored {cache.advice.push_front(Entry{context:key,mode,advice:out.clone(),
  #[cfg(feature="follow-priority-portfolio")] match_binding,
  #[cfg(feature="follow-priority-portfolio")] foreign_keys});
  #[cfg(feature="follow-priority-cache")]
  {retain_recent_contexts(&mut cache.advice,|e|e.context);debug_assert!(cache.advice.len()<=CACHED_CONTEXTS*4);}
  #[cfg(not(feature="follow-priority-cache"))]
  cache.advice.truncate(4);
 }
 Ok(out)
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 fn normal_mode_and_priority_switches_retain_the_stronger_plan_and_cheap_mode() {
  let b=[1;32];let xp=[2;32];let energy=[3;32];let win=[4;32];
  let mut entries=VecDeque::new();
  for entry in [(b,Mode::Reserves,1000),(b,Mode::Broad,1000),(b,Mode::Coordinated,3000),
   (xp,Mode::Reserves,600),(xp,Mode::Broad,800),(energy,Mode::Reserves,200),(win,Mode::Reserves,3000)] {
   entries.push_front(entry);retain_recent_contexts(&mut entries,|e|e.0);
  }
  assert!(entries.iter().any(|e|e.0==b && e.1==Mode::Reserves));
  assert_eq!(entries.iter().filter(|e|e.0==b).map(|e|e.2).max(),Some(3000));assert_eq!(entries.len(),7);
  // Returning to a cached mode touches its entire context. A fifth private
  // context then evicts all modes of the least recently touched context.
  let at=entries.iter().position(|e|e.0==b && e.1==Mode::Reserves).unwrap();let entry=entries.remove(at).unwrap();entries.push_front(entry);
  entries.push_front(([5;32],Mode::Reserves,500));retain_recent_contexts(&mut entries,|e|e.0);
  assert!(!entries.iter().any(|e|e.0==xp));assert_eq!(entries.iter().filter(|e|e.0==b).count(),3);
  assert_eq!(entries.iter().map(|e|e.0).collect::<std::collections::BTreeSet<_>>().len(),CACHED_CONTEXTS);
 }
 #[test]
 fn cache_identity_separates_rolls_priorities_and_preparation_modes() {
  let mut s:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
  let key=context(&s,Priority::Balanced,true,false).unwrap();
  assert_ne!(key,context(&s,Priority::Win,true,false).unwrap());assert_ne!(key,context(&s,Priority::Balanced,true,true).unwrap());
  assert_ne!(key,context(&s,Priority::Balanced,false,false).unwrap());
  let mut private=s.clone();let p=private.contact_context.players.values_mut().next().unwrap();p.pressing_cache_known=!p.pressing_cache_known;
  assert_eq!(serde_json::to_vec(&s).unwrap(),serde_json::to_vec(&private).unwrap());
  assert_ne!(key,context(&private,Priority::Balanced,true,false).unwrap());
  s.draw_snapshot.generator.words[0]^=1;assert_ne!(key,context(&s,Priority::Balanced,true,false).unwrap());
 }
}
