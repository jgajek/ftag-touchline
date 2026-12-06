//! Isolated complete Follow execution with private input/final-state controls.
use ftag_editor::{simulation::{State,Rules,Objectives},simulation_adversarial::Strategy,match_policy::Policy,match_checkpoint};
use serde::{Deserialize,Serialize};
use std::io::{self,Read};
#[derive(Deserialize)]
struct Input {state:State,strategy:Strategy,requested:Objectives,#[serde(default)] rules:Rules,#[serde(default="yes")] review_enabled:bool}
fn yes()->bool{true}
#[derive(Serialize)]
struct Output {evaluation:ftag_editor::follow_simulation::Evaluation,source_digest:String,deployed_digest:String,
 final_digest:String,source_unchanged:bool,opposing_occupancy_enabled:bool,retained_prefix_exact:Option<bool>}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let mut v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let source_digest=match_checkpoint::state_digest(&v.state)?;
 let deployed=ftag_editor::simulation_search::deploy(&v.state,&v.strategy)?;
 let deployed_digest=match_checkpoint::state_digest(&deployed)?;v.strategy.configure_rules(&mut v.rules);
 let plan=Policy{label:v.strategy.label.clone(),policy:v.strategy.policy.clone(),objectives:v.strategy.objectives,management:v.strategy.management};
 let evaluation=ftag_editor::follow_simulation::run(&deployed,&v.rules,&plan,v.requested,v.review_enabled)?;
 let retained_prefix_exact=if evaluation.game.complete && evaluation.game.failure.is_none() && v.review_enabled {
  let resumed=ftag_editor::follow_simulation::prepare_to_review(&deployed,&v.rules,&plan,v.requested)?.review(v.requested)?.evaluation;
  if match_checkpoint::state_digest(&evaluation.game.state)?!=match_checkpoint::state_digest(&resumed.game.state)?
   || serde_json::to_value((&evaluation.game.events,&evaluation.game.metrics,evaluation.utility)).unwrap()
    !=serde_json::to_value((&resumed.game.events,&resumed.game.metrics,resumed.utility)).unwrap() {return Err("Occupancy retained-prefix replay differs".into());}
  Some(true)
 }else{None};
 if source_digest!=match_checkpoint::state_digest(&v.state)? || deployed_digest!=match_checkpoint::state_digest(&deployed)? {return Err("Occupancy evaluation mutated its private input".into());}
 let final_digest=match_checkpoint::state_digest(&evaluation.game.state)?;
 println!("{}",serde_json::to_string(&Output{evaluation,source_digest,deployed_digest,final_digest,source_unchanged:true,
  opposing_occupancy_enabled:cfg!(feature="native-opposing-occupancy"),retained_prefix_exact}).map_err(|e|e.to_string())?);Ok(())
}
