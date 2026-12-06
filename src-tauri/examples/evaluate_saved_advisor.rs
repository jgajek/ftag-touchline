//! Source-backed product preparation check, without editing saves or live play.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,preparation_advice,simulation_search,match_checkpoint,turn_search::Priority};
use serde::{Deserialize,Serialize};use std::{path::PathBuf,io::{self,Read}};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input {source:Source,#[serde(default)] priority:Priority,#[serde(default)] health:bool}
#[derive(Serialize)]struct Checked {label:String,complete:bool,score:Option<[f32;2]>,utility:Option<f64>,matches:usize}
#[derive(Serialize)]struct Output {initial_digest:String,advice:preparation_advice::Advice,warm_cache_exact:bool,
 independent:Vec<Checked>,source_unchanged:bool}
fn evaluate(state:&ftag_editor::simulation::State,strategy:&ftag_editor::simulation_adversarial::Strategy,weights:&Objectives)->Result<(simulation_search::Evaluation,usize),String> {
 let result=simulation_search::optimize(std::slice::from_ref(state),strategy,&Rules::default(),*weights,
  &simulation_search::Options{generations:1,candidates_per_generation:1,elites:1,match_budget:1})?;
 let matches=result.matches;
 let evaluation=result.evaluations.into_iter().next().ok_or("Independent single-plan search omitted its seed")?;
 Ok((evaluation,matches))
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&input.source.path).map_err(|e|e.to_string())?;
 let session=Session::open(input.source.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,input.source.teams,input.source.seeds,
  save::Preparation::Saved,&input.source.context,None,input.source.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let initial_digest=match_checkpoint::state_digest(&state)?;
 let advise=||if input.health {preparation_advice::advise_with_health_candidate(&state,input.priority)}else{preparation_advice::advise(&state,input.priority)};
 let advice=advise()?;let warm=advise()?;
 let normalized=|a:&preparation_advice::Advice|->Result<serde_json::Value,String>{
  let mut v=serde_json::to_value(a).map_err(|e|e.to_string())?;let object=v.as_object_mut().unwrap();
  object.remove("elapsed_ms");object.remove("cache_hit");Ok(v)
 };
 if advice.cache_hit || !warm.cache_hit || normalized(&advice)?!=normalized(&warm)? {return Err("Product warm advice differs from cold advice".into());}
 let mut independent=vec![];
 for plan in std::iter::once(&advice.selected).chain(advice.baseline.iter()) {
  let (actual,matches)=evaluate(&state,&plan.strategy,&advice.scoring_objectives)?;
  let o=actual.outcomes.first().ok_or("Independent match omitted an outcome")?;
  if !actual.complete || actual.worst_utility!=Some(plan.utility) || o.score!=plan.score
   || serde_json::to_vec(&o.metrics).unwrap()!=serde_json::to_vec(&plan.metrics).unwrap()
   || serde_json::to_vec(&o.cup_result).unwrap()!=serde_json::to_vec(&plan.cup_result).unwrap() {
   return Err("Product plan differs from its independently replayed native match".into());
  }
  independent.push(Checked{label:plan.strategy.label.clone(),complete:true,score:Some(o.score),utility:actual.worst_utility,matches});
 }
 if let Some(review)=&advice.manager_changes {
  if review.trials.len()>ftag_editor::preparation_manager_changes::MAX_TRIALS || review.extra_matches>ftag_editor::preparation_manager_changes::MAX_TRIALS {
   return Err("Manager comparison exceeded its three-match bound".into());
  }
  for trial in &review.trials {
   let (actual,matches)=evaluate(&state,&trial.strategy,&advice.scoring_objectives)?;
   if actual.complete!=trial.complete || actual.worst_utility!=trial.utility {return Err("Manager trial differs from independent match".into());}
   if !actual.complete && trial.selected {return Err("Incomplete manager trial selected".into());}
   independent.push(Checked{label:trial.strategy.label.clone(),complete:actual.complete,
    score:actual.outcomes.first().map(|o|o.score),utility:actual.worst_utility,matches});
  }
 }
 let source_unchanged=initial_digest==match_checkpoint::state_digest(&state)? && session.save.bytes==bytes
  && std::fs::read(&input.source.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Product preparation mutated its source".into());}
 println!("{}",serde_json::to_string(&Output{initial_digest,advice,warm_cache_exact:true,independent,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
