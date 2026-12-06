//! Frozen source-backed kickoff proposal comparison; no match is executed.
use ftag_editor::{editor::Session,simulation_save as save,simulation_context::MatchContext,
    simulation_adversarial::Strategy,preparation_advice,match_checkpoint,formation_kickoff,formation_counterplay,simulation_search};
use serde::Deserialize;
use std::{path::PathBuf,io::{self,Read}};
#[derive(Deserialize)]struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,
    context:MatchContext,human_home:bool,strategy:Strategy}
fn main()->Result<(),String>{
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let bytes=std::fs::read(&v.path).map_err(|e|e.to_string())?;let session=Session::open(v.path.clone())?;
    let s=save::prepare_managed_opponent_oriented_seeded_match(&session,v.teams,v.seeds,save::Preparation::Saved,&v.context,None,v.human_home)?;
    let s=preparation_advice::human_perspective(&s)?;let digest=match_checkpoint::state_digest(&s)?;
    let start=std::time::Instant::now();let kickoff=formation_kickoff::propose(&s,&v.strategy,2)?;
    let kickoff_ms=start.elapsed().as_millis();let reference=formation_counterplay::propose_tactical(&s,&v.strategy,2)?;
    let deployment=|p:&Strategy|match_checkpoint::state_digest(&simulation_search::deploy(&s,p)?);
    let digests=serde_json::json!({"parent":deployment(&v.strategy)?,
        "kickoff":kickoff.proposals.iter().map(|p|deployment(&p.strategy)).collect::<Result<Vec<_>,_>>()?,
        "reference":reference.proposals.iter().map(|p|deployment(&p.strategy)).collect::<Result<Vec<_>,_>>()?});
    if digest!=match_checkpoint::state_digest(&s)? || session.save.bytes!=bytes || std::fs::read(&v.path).map_err(|e|e.to_string())?!=bytes {
        return Err("Kickoff study changed source".into());}
    println!("{}",serde_json::json!({"initial_digest":digest,"kickoff":kickoff,"reference":reference,
        "kickoff_ms":kickoff_ms,"digests":digests,"source_unchanged":true}));Ok(())
}
