//! Source-backed declared-plan comparisons, with private full/retained parity.
//! Unknown continuations remain unscored; this helper never modifies a save.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,
 preparation_advice,follow_simulation,match_policy::Policy,match_checkpoint};
use serde::{Deserialize,Serialize};use std::{path::PathBuf,io::{self,Read}};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Plan {label:String,strategy:Strategy,#[serde(default)] expected_deployed:Option<String>,#[serde(default)] expected_final:Option<String>}
#[derive(Deserialize)]struct Input {source:Source,plans:Vec<Plan>,requested:Objectives}
#[derive(Serialize)]struct Trial {label:String,strategy:Strategy,deployed_digest:Option<String>,final_digest:Option<String>,
 evaluation:Option<follow_simulation::Evaluation>,policy_opportunity:Option<bool>,reserve_opportunity:Option<bool>,full_retained_exact:bool,error:Option<String>,elapsed_ms:u64}
#[derive(Serialize)]struct Output {initial_digest:String,trials:Vec<Trial>,source_unchanged:bool}
fn run(initial:&State,p:Plan,weights:Objectives)->Result<Trial,String> {
 let start=std::time::Instant::now();let mut deployed_digest=None;
 let result=(||->Result<_,String>{
  let deployed=simulation_search::deploy(initial,&p.strategy)?;let before=match_checkpoint::state_digest(&deployed)?;
  if p.expected_deployed.as_ref().is_some_and(|h|*h!=before) {return Err("VALIDATION: deployed private state changed".into());}
  deployed_digest=Some(before.clone());
  let mut rules=Rules::default();p.strategy.configure_rules(&mut rules);
  let policy=Policy{label:p.strategy.label.clone(),policy:p.strategy.policy.clone(),objectives:p.strategy.objectives,management:p.strategy.management};
  #[cfg(feature="manager-duty-research")]
  eprintln!("{}",serde_json::json!({"duty_trial":p.label,"phase":"full"}));
  let full=follow_simulation::run(&deployed,&rules,&policy,weights,true)?;
  let final_digest=match_checkpoint::state_digest(&full.game.state)?;
  if p.expected_final.as_ref().is_some_and(|h|*h!=final_digest) {return Err("VALIDATION: completed private golden changed".into());}
  let exact=if full.game.complete && full.game.failure.is_none() {
   #[cfg(feature="manager-duty-research")]
   eprintln!("{}",serde_json::json!({"duty_trial":p.label,"phase":"retained"}));
   let retained=follow_simulation::prepare_to_review(&deployed,&rules,&policy,weights)?.review(weights)?.evaluation;
   let metadata=|e:&follow_simulation::Evaluation|serde_json::to_vec(&(&e.game.events,
    e.game.events.iter().map(|x|(&x.step.native_logic,x.step.saved_shots)).collect::<Vec<_>>(),
    &e.game.metrics,e.game.score,&e.game.cup_result,e.utility,e.game.replays)).map_err(|e|e.to_string());
   if final_digest!=match_checkpoint::state_digest(&retained.game.state)? || metadata(&full)?!=metadata(&retained)?
    || full.game.manager_policy_opportunity()!=retained.game.manager_policy_opportunity()
    || full.game.reserve_quality_opportunity()!=retained.game.reserve_quality_opportunity() {
    return Err("VALIDATION: independent full/retained private outcome differs".into());
   }true
  }else{if full.utility.is_some(){return Err("VALIDATION: incomplete outcome was scored".into());}false};
  if before!=match_checkpoint::state_digest(&deployed)? {return Err("VALIDATION: replay changed deployed input".into());}
  Ok((full,final_digest,exact))
 })();
 let (evaluation,final_digest,full_retained_exact,error)=match result {
  Ok((e,h,x))=>(Some(e),Some(h),x,None),
  Err(error) if error.starts_with("VALIDATION:")=>return Err(error),
  Err(error)=>(None,None,false,Some(error)),
 };
 let policy_opportunity=evaluation.as_ref().map(|e|e.game.manager_policy_opportunity());
 let reserve_opportunity=evaluation.as_ref().map(|e|e.game.reserve_quality_opportunity());
 Ok(Trial{label:p.label,strategy:p.strategy,deployed_digest,final_digest,evaluation,policy_opportunity,reserve_opportunity,full_retained_exact,error,elapsed_ms:start.elapsed().as_millis() as u64})
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if input.plans.is_empty() || input.plans.len()>8 {return Err("Declare one to eight plans".into());}
 input.requested.validate()?;
 let bytes=std::fs::read(&input.source.path).map_err(|e|e.to_string())?;let session=Session::open(input.source.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,input.source.teams,input.source.seeds,save::Preparation::Saved,&input.source.context,None,input.source.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let initial_digest=match_checkpoint::state_digest(&state)?;
 let trials=input.plans.into_iter().map(|p|run(&state,p,input.requested)).collect::<Result<Vec<_>,_>>()?;
 let source_unchanged=initial_digest==match_checkpoint::state_digest(&state)? && session.save.bytes==bytes && std::fs::read(&input.source.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("VALIDATION: source save or private initial state changed".into());}
 println!("{}",serde_json::to_string(&Output{initial_digest,trials,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
