//! Inspect ordinary routes and independently replay a frozen selected plan.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,
    simulation_context::MatchContext,simulation_adversarial::Strategy,match_policy::Policy};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,
    human_home:bool,requested:Objectives,strategy:Strategy,expected_initial_digest:String,expected_final_digest:String}
#[derive(Serialize)]
struct Output {state:State,initial_digest:String,matchup:ftag_editor::formation_matchup::Assessment,
    replay:ftag_editor::follow_simulation::Evaluation,final_digest:String,source_unchanged:bool}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let session=Session::open(v.path.clone())?;let bytes=session.save.bytes.clone();
    let file=std::fs::read(&v.path).map_err(|e|e.to_string())?;
    let state=save::prepare_managed_opponent_oriented_seeded_match(&session,v.teams,v.seeds,
        save::Preparation::Saved,&v.context,None,v.human_home)?;
    let initial_digest=ftag_editor::match_checkpoint::state_digest(&state)?;
    if initial_digest!=v.expected_initial_digest {return Err("Ordinary route study recreated a different private kickoff".into());}
    let deployed=ftag_editor::simulation_search::deploy(&state,&v.strategy)?;
    let before=ftag_editor::match_checkpoint::state_digest(&deployed)?;
    let matchup=ftag_editor::formation_matchup::assess(&deployed)?;
    if before!=ftag_editor::match_checkpoint::state_digest(&deployed)? {return Err("Inspection mutated private kickoff".into());}
    let mut rules=Rules::default();v.strategy.configure_rules(&mut rules);
    let plan=Policy{label:"Fresh fixture independent Follow".into(),policy:v.strategy.policy.clone(),objectives:v.strategy.objectives,management:v.strategy.management};
    let replay=ftag_editor::follow_simulation::run(&deployed,&rules,&plan,v.requested,true)?;
    let final_digest=ftag_editor::match_checkpoint::state_digest(&replay.game.state)?;
    if final_digest!=v.expected_final_digest {return Err("Ordinary shot extraction changed a selected game's private final state".into());}
    let source_unchanged=session.save.bytes==bytes && std::fs::read(&v.path).map_err(|e|e.to_string())?==file
        && initial_digest==ftag_editor::match_checkpoint::state_digest(&state)?
        && before==ftag_editor::match_checkpoint::state_digest(&deployed)?;
    if !source_unchanged {return Err("Ordinary route study mutated source".into());}
    println!("{}",serde_json::to_string(&Output{state,initial_digest,matchup,replay,final_digest,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
