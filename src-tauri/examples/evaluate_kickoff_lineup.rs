//! One trace-directed starting lineup, optionally checked by complete Follow.
use ftag_editor::{simulation::{State,Rules,Objectives},simulation_adversarial::Strategy,
    substitution_decisions::Choice,kickoff_lineup,follow_simulation,match_policy::Policy,simulation_search,match_checkpoint};
use serde::{Deserialize,Serialize};
use std::io::{self,Read};
#[derive(Deserialize)]
struct Input {state:State,strategy:Strategy,report:Report,requested:Objectives,#[serde(default)] replay:bool,
    #[serde(default)] expected_final_digest:Option<String>,#[serde(default)] fit:bool}
#[derive(Deserialize)]
struct Report {complete:bool,#[serde(default)] failure:Option<serde_json::Value>,events:Vec<Event>}
#[derive(Deserialize)]
struct Event {team:u8,period:u8,minute:f32,step:Step}
#[derive(Deserialize)]
struct Step {action:String,#[serde(default)] substitution_choice:Option<Choice>}
#[derive(Serialize)]
struct Output {review:kickoff_lineup::Review,baseline:Option<follow_simulation::Evaluation>,candidate:Option<follow_simulation::Evaluation>,
    candidate_error:Option<String>,baseline_final_digest:Option<String>,candidate_final_digest:Option<String>,source_unchanged:bool}
fn run(state:&State,strategy:&Strategy,requested:Objectives)->Result<follow_simulation::Evaluation,String> {
    let deployed=simulation_search::deploy(state,strategy)?;
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let plan=Policy{label:strategy.label.clone(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
    let direct=follow_simulation::run(&deployed,&rules,&plan,requested,true)?;
    if direct.game.complete && direct.game.failure.is_none() {
        let resumed=follow_simulation::prepare_to_review(&deployed,&rules,&plan,requested)?.review(requested)?.evaluation;
        if match_checkpoint::state_digest(&direct.game.state)?!=match_checkpoint::state_digest(&resumed.game.state)?
            || serde_json::to_vec(&(&direct.game.events,&direct.game.metrics,direct.utility)).map_err(|e|e.to_string())?
                !=serde_json::to_vec(&(&resumed.game.events,&resumed.game.metrics,resumed.utility)).map_err(|e|e.to_string())? {
            return Err("VALIDATION: Starting-lineup retained-prefix replay differs".into());
        }
    }
    Ok(direct)
}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let source=match_checkpoint::state_digest(&v.state)?;
    let events=||v.report.events.iter().map(|e|kickoff_lineup::Event{team:e.team,period:e.period,minute:e.minute,action:&e.step.action,
            choice:e.step.substitution_choice.as_ref()});
    let review=if v.fit {kickoff_lineup::from_events_fitting(&v.state,&v.strategy,v.report.complete,v.report.failure.is_some(),events())?}
        else {kickoff_lineup::from_events(&v.state,&v.strategy,v.report.complete,v.report.failure.is_some(),events())?};
    let(mut baseline,mut candidate,mut candidate_error,mut baseline_final_digest,mut candidate_final_digest)=(None,None,None,None,None);
    if v.replay {if let Some(proposal)=&review.proposal {
        let control=run(&v.state,&v.strategy,v.requested)?;
        let digest=match_checkpoint::state_digest(&control.game.state)?;
        if v.expected_final_digest.as_ref().is_some_and(|expected|expected!=&digest) {
            return Err("VALIDATION: Starting-lineup control changed its recorded private final state".into());
        }
        baseline_final_digest=Some(digest);baseline=Some(control);
        match run(&v.state,&proposal.strategy,v.requested) {
            Ok(result)=>{candidate_final_digest=Some(match_checkpoint::state_digest(&result.game.state)?);candidate=Some(result);},
            Err(error) if error.starts_with("VALIDATION:")=>return Err(error),
            Err(error)=>candidate_error=Some(error),
        }
    }}
    let source_unchanged=source==match_checkpoint::state_digest(&v.state)?;
    if !source_unchanged {return Err("Starting-lineup study mutated its private input".into());}
    println!("{}",serde_json::to_string(&Output{review,baseline,candidate,candidate_error,baseline_final_digest,candidate_final_digest,source_unchanged}).map_err(|e|e.to_string())?);
    Ok(())
}
