//! Exercise actual product Follow modes from a declared source-save fixture.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,preparation_advice,preparation_follow::{self,Mode},
 follow_search::Evaluator,match_checkpoint,turn_search::Priority};
use serde::{Deserialize,Serialize};use std::{path::PathBuf,io::{self,Read},collections::BTreeSet};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input {source:Source,#[serde(default)]priority:Priority,modes:Vec<Mode>}
#[derive(Serialize)]struct Output {initial_digest:String,advice:Vec<preparation_advice::Advice>,independent_checks:usize,
 warm_exact:bool,monotonic:bool,source_unchanged:bool,late_kickoff_rejected:bool}
fn normalized(a:&preparation_advice::Advice)->serde_json::Value {
 let mut v=serde_json::to_value(a).unwrap();let object=v.as_object_mut().unwrap();object.remove("elapsed_ms");object.remove("cache_hit");
 v["follow"].as_object_mut().unwrap().remove("work");v
}
fn strategy_key(s:&ftag_editor::simulation_adversarial::Strategy,weights:&Objectives)->Vec<u8> {
 let mut v=serde_json::to_value(s).unwrap();v.as_object_mut().unwrap().remove("label");serde_json::to_vec(&(v,weights)).unwrap()
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if input.modes.is_empty() || input.modes.len()>5 {return Err("Declare one to five product refinement calls".into());}
 let bytes=std::fs::read(&input.source.path).map_err(|e|e.to_string())?;let session=Session::open(input.source.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,input.source.teams,input.source.seeds,
  save::Preparation::Saved,&input.source.context,None,input.source.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let initial_digest=match_checkpoint::state_digest(&state)?;
 let mut advice=vec![];let mut prior=f64::NEG_INFINITY;let mut checked=BTreeSet::new();let mut independent_checks=0;
 for mode in input.modes {
  let a=preparation_follow::advise(&state,input.priority,true,false,mode)?;
  let review=a.follow.as_ref().ok_or("Missing product Follow review")?;
  if !review.scored || a.selected.utility<prior {return Err("Product Follow comparison lost a proven incumbent or remained unscored".into());}
  prior=a.selected.utility;let budget=if mode==Mode::Reserves {15}else{30};
  if review.attempts>budget {return Err("Product refinement exceeded its existing attempt budget".into());}
  if let Some(manager)=&review.manager_changes {
   #[cfg(feature="possession-exit-review")]
   let tactic=review.possession_exit.as_ref().map_or(0,|r|r.extra_attempts);
   #[cfg(not(feature="possession-exit-review"))]
   let tactic=0;
   if manager.budget!=budget || manager.used_before+manager.extra_attempts+tactic!=review.attempts || manager.trials.len()>3 {return Err("Product manager work accounting differs from Follow attempts".into());}
   for t in &manager.trials {
    if !t.complete && (t.selected || t.utility.is_some()) {return Err("Unknown product manager alternative was scored or selected".into());}
    if t.selected && strategy_key(&t.strategy,&a.scoring_objectives)!=strategy_key(&a.selected.strategy,&a.scoring_objectives) {return Err("Stale selected manager trial in product advice".into());}
   }
  }
  let warm=preparation_follow::advise(&state,input.priority,true,false,mode)?;
  if !warm.cache_hit || normalized(&a)!=normalized(&warm) {return Err("Warm product Follow advice differs from its preceding result".into());}
  for plan in std::iter::once(&a.selected).chain(a.baseline.iter()) {
   if !checked.insert(strategy_key(&plan.strategy,&a.scoring_objectives)) {continue;}
   let mut fresh=Evaluator::default();let mut used=0;
   let e=fresh.evaluate(std::slice::from_ref(&state),plan.strategy.clone(),0,&Rules::default(),&a.scoring_objectives,&mut used,5)?;
   let o=e.outcomes.first().ok_or("Independent product Follow replay omitted its outcome")?;
   if !e.complete || e.worst_utility!=Some(plan.utility) || o.score!=plan.score || o.replays!=plan.replays
    || serde_json::to_vec(&o.metrics).unwrap()!=serde_json::to_vec(&plan.metrics).unwrap()
    || serde_json::to_vec(&o.cup_result).unwrap()!=serde_json::to_vec(&plan.cup_result).unwrap() {return Err("Product Follow plan differs from independent full-match replay".into());}
   independent_checks+=1;
  }
  advice.push(a);
 }
 let source_unchanged=initial_digest==match_checkpoint::state_digest(&state)? && session.save.bytes==bytes
  && std::fs::read(&input.source.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Product Follow refinement changed its source".into());}
 let mut late=state;late.contact_context.game.duration=1.;
 let late_kickoff_rejected=preparation_follow::advise(&late,input.priority,true,false,Mode::Reserves).is_err();
 if !late_kickoff_rejected {return Err("A cached product plan accepted a changed kickoff".into());}
 println!("{}",serde_json::to_string(&Output{initial_digest,advice,independent_checks,warm_exact:true,
  monotonic:true,source_unchanged,late_kickoff_rejected}).map_err(|e|e.to_string())?);Ok(())
}
