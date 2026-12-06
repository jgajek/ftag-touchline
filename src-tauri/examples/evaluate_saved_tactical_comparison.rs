//! Compare a bounded possession tactic against a fully scored native Follow
//! parent. The optional force mode tests rejection of a known poor alternative.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,
 preparation_advice,follow_search::{self,Evaluator,ResultSet},match_checkpoint};
use serde::Deserialize;use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input {source:Source,strategy:Strategy,requested:Objectives,#[serde(default="budget")]budget:usize,#[serde(default)]force_candidate:bool}
fn budget()->usize {10}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let initial_digest=match_checkpoint::state_digest(&state)?;
 let mut evaluator=Evaluator::default();let mut used=0;
 let parent=evaluator.evaluate(std::slice::from_ref(&state),i.strategy.clone(),0,&Rules::default(),&i.requested,&mut used,i.budget)?;
 if !parent.complete {return Err("Declared parent must be completely evaluated".into());}
 let parent_utility=parent.worst_utility.unwrap();
 let search=simulation_search::Search{scenario_count:1,scoring_objectives:i.requested,settings:simulation_search::Options{match_budget:i.budget,..Default::default()},evaluations:vec![parent],selected:Some(0),pareto_front:vec![0],generations:vec![vec![0]],matches:used,duplicate_candidates:0,reused_matches:0,stop:"Declared parent".into(),elapsed_ms:0};
 let mut result=ResultSet{search,work:evaluator.work.clone(),formation:None,manager_changes:None};
 if i.force_candidate {
  let mut candidate=i.strategy;candidate.policy.possession_exit_review=true;
  let trial=evaluator.evaluate_remaining(std::slice::from_ref(&state),candidate,1,&Rules::default(),&i.requested,&mut result.search.matches,i.budget)?;
  let better=trial.complete && trial.worst_utility.is_some_and(|u|u>parent_utility);
  result.search.evaluations.push(trial);result.search.selected=Some(usize::from(better));
  result.work=evaluator.work.clone();
 }
 #[cfg(feature="possession-exit-review")]
 let report=if i.force_candidate {None}else{follow_search::compare_possession_exit(std::slice::from_ref(&state),&mut result,&Rules::default(),&i.requested,i.budget,&mut evaluator)?};
 #[cfg(not(feature="possession-exit-review"))]
 let report:Option<follow_search::ManagerReview>=None;
 let selected=result.search.selected.ok_or("No completed parent retained")?;
 if result.search.evaluations[selected].worst_utility.unwrap()<parent_utility || result.search.matches>i.budget {return Err("Tactic comparison lost its parent or exceeded budget".into());}
 if initial_digest!=match_checkpoint::state_digest(&state)? || bytes!=session.save.bytes || bytes!=std::fs::read(&i.source.path).map_err(|e|e.to_string())? {return Err("Tactic comparison modified source".into());}
 println!("{}",serde_json::to_string(&serde_json::json!({"result":result,"tactic_review":report,"source_unchanged":true,"initial_digest":initial_digest})).map_err(|e|e.to_string())?);Ok(())
}
