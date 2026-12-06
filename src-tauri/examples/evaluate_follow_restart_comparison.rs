//! Exact private-state restart policy comparison from an immutable kickoff.
use ftag_editor::{simulation::{State,Rules,Objectives},simulation_adversarial::Strategy,
 simulation_search,follow_search::{self,Evaluator,ResultSet},match_checkpoint};
use serde::Deserialize;use std::io::{self,Read};
#[derive(Deserialize)]struct Input {state:State,strategy:Strategy,requested:Objectives,budget:usize}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
 let before=match_checkpoint::state_digest(&i.state)?;let mut evaluator=Evaluator::default();let mut used=0;let rules=Rules::default();
 let parent=evaluator.evaluate(std::slice::from_ref(&i.state),i.strategy,0,&rules,&i.requested,&mut used,i.budget)?;
 if !parent.complete {return Err("Restart comparison requires a completed parent".into());}
 let utility=parent.worst_utility.unwrap();
 let search=simulation_search::Search{scenario_count:1,scoring_objectives:i.requested,settings:simulation_search::Options{match_budget:i.budget,..Default::default()},evaluations:vec![parent],selected:Some(0),pareto_front:vec![0],generations:vec![vec![0]],matches:used,duplicate_candidates:0,reused_matches:0,stop:"Declared parent".into(),elapsed_ms:0};
 let mut result=ResultSet{search,work:evaluator.work.clone(),formation:None,manager_changes:None};
 let review=follow_search::compare_restart_changes(std::slice::from_ref(&i.state),&mut result,&rules,&i.requested,i.budget,&mut evaluator)?;
 let selected=&result.search.evaluations[result.search.selected.ok_or("No selected restart plan")?];
 if selected.worst_utility.unwrap()<utility || result.search.matches>i.budget {return Err("Restart comparison lost the parent or exceeded budget".into());}
 // Independently replay every completed alternative and the parent through
 // a fresh evaluator. No cached unknown result is used as proof of safety.
 let mut independent=0;
 for expected in result.search.evaluations.iter().filter(|e|e.complete) {
  let mut fresh=Evaluator::default();let mut used=0;let actual=fresh.evaluate(std::slice::from_ref(&i.state),expected.strategy.clone(),expected.generation,&rules,&i.requested,&mut used,5)?;
  let wire=|e:&simulation_search::Evaluation|{let mut v=serde_json::to_value(e).unwrap();for o in v["outcomes"].as_array_mut().unwrap(){o.as_object_mut().unwrap().remove("elapsed_ms");}v};
  if wire(&actual)!=wire(expected) {return Err("Independent restart plan replay differs".into());}independent+=1;
 }
 if before!=match_checkpoint::state_digest(&i.state)? {return Err("Restart comparison mutated kickoff".into());}
 println!("{}",serde_json::to_string(&serde_json::json!({"result":result,"restart_review":review,"independent_checks":independent,"source_unchanged":true})).map_err(|e|e.to_string())?);Ok(())
}
