//! Research only: compare skill-counter shortlist order without more inspections.
use ftag_editor::{editor::Session, simulation_save as save, simulation_context::MatchContext,
    simulation_adversarial::Strategy, formation_counterplay, preparation_advice, match_checkpoint};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,
    context:MatchContext,human_home:bool,strategy:Strategy,
    #[serde(default="one")] repetitions:usize,#[serde(default)] ordinary:bool}
fn one()->usize {1}
#[derive(Serialize)]
struct Output {initial_digest:String,report:formation_counterplay::Report,
    current:Vec<usize>,reduction:Vec<usize>,source_unchanged:bool}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let bytes=std::fs::read(&v.path).map_err(|e|e.to_string())?;
    let session=Session::open(v.path.clone())?;
    let state=save::prepare_managed_opponent_oriented_seeded_match(&session,v.teams,v.seeds,
        save::Preparation::Saved,&v.context,None,v.human_home)?;
    let state=preparation_advice::human_perspective(&state)?;
    let initial_digest=match_checkpoint::state_digest(&state)?;
    // limit only truncates accepted proposals; it does not enlarge the native
    // generator's fixed32 deployment inspections.
    if !(1..=500).contains(&v.repetitions) {return Err("Invalid scout repetitions".into());}
    let inspect=||if v.ordinary {formation_counterplay::propose(&state,&v.strategy,32)}
        else {formation_counterplay::propose_skill_counters(&state,&v.strategy,32)};
    let mut report=inspect()?;
    for _ in 1..v.repetitions {report=inspect()?;}
    let current=(0..report.proposals.len()).take(2).collect();
    let mut reduction=(0..report.proposals.len()).collect::<Vec<_>>();
    let gain=|i:usize|report.proposals[i].suppressed_openings.as_ref().map_or(0.,
        |changes|changes.iter().map(|c|c.before-c.after).sum::<f32>());
    reduction.sort_by(|&a,&b|gain(b).total_cmp(&gain(a)).then(a.cmp(&b)));
    reduction.truncate(2);
    let source_unchanged=initial_digest==match_checkpoint::state_digest(&state)?
        && session.save.bytes==bytes && std::fs::read(&v.path).map_err(|e|e.to_string())?==bytes;
    if !source_unchanged {return Err("VALIDATION: static scout changed source".into());}
    println!("{}",serde_json::to_string(&Output{initial_digest,report,current,reduction,source_unchanged}).map_err(|e|e.to_string())?);
    Ok(())
}
