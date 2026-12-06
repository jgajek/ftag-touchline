//! Whole-match counterfactuals at one immutable human checkpoint; native AI
//! and normal Follow decisions resume after the declared single operation.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives,FirstDecision},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,preparation_advice,
 follow_simulation::{self,ForcedDecision},match_checkpoint,match_policy::Policy};
use serde::{Deserialize,Serialize};use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Trial {name:String,choice:FirstDecision}
#[derive(Deserialize)]struct Input {source:Source,strategy:Strategy,requested:Objectives,event_index:usize,before_digest:String,
 expected_score:[f32;2],expected_utility:f64,expected_final_digest:String,expected_prefix:serde_json::Value,trials:Vec<Trial>}
#[derive(Serialize)]struct Row {name:String,complete:bool,utility:Option<f64>,score:[f32;2],metrics:[ftag_editor::simulation_metrics::TeamMetrics;2],
 failure:Option<ftag_editor::simulation_failure::Failure>,forecasts:usize,final_digest:String,events:Vec<ftag_editor::simulation::Event>}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
 if i.trials.is_empty() || i.trials.len()>4 {return Err("Declare one to four fixed single-decision trials".into());}
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let source=Session::open(i.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&source,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let frozen=match_checkpoint::state_digest(&initial)?;
 let state=simulation_search::deploy(&initial,&i.strategy)?;let mut rules=Rules::default();i.strategy.configure_rules(&mut rules);
 let policy=Policy{label:i.strategy.label.clone(),policy:i.strategy.policy.clone(),objectives:i.strategy.objectives,management:i.strategy.management};
 let control=follow_simulation::run(&state,&rules,&policy,i.requested,true)?;
 if !control.game.complete || control.utility!=Some(i.expected_utility) || control.game.score!=i.expected_score
  || match_checkpoint::state_digest(&control.game.state)?!=i.expected_final_digest {return Err("Unmodified full Follow control differs from its independent audit".into());}
 let expected=serde_json::from_slice::<serde_json::Value>(&serde_json::to_vec(&control.game.events[..i.event_index]).unwrap()).unwrap();
 if expected!=i.expected_prefix {return Err("Original full Follow prefix differs".into());}
 let mut rows=vec![];
 for trial in i.trials {
  let forced=ForcedDecision{event_index:i.event_index,before_digest:i.before_digest.clone(),choice:trial.choice};
  let outcome=follow_simulation::run_with_forced_decision(&state,&rules,&policy,i.requested,true,&forced)?;
  let game=outcome.game;
  let prefix=serde_json::from_slice::<serde_json::Value>(&serde_json::to_vec(&game.events[..i.event_index]).unwrap()).unwrap();
  if prefix!=i.expected_prefix {return Err("Forced trial changed its original native prefix".into());}
  rows.push(Row{name:trial.name,complete:game.complete && game.failure.is_none(),utility:outcome.utility,score:game.score,
   metrics:game.metrics,failure:game.failure,forecasts:game.replays,final_digest:match_checkpoint::state_digest(&game.state)?,events:game.events});
 }
 if frozen!=match_checkpoint::state_digest(&initial)? || bytes!=source.save.bytes || bytes!=std::fs::read(&i.source.path).map_err(|e|e.to_string())? {return Err("Intervention study mutated source".into());}
 println!("{}",serde_json::to_string(&serde_json::json!({"control_score":control.game.score,"control_utility":control.utility,"control_forecasts":control.game.replays,
  "control_private_final_matches":true,"prefix_matches":true,"source_unchanged":true,"trials":rows})).map_err(|e|e.to_string())?);Ok(())
}
