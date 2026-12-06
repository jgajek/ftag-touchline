//! Source-bound final Follow comparison, with independent complete-plan replays.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,preparation_advice,simulation_search::{self,Search},
 simulation_adversarial::Strategy,match_checkpoint,follow_search::{self,Evaluator,ResultSet}};
use serde::{Deserialize,Serialize};use std::{path::PathBuf,io::{self,Read},collections::BTreeSet};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Plan {strategy:Strategy,expected_deployed:Option<String>}
#[derive(Deserialize)]struct Input {source:Source,plans:Vec<Plan>,requested:Objectives,budget:usize}
#[derive(Serialize)]struct Output {initial_digest:String,result:ResultSet,independent_checks:usize,source_unchanged:bool}
fn normalized(e:&simulation_search::Evaluation)->serde_json::Value {
 let mut v=serde_json::to_value(e).unwrap();v.as_object_mut().unwrap().remove("generation");
 for o in v["outcomes"].as_array_mut().unwrap() {o.as_object_mut().unwrap().remove("elapsed_ms");}
 v
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if input.plans.is_empty() || input.plans.len()>3 || input.budget>30 {return Err("Declare one to three parents within thirty Follow attempts".into());}
 let bytes=std::fs::read(&input.source.path).map_err(|e|e.to_string())?;let session=Session::open(input.source.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,input.source.teams,input.source.seeds,
  save::Preparation::Saved,&input.source.context,None,input.source.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let initial_digest=match_checkpoint::state_digest(&state)?;
 let mut evaluator=Evaluator::default();let mut matches=0;let mut evaluations=vec![];let rules=Rules::default();
 for p in input.plans {
  let deployed=simulation_search::deploy(&state,&p.strategy)?;
  if p.expected_deployed.is_some_and(|h|match_checkpoint::state_digest(&deployed).unwrap()!=h) {return Err("Parent deployment differs from its frozen private state".into());}
  let e=evaluator.evaluate(std::slice::from_ref(&state),p.strategy,0,&rules,&input.requested,&mut matches,input.budget)?;
  if !e.complete {return Err("A declared control is not a completed Follow match".into());}evaluations.push(e);
 }
 let selected=(0..evaluations.len()).max_by(|&a,&b|evaluations[a].worst_utility.unwrap().total_cmp(&evaluations[b].worst_utility.unwrap())
  .then_with(||evaluations[a].mean_utility.unwrap().total_cmp(&evaluations[b].mean_utility.unwrap()))
  .then_with(||evaluations[b].outcomes.iter().map(|o|o.replays).sum::<usize>().cmp(&evaluations[a].outcomes.iter().map(|o|o.replays).sum::<usize>()))
  .then_with(||b.cmp(&a)));
 let original_best=evaluations[selected.unwrap()].worst_utility.unwrap();
 let count=evaluations.len();
 let search=Search{scenario_count:1,scoring_objectives:input.requested,settings:simulation_search::Options{generations:1,candidates_per_generation:3,elites:1,match_budget:input.budget},
  evaluations,selected,pareto_front:vec![],generations:vec![(0..count).collect()],matches,duplicate_candidates:0,reused_matches:0,stop:"Declared controls".into(),elapsed_ms:0};
 let mut result=ResultSet{search,work:evaluator.work.clone(),formation:None,manager_changes:None};
 follow_search::compare_manager_changes(std::slice::from_ref(&state),&mut result,&rules,&input.requested,input.budget,&mut evaluator)?;
 if result.search.matches>input.budget || result.search.evaluations[result.search.selected.unwrap()].worst_utility.unwrap()<original_best {return Err("Manager review exceeded the budget or discarded its winning incumbent".into());}
 let mut indices=vec![result.search.selected.unwrap()];
 if let Some(review)=&result.manager_changes {indices.extend(review.trials.iter().filter_map(|t|t.evaluation_index).filter(|&i|result.search.evaluations[i].complete));}
 let mut seen=BTreeSet::new();let mut independent_checks=0;
 for index in indices {
  let expected=&result.search.evaluations[index];
  let mut key=serde_json::to_value(&expected.strategy).unwrap();key.as_object_mut().unwrap().remove("label");
  if !seen.insert(serde_json::to_vec(&key).unwrap()) {continue;}
  let mut fresh=Evaluator::default();let mut used=0;
  let actual=fresh.evaluate(std::slice::from_ref(&state),expected.strategy.clone(),expected.generation,&rules,&input.requested,&mut used,5)?;
  if normalized(&actual)!=normalized(expected) {return Err("Final Follow plan differs from independent replay".into());}independent_checks+=1;
 }
 let source_unchanged=initial_digest==match_checkpoint::state_digest(&state)? && session.save.bytes==bytes && std::fs::read(&input.source.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Follow manager comparison changed its source".into());}
 println!("{}",serde_json::to_string(&Output{initial_digest,result,independent_checks,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
