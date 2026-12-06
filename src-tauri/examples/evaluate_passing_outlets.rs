//! Read-only delivery diagnostics on deployed preparation strategies.
use ftag_editor::{simulation::State,simulation_adversarial::Strategy,simulation_search,
 formation_progression,formation_matchup,match_checkpoint};
use serde::{Serialize,Deserialize};
use std::io::{self,Read};
#[derive(Deserialize)]
struct Input {state:State,strategies:Vec<Strategy>,#[serde(default="one")] repetitions:usize}
fn one()->usize{1}
#[derive(Serialize)]
struct Row {strategy:Strategy,geometric:formation_progression::Network,delivery:formation_progression::DeliveryNetwork,
 initial_deployed_digest:String,source_unchanged:bool,elapsed_us:u128}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if v.strategies.len()>32 || !(1..=100).contains(&v.repetitions) {return Err("Diagnostic work limit exceeded".into());}
 let original=match_checkpoint::state_digest(&v.state)?;let mut rows=vec![];
 for strategy in v.strategies {
  let deployed=simulation_search::deploy(&v.state,&strategy)?;let initial_deployed_digest=match_checkpoint::state_digest(&deployed)?;
  let assessment=formation_matchup::assess(&deployed)?;
  let geometric=formation_progression::analyse(&deployed,&assessment.ordinary_shots)?;
  let started=std::time::Instant::now();let delivery=formation_progression::analyse_delivery(&deployed,&assessment.ordinary_shots)?;
  let mut elapsed_us=started.elapsed().as_micros();
  for _ in 1..v.repetitions {
   let started=std::time::Instant::now();
   let repeat=formation_progression::analyse_delivery(&deployed,&assessment.ordinary_shots)?;
   elapsed_us+=started.elapsed().as_micros();
   if serde_json::to_value(&repeat).unwrap()!=serde_json::to_value(&delivery).unwrap() {return Err("Delivery model is not repeatable".into());}
  }
  let source_unchanged=initial_deployed_digest==match_checkpoint::state_digest(&deployed)? && original==match_checkpoint::state_digest(&v.state)?;
  if !source_unchanged {return Err("Passing diagnostic changed private state or streams".into());}
  rows.push(Row{strategy,geometric,delivery,initial_deployed_digest,source_unchanged,elapsed_us});
 }
 println!("{}",serde_json::to_string(&rows).map_err(|e|e.to_string())?);Ok(())
}
