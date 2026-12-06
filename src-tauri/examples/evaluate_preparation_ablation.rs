//! Factorial separation of pre-match deployment and tactical/manager policy.
use ftag_editor::{editor::Session, simulation::{Rules,Objectives}, simulation_save as save,
    simulation_context::MatchContext, simulation_adversarial::Strategy,
    match_policy::Policy, turn_search::{Options,Priority}};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,
    human_home:bool,requested:Objectives,expected_initial_digest:String,selected:Strategy}
#[derive(Serialize)]
struct Row {variant:&'static str,strategy:Strategy,initial_digest:String,final_digest:String,
    result:ftag_editor::follow_simulation::Evaluation}
#[derive(Serialize)]
struct Output {initial_digest:String,rows:Vec<Row>,source_unchanged:bool}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let session=Session::open(v.path.clone())?;let bytes=session.save.bytes.clone();
    let file=std::fs::read(&v.path).map_err(|e|e.to_string())?;
    let state=save::prepare_managed_opponent_oriented_seeded_match(&session,v.teams,v.seeds,
        save::Preparation::Saved,&v.context,None,v.human_home)?;
    let initial_digest=ftag_editor::match_checkpoint::state_digest(&state)?;
    if initial_digest!=v.expected_initial_digest {return Err("Ablation prepared a different private kickoff".into());}
    let baseline=Strategy{label:"Saved XI / preparation search budget".into(),
        policy:Options{beam_width:2,max_actions:3,replay_budget:72,results:1,priority:Priority::Balanced,..Default::default()},
        objectives:Default::default(),management:Default::default(),talks:None,lineup:None,edits:vec![]};
    let mut deployment=baseline.clone();deployment.lineup=v.selected.lineup.clone();deployment.edits=v.selected.edits.clone();
    let mut tactics=v.selected.clone();tactics.lineup=None;tactics.edits.clear();
    let variants=[("saved",baseline),("deployment_only",deployment),("tactics_only",tactics),("combined",v.selected)];
    let mut rows=vec![];
    for (variant,strategy) in variants {
        let deployed=ftag_editor::simulation_search::deploy(&state,&strategy)?;
        let deployed_digest=ftag_editor::match_checkpoint::state_digest(&deployed)?;
        let mut rules=Rules::default();strategy.configure_rules(&mut rules);
        let plan=Policy{label:"Preparation ablation".into(),policy:strategy.policy.clone(),
            objectives:strategy.objectives,management:strategy.management};
        let result=ftag_editor::follow_simulation::run(&deployed,&rules,&plan,v.requested,true)?;
        let final_digest=ftag_editor::match_checkpoint::state_digest(&result.game.state)?;
        if deployed_digest!=ftag_editor::match_checkpoint::state_digest(&deployed)? {
            return Err("Ablation mutated deployed kickoff".into());
        }
        rows.push(Row{variant,strategy,initial_digest:deployed_digest,final_digest,result});
    }
    let source_unchanged=session.save.bytes==bytes && std::fs::read(&v.path).map_err(|e|e.to_string())?==file
        && initial_digest==ftag_editor::match_checkpoint::state_digest(&state)?;
    if !source_unchanged {return Err("Ablation mutated source".into());}
    println!("{}",serde_json::to_string(&Output{initial_digest,rows,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
