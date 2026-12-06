//! Verify an unscored source-backed failure without starting any diagnostics.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,simulation_context::MatchContext,
    simulation_adversarial::Strategy,simulation_search,follow_simulation,match_policy::Policy,match_checkpoint};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]
struct Input {source:Source,strategy:Strategy,requested:Objectives,expected_final_digest:String,expected_failure:String}
#[derive(Serialize)]
struct Output {game:follow_simulation::Evaluation,final_digest:String,source_unchanged:bool}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;
    let original=session.save.bytes.clone();let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,
        i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
    let frozen=match_checkpoint::state_digest(&state)?;let deployed=simulation_search::deploy(&state,&i.strategy)?;
    let mut rules=Rules::default();i.strategy.configure_rules(&mut rules);
    let plan=Policy{label:i.strategy.label,policy:i.strategy.policy,objectives:i.strategy.objectives,management:i.strategy.management};
    let game=follow_simulation::run(&deployed,&rules,&plan,i.requested,true)?;
    let final_digest=match_checkpoint::state_digest(&game.game.state)?;
    if game.game.complete || game.utility.is_some() || final_digest!=i.expected_final_digest
        || game.game.failure.as_ref().map(|f|f.message.as_str())!=Some(i.expected_failure.as_str()) {return Err("Stopped control changed".into());}
    let source_unchanged=frozen==match_checkpoint::state_digest(&state)? && session.save.bytes==original
        && std::fs::read(&i.source.path).map_err(|e|e.to_string())?==bytes;
    if !source_unchanged {return Err("Stopped control changed source".into());}
    println!("{}",serde_json::to_string(&Output{game,final_digest,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
