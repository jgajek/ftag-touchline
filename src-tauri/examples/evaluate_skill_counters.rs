//! Bounded skill-route counter study with optional independent Follow games.
use ftag_editor::{simulation::{State,Rules,Objectives},simulation_adversarial::Strategy,
    formation_counterplay,follow_simulation,match_policy::Policy,match_checkpoint,simulation_search};
use serde::{Deserialize,Serialize};
use std::io::{self,Read};
#[derive(Deserialize)]
struct Input {state:State,strategy:Strategy,#[serde(default)] requested:Objectives,#[serde(default)] replay:bool,
    #[serde(default)] expected_final_digest:Option<String>,#[serde(default)] tactical:bool}
#[derive(Serialize)]
struct Trial {index:usize,evaluation:Option<follow_simulation::Evaluation>,error:Option<String>}
#[derive(Serialize)]
struct Output {previous:formation_counterplay::Report,revised:formation_counterplay::Report,
    baseline:Option<follow_simulation::Evaluation>,trials:Vec<Trial>,source_unchanged:bool,static_microseconds:u128,
    complete_replays_verified:bool}
fn run(state:&State,strategy:&Strategy,requested:Objectives)->Result<follow_simulation::Evaluation,String> {
    let deployed=simulation_search::deploy(state,strategy)?;
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let plan=Policy{label:"Skill counter independent Follow".into(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
    let direct=follow_simulation::run(&deployed,&rules,&plan,requested,true)?;
    if direct.game.complete && direct.game.failure.is_none() {
        let resumed=follow_simulation::prepare_to_review(&deployed,&rules,&plan,requested)?.review(requested)?.evaluation;
        let data=|e:&follow_simulation::Evaluation|serde_json::to_vec(&(&e.game.events,&e.game.metrics,e.utility)).map_err(|e|e.to_string());
        if match_checkpoint::state_digest(&direct.game.state)?!=match_checkpoint::state_digest(&resumed.game.state)? || data(&direct)?!=data(&resumed)? {
            return Err("VALIDATION: Skill counter retained-prefix replay diverged".into());
        }
    }
    Ok(direct)
}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let before=match_checkpoint::state_digest(&v.state)?;
    let previous=formation_counterplay::propose(&v.state,&v.strategy,2)?;
    let start=std::time::Instant::now();let revised=if v.tactical {formation_counterplay::propose_tactical(&v.state,&v.strategy,2)?}
        else {formation_counterplay::propose_skill_counters(&v.state,&v.strategy,2)?};
    let static_microseconds=start.elapsed().as_micros();
    let baseline=if v.replay {Some(run(&v.state,&v.strategy,v.requested)?)}else{None};
    if let (Some(expected),Some(actual))=(&v.expected_final_digest,&baseline) {
        if expected!=&match_checkpoint::state_digest(&actual.game.state)? {
            return Err("VALIDATION: Skill counter baseline changed its previous private final state".into());
        }
    }
    let mut trials=vec![];
    if v.replay {for (index,p) in revised.proposals.iter().enumerate() {
        let trial=match run(&v.state,&p.strategy,v.requested) {
            Ok(evaluation)=>Trial{index,evaluation:Some(evaluation),error:None},
            Err(error) if error.starts_with("VALIDATION:")=>return Err(error),
            Err(error)=>Trial{index,evaluation:None,error:Some(error)},
        };trials.push(trial);
    }}
    let source_unchanged=before==match_checkpoint::state_digest(&v.state)?;
    if !source_unchanged {return Err("Skill counter study mutated its private source".into());}
    println!("{}",serde_json::to_string(&Output{previous,revised,baseline,trials,source_unchanged,static_microseconds,complete_replays_verified:v.replay}).map_err(|e|e.to_string())?);
    Ok(())
}
