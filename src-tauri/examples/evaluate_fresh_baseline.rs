//! Equal-budget saved-XI Follow baseline for fresh virtual fixtures.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,match_policy::Policy,turn_search::{Options,Priority}};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool,requested:Objectives,expected_initial_digest:String}
#[derive(Serialize)]
struct Output {initial_digest:String,final_digest:String,policy:Options,result:ftag_editor::follow_simulation::Evaluation,source_unchanged:bool}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let session=Session::open(v.path.clone())?;let bytes=session.save.bytes.clone();let original=std::fs::read(&v.path).map_err(|e|e.to_string())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,v.teams,v.seeds,save::Preparation::Saved,&v.context,None,v.human_home)?;
 let initial_digest=ftag_editor::match_checkpoint::state_digest(&state)?;
 if initial_digest!=v.expected_initial_digest {return Err("Equal-budget baseline prepared a different private kickoff".into());}
 let policy=Options{beam_width:2,max_actions:3,replay_budget:72,results:1,priority:Priority::Balanced,..Default::default()};
 let mut rules=Rules::default();rules.policies[0]=policy.clone();
 let plan=Policy{label:"Saved XI / preparation search budget".into(),policy:policy.clone(),objectives:rules.objectives[0],management:rules.management[0]};
 let result=ftag_editor::follow_simulation::run(&state,&rules,&plan,v.requested,true)?;
 let final_digest=ftag_editor::match_checkpoint::state_digest(&result.game.state)?;
 let source_unchanged=session.save.bytes==bytes && std::fs::read(&v.path).map_err(|e|e.to_string())?==original && initial_digest==ftag_editor::match_checkpoint::state_digest(&state)?;
 if !source_unchanged {return Err("Equal-budget baseline mutated its source".into());}
 println!("{}",serde_json::to_string(&Output{initial_digest,final_digest,policy,result,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
