//! Static before/after screening inspection; no full matches or native access.
use ftag_editor::{editor::Session,simulation_save as save,simulation_context::MatchContext,
    simulation_adversarial::Strategy,formation_counterplay,match_checkpoint,preparation_advice};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Request {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,
    human_home:bool,#[serde(default)] strategy:Option<Strategy>}
#[derive(Deserialize)]struct Job {case:String,request:Request}
#[derive(Deserialize)]struct Input {jobs:Vec<Job>}
#[derive(Serialize)]struct Row {case:String,initial_digest:String,power_aware:formation_counterplay::Report,
    tactical:formation_counterplay::Report,source_unchanged:bool}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let input:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;let mut rows=vec![];
    for job in input.jobs {
        let r=job.request;let source=Session::open(r.path.clone())?;let bytes=source.save.bytes.clone();
        let state=save::prepare_managed_opponent_oriented_seeded_match(&source,r.teams,r.seeds,
            save::Preparation::Saved,&r.context,None,r.human_home)?;
        let state=preparation_advice::human_perspective(&state)?;
        let digest=match_checkpoint::state_digest(&state)?;
        let strategy=r.strategy.unwrap_or(Strategy{label:"Static screening baseline".into(),policy:Default::default(),
            objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![],talks:None});
        let power_aware=formation_counterplay::propose_tactical_power_aware(&state,&strategy,2)?;
        let tactical=formation_counterplay::propose_tactical(&state,&strategy,2)?;
        assert!(power_aware.inspected<=64 && tactical.inspected<=64);
        assert!(power_aware.proposals.len()<=2 && tactical.proposals.len()<=2);
        assert_eq!(digest,match_checkpoint::state_digest(&state)?);assert_eq!(source.save.bytes,bytes);assert_eq!(std::fs::read(&r.path).map_err(|e|e.to_string())?,bytes);
        rows.push(Row{case:job.case,initial_digest:digest,power_aware,tactical,source_unchanged:true});
    }
    println!("{}",serde_json::to_string(&rows).map_err(|e|e.to_string())?);Ok(())
}
