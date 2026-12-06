//! Source-bound one-decision probe from a lossless private checkpoint.
use ftag_editor::{match_checkpoint::{self,Checkpoint},simulation::{self,Rules},simulation_adversarial::Strategy,match_policy::Policy};
use serde::Deserialize;use std::io::{self,Read};
#[derive(Deserialize)]struct Input {checkpoint:Checkpoint,strategy:Strategy,expected_before:String}
fn main()->Result<(),String>{
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    let initial=i.checkpoint.restore()?;let plan=Policy{label:i.strategy.label.clone(),policy:i.strategy.policy.clone(),objectives:i.strategy.objectives,management:i.strategy.management};
    let state=i.checkpoint.restore_for(&initial,&plan)?;let before=match_checkpoint::state_digest(&state)?;
    if before!=i.expected_before{return Err("Private checkpoint differs".into());}
    let mut rules=Rules::default();i.strategy.configure_rules(&mut rules);rules.max_decisions=1;
    let out=simulation::run(&state,&rules)?;
    if out.failure.is_some() ||out.events.len()!=1{return Err(format!("One-decision probe failed: {}",out.stop));}
    if match_checkpoint::state_digest(&state)?!=before{return Err("Probe changed its source".into());}
    println!("{}",serde_json::json!({"before_digest":before,"after_digest":match_checkpoint::state_digest(&out.state)?,
        "event":out.events[0],"forecasts":out.replays,"source_unchanged":true}));Ok(())
}
