//! Read-only execution audit; independent non-audited control must stay exact.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,
    simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,
    follow_simulation,match_policy::Policy,match_checkpoint,turn_search::crossing_audit::{self,Frame}};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]
struct Input {source:Source,strategy:Strategy,requested:Objectives,expected_final_digest:String,expected_utility:f64,expected_score:[f32;2]}
#[derive(Serialize)]
struct Output {game:follow_simulation::Evaluation,frames:Vec<Frame>,final_digest:String,diagnostic_replays:usize,
    exact_control:bool,save_and_input_unchanged:bool}
fn evidence(e:&follow_simulation::Evaluation)->Result<Vec<u8>,String> {
    serde_json::to_vec(&(&e.game.events,e.game.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>(),
        &e.game.metrics,e.utility,e.game.replays)).map_err(|e|e.to_string())
}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;
    let session=Session::open(i.source.path.clone())?;let original=session.save.bytes.clone();
    let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,
        save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
    let frozen=match_checkpoint::state_digest(&state)?;let deployed=simulation_search::deploy(&state,&i.strategy)?;
    let mut rules=Rules::default();i.strategy.configure_rules(&mut rules);
    let plan=Policy{label:i.strategy.label.clone(),policy:i.strategy.policy,objectives:i.strategy.objectives,management:i.strategy.management};
    let control=follow_simulation::run(&deployed,&rules,&plan,i.requested,true)?;
    crossing_audit::start()?;let result=follow_simulation::run(&deployed,&rules,&plan,i.requested,true);
    let frames=crossing_audit::take()?;let game=result?;
    let final_digest=match_checkpoint::state_digest(&game.game.state)?;
    if !game.game.complete || game.game.failure.is_some() || final_digest!=i.expected_final_digest
        || final_digest!=match_checkpoint::state_digest(&control.game.state)? || evidence(&game)?!=evidence(&control)?
        || game.utility!=Some(i.expected_utility) || game.game.score!=i.expected_score {
        return Err("Crossing diagnostics changed a recorded completed match".into());
    }
    if frames.len()!=game.advisor.human_decisions || frames.iter().any(|f|f.diagnostic_replays>7) {
        return Err("Crossing diagnostic coverage or work bound differs".into());
    }
    if frozen!=match_checkpoint::state_digest(&state)? || session.save.bytes!=original
        || std::fs::read(&i.source.path).map_err(|e|e.to_string())?!=bytes {return Err("Crossing audit changed source save or kickoff".into());}
    let diagnostic_replays=frames.iter().map(|f|f.diagnostic_replays).sum();
    println!("{}",serde_json::to_string(&Output{game,frames,final_digest,diagnostic_replays,exact_control:true,save_and_input_unchanged:true}).map_err(|e|e.to_string())?);
    Ok(())
}
