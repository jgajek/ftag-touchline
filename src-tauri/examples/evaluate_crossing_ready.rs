//! Bounded tactical proposals and optional complete-game comparisons.
use ftag_editor::{simulation::{State,Rules,Objectives},simulation_adversarial::Strategy,simulation_search,
    formation_attack,follow_simulation,match_policy::Policy,match_checkpoint,simulation_save as save,
    simulation_context::MatchContext,editor::Session,turn_search::crossing_audit::{self,Frame}};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]
struct Input {#[serde(default)] state:Option<State>,#[serde(default)] source:Option<Source>,strategy:Strategy,
    requested:Objectives,#[serde(default)] replay:bool,#[serde(default)] expected_final_digest:Option<String>}
#[derive(Serialize)]
struct Trial {index:usize,result:Option<follow_simulation::Evaluation>,error:Option<String>,final_digest:Option<String>,diagnostics:Vec<Frame>}
#[derive(Serialize)]
struct Output {state:State,review:formation_attack::Report,scout_ms:f64,legacy_default:formation_attack::Report,
    baseline:Option<follow_simulation::Evaluation>,baseline_diagnostics:Vec<Frame>,baseline_final_digest:Option<String>,trials:Vec<Trial>,source_unchanged:bool}
fn run(state:&State,strategy:&Strategy,requested:Objectives)->Result<(follow_simulation::Evaluation,Vec<Frame>),String> {
    let deployed=simulation_search::deploy(state,strategy)?;
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let plan=Policy{label:strategy.label.clone(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
    crossing_audit::start()?;let result=follow_simulation::run(&deployed,&rules,&plan,requested,true);
    let diagnostics=crossing_audit::take()?;let result=result?;
    if diagnostics.len()!=result.advisor.human_decisions {return Err("VALIDATION: Crossing diagnostic coverage differs".into());}
    if result.game.complete && result.game.failure.is_none() {
        let resumed=follow_simulation::prepare_to_review(&deployed,&rules,&plan,requested)?.review(requested)?.evaluation;
        if match_checkpoint::state_digest(&result.game.state)?!=match_checkpoint::state_digest(&resumed.game.state)?
            || serde_json::to_vec(&(&result.game.events,result.game.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>(),&result.game.metrics,result.utility,result.game.replays)).map_err(|e|e.to_string())?
                !=serde_json::to_vec(&(&resumed.game.events,resumed.game.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>(),&resumed.game.metrics,resumed.utility,resumed.game.replays)).map_err(|e|e.to_string())? {
            return Err("VALIDATION: Attacking setup retained-prefix replay differs".into());
        }
    }
    Ok((result,diagnostics))
}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let state=match (input.state,input.source) {
        (Some(state),None)=>state,
        (None,Some(source))=>{
            let bytes=std::fs::read(&source.path).map_err(|e|e.to_string())?;
            let session=Session::open(source.path.clone())?;let original=session.save.bytes.clone();
            let state=save::prepare_managed_opponent_oriented_seeded_match(&session,source.teams,source.seeds,
                save::Preparation::Saved,&source.context,None,source.human_home)?;
            if session.save.bytes!=original || std::fs::read(&source.path).map_err(|e|e.to_string())?!=bytes {
                return Err("VALIDATION: Attacking setup setup modified save input".into());
            }
            state
        },_=>return Err("Supply exactly one kickoff state or save-backed source".into()),
    };
    let digest=match_checkpoint::state_digest(&state)?;
    let legacy_default=formation_attack::propose(&state,&input.strategy,2)?;
    let started=std::time::Instant::now();let review=formation_attack::propose_crossing_ready(&state,&input.strategy,2)?;
    let scout_ms=started.elapsed().as_secs_f64()*1000.;
    let(mut baseline,mut baseline_final_digest,mut trials)=(None,None,vec![]);let mut baseline_diagnostics=vec![];
    if input.replay && !review.proposals.is_empty() {
        let (result,diagnostics)=run(&state,&input.strategy,input.requested)?;baseline_diagnostics=diagnostics;
        let hash=match_checkpoint::state_digest(&result.game.state)?;
        if input.expected_final_digest.as_ref().is_some_and(|expected|*expected!=hash) {
            return Err("VALIDATION: Recorded attacking setup control private state changed".into());
        }
        baseline_final_digest=Some(hash);baseline=Some(result);
        for (index,p) in review.proposals.iter().enumerate() {
            match run(&state,&p.strategy,input.requested) {
                Ok((result,diagnostics))=>{let hash=match_checkpoint::state_digest(&result.game.state)?;
                    trials.push(Trial{index,result:Some(result),error:None,final_digest:Some(hash),diagnostics});},
                Err(error) if error.starts_with("VALIDATION:")=>return Err(error),
                Err(error)=>trials.push(Trial{index,result:None,error:Some(error),final_digest:None,diagnostics:vec![]}),
            }
        }
    }
    let source_unchanged=digest==match_checkpoint::state_digest(&state)?;
    if !source_unchanged {return Err("VALIDATION: Attacking setup changed its source state".into());}
    println!("{}",serde_json::to_string(&Output{state,review,scout_ms,legacy_default,baseline,baseline_diagnostics,baseline_final_digest,trials,source_unchanged}).map_err(|e|e.to_string())?);
    Ok(())
}
