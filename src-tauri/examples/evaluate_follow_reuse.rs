use ftag_editor::{simulation::{Rules,State,Objectives},simulation_adversarial::Strategy,match_policy::Policy,follow_simulation};
use std::io::{self,Read};
fn equal(a:&follow_simulation::Evaluation,b:&follow_simulation::Evaluation)->Result<(),String>{
 if ftag_editor::match_checkpoint::state_digest(&a.game.state)?!=ftag_editor::match_checkpoint::state_digest(&b.game.state)? {return Err("Retained prefix changed final execution state".into());}
 let events=|g:&ftag_editor::simulation::Report|serde_json::to_value((&g.events,g.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>())).unwrap();
 if events(&a.game)!=events(&b.game) || serde_json::to_value(&a.game.metrics).unwrap()!=serde_json::to_value(&b.game.metrics).unwrap()
    || serde_json::to_value(&a.game.failure).unwrap()!=serde_json::to_value(&b.game.failure).unwrap()
    || serde_json::to_value(&a.game.cup_result).unwrap()!=serde_json::to_value(&b.game.cup_result).unwrap()
    || a.game.complete!=b.game.complete || a.game.decisions!=b.game.decisions || a.utility!=b.utility || a.benefits!=b.benefits {
  return Err("Retained prefix changed events, completion, metrics or requested ranking".into());
 }Ok(())
}
#[derive(serde::Serialize)]
struct Output<'a> {control:&'a follow_simulation::Evaluation,review:follow_simulation::Reused,alternate:Option<follow_simulation::Reused>,independent_and_repeated_execution_exact:bool}
fn main()->Result<(),String>{
 let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
 let v:serde_json::Value=serde_json::from_str(input.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let initial:State=serde_json::from_value(v["state"].clone()).map_err(|e|e.to_string())?;
 let strategy:Strategy=serde_json::from_value(v["strategy"].clone()).map_err(|e|e.to_string())?;
 let state=ftag_editor::simulation_search::deploy(&initial,&strategy)?;let mut rules=Rules::default();strategy.configure_rules(&mut rules);
 let policy=Policy{label:strategy.label.clone(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
 let requested:Objectives=serde_json::from_value(v["requested"].clone()).map_err(|e|e.to_string())?;
 let prepared=follow_simulation::prepare(&state,&rules,&policy,requested)?;let reused=prepared.review(requested)?;
 let mut verified=false;
 if v["verify_independent"].as_bool().unwrap_or(false) {
  equal(prepared.control(),&follow_simulation::run(&state,&rules,&policy,requested,false)?)?;
  equal(&reused.evaluation,&follow_simulation::run(&state,&rules,&policy,requested,true)?)?;
  equal(&reused.evaluation,&prepared.review(requested)?.evaluation)?;verified=true;
 }
 let alternate=if let Some(value)=v.get("alternate_requested") {
  let weights:Objectives=serde_json::from_value(value.clone()).map_err(|e|e.to_string())?;
  let result=prepared.review(weights)?;
  if verified {equal(&result.evaluation,&follow_simulation::run(&state,&rules,&policy,weights,true)?)?;}
  Some(result)
 }else{None};
 println!("{}",serde_json::to_string(&Output{control:prepared.control(),review:reused,alternate,independent_and_repeated_execution_exact:verified}).map_err(|e|e.to_string())?);Ok(())
}
