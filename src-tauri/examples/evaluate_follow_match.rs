use ftag_editor::{simulation::{State,Rules,Objectives},simulation_adversarial::Strategy,match_policy::Policy};
use std::io::{self,Read};
fn main()->Result<(),String>{
 let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
 let v:serde_json::Value=serde_json::from_str(input.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let initial:State=serde_json::from_value(v["state"].clone()).map_err(|e|e.to_string())?;
 let strategy:Strategy=serde_json::from_value(v["strategy"].clone()).map_err(|e|e.to_string())?;
 let state=ftag_editor::simulation_search::deploy(&initial,&strategy)?;
 let mut rules:Rules=v.get("rules").map(|v|serde_json::from_value(v.clone())).transpose().map_err(|e|e.to_string())?.unwrap_or_default();strategy.configure_rules(&mut rules);
 let plan=Policy{label:strategy.label.clone(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
 let requested:Objectives=serde_json::from_value(v["requested"].clone()).map_err(|e|e.to_string())?;
 let review=v.get("review_enabled").and_then(|v|v.as_bool()).unwrap_or(true);
 let profile=std::env::args().any(|a|a=="--search-profile");
 #[cfg(not(feature="search-profile"))]
 if profile {return Err("Build with --features search-profile for diagnostic timings".into());}
 #[cfg(feature="search-profile")]
 if profile {ftag_editor::search_profile::reset();}
 let result=ftag_editor::follow_simulation::run(&state,&rules,&plan,requested,review)?;
 if std::env::args().any(|a|a=="--verify-retained") && result.game.complete && result.game.failure.is_none() {
  eprintln!("{}",serde_json::json!({"duty_phase":"retained"}));
  let retained=ftag_editor::follow_simulation::prepare_to_review(&state,&rules,&plan,requested)?.review(requested)?.evaluation;
  let metadata=|e:&ftag_editor::follow_simulation::Evaluation|serde_json::to_vec(&(&e.game.events,
    e.game.events.iter().map(|x|(&x.step.native_logic,x.step.saved_shots)).collect::<Vec<_>>(),
    &e.game.metrics,e.game.score,&e.game.cup_result,e.utility,e.game.replays)).map_err(|e|e.to_string());
  if ftag_editor::match_checkpoint::state_digest(&result.game.state)?!=ftag_editor::match_checkpoint::state_digest(&retained.game.state)?
      || metadata(&result)?!=metadata(&retained)? {return Err("Independent full/retained match differs".into());}
  eprintln!("{}",serde_json::json!({"retained_verified":true}));
 }
 if std::env::args().any(|a|a=="--execution-digest") {
  eprintln!("{}",serde_json::json!({"final_state_digest":ftag_editor::match_checkpoint::state_digest(&result.game.state)?}));
 }
 #[cfg(feature="search-profile")]
 if profile {eprintln!("{}",ftag_editor::search_profile::snapshot());}
 println!("{}",serde_json::to_string(&result).map_err(|e|e.to_string())?);Ok(())
}
