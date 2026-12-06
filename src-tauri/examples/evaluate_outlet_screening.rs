//! Compare research outlet-preserving screens with the unchanged product model.
use ftag_editor::{simulation::State,simulation_adversarial::Strategy,formation_counterplay,match_checkpoint};
use serde::Deserialize;
use std::io::{self,Read};
#[derive(Deserialize)]
struct Input {state:State,strategy:Strategy,#[serde(default)] prefer:bool}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let before=match_checkpoint::state_digest(&v.state)?;
 let start=std::time::Instant::now();let previous=formation_counterplay::propose(&v.state,&v.strategy,2)?;let old_us=start.elapsed().as_micros();
 let start=std::time::Instant::now();let revised=if v.prefer {formation_counterplay::propose_ordering_outlets(&v.state,&v.strategy,2)?}
  else {formation_counterplay::propose_preserving_outlets(&v.state,&v.strategy,2)?};let revised_us=start.elapsed().as_micros();
 if before!=match_checkpoint::state_digest(&v.state)? {return Err("Outlet screening mutated private state".into());}
 println!("{}",serde_json::json!({"previous":previous,"revised":revised,"old_us":old_us,"revised_us":revised_us,"source_unchanged":true}));Ok(())
}
