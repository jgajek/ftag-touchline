//! Bounded mechanics-directed screening study against a frozen incumbent.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,
    simulation_context::MatchContext,simulation_adversarial::Strategy,match_policy::Policy,
    formation_counterplay,follow_simulation::Evaluation};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,
    human_home:bool,requested:Objectives,strategy:Strategy,expected_initial_digest:String,
    expected_final_digest:String,#[serde(default)] replay:bool}
#[derive(Serialize)]
struct Trial {proposal:usize,evaluation:Option<Evaluation>,error:Option<String>,final_digest:Option<String>}
#[derive(Serialize)]
struct Output {initial_digest:String,screening:formation_counterplay::Report,baseline:Option<Evaluation>,
    baseline_final_digest:Option<String>,trials:Vec<Trial>,chosen:Option<usize>,source_unchanged:bool}
fn run(state:&State,strategy:&Strategy,requested:Objectives)->Result<Evaluation,String> {
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let plan=Policy{label:"Fresh fixture independent Follow".into(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
    ftag_editor::follow_simulation::run(state,&rules,&plan,requested,true)
}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let session=Session::open(v.path.clone())?;let bytes=session.save.bytes.clone();let file=std::fs::read(&v.path).map_err(|e|e.to_string())?;
    let state=save::prepare_managed_opponent_oriented_seeded_match(&session,v.teams,v.seeds,save::Preparation::Saved,&v.context,None,v.human_home)?;
    let initial_digest=ftag_editor::match_checkpoint::state_digest(&state)?;
    if initial_digest!=v.expected_initial_digest {return Err("Counterplay study prepared a different private kickoff".into());}
    let screening=formation_counterplay::propose(&state,&v.strategy,2)?;
    let mut baseline=None;let mut baseline_final_digest=None;let mut trials=vec![];let mut chosen=None;
    if v.replay {
        let deployed=ftag_editor::simulation_search::deploy(&state,&v.strategy)?;
        let result=run(&deployed,&v.strategy,v.requested)?;
        let digest=ftag_editor::match_checkpoint::state_digest(&result.game.state)?;
        if digest!=v.expected_final_digest {return Err("Counterplay incumbent changed private final state".into());}
        let mut best=result.utility.ok_or("Counterplay incumbent is incomplete")?;
        baseline=Some(result);baseline_final_digest=Some(digest);
        for (index,p) in screening.proposals.iter().enumerate() {
            let deployed=ftag_editor::simulation_search::deploy(&state,&p.strategy)?;
            let before=ftag_editor::match_checkpoint::state_digest(&deployed)?;
            let trial=match run(&deployed,&p.strategy,v.requested) {
                Ok(result)=>{
                    let final_digest=ftag_editor::match_checkpoint::state_digest(&result.game.state)?;
                    if result.game.complete && result.game.failure.is_none() {
                        if let Some(utility)=result.utility {if utility>best {best=utility;chosen=Some(index);}}
                    }
                    Trial{proposal:index,evaluation:Some(result),error:None,final_digest:Some(final_digest)}
                },
                Err(error)=>Trial{proposal:index,evaluation:None,error:Some(error),final_digest:None},
            };
            if before!=ftag_editor::match_checkpoint::state_digest(&deployed)? {return Err("Counterplay trial mutated its kickoff".into());}
            trials.push(trial);
        }
    }
    let source_unchanged=session.save.bytes==bytes && std::fs::read(&v.path).map_err(|e|e.to_string())?==file
        && initial_digest==ftag_editor::match_checkpoint::state_digest(&state)?;
    if !source_unchanged {return Err("Counterplay study mutated source".into());}
    println!("{}",serde_json::to_string(&Output{initial_digest,screening,baseline,baseline_final_digest,trials,chosen,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
