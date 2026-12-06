//! Source-backed bounded buildup proposals; no match or decision forecasts.
use ftag_editor::{editor::Session,simulation_save as save,simulation_context::MatchContext,
 simulation_adversarial::Strategy,simulation_search,preparation_advice,formation_buildup,match_checkpoint};
use serde::{Deserialize,Serialize};use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool,strategy:Strategy}
#[derive(Serialize)]struct Output {deployed_digest:String,report:formation_buildup::Report,source_unchanged:bool,elapsed_ms:f64}
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&input.path).map_err(|e|e.to_string())?;let session=Session::open(input.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,input.teams,input.seeds,save::Preparation::Saved,&input.context,None,input.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let original=match_checkpoint::state_digest(&state)?;
 let deployed=simulation_search::deploy(&state,&input.strategy)?;let deployed_digest=match_checkpoint::state_digest(&deployed)?;
 let start=std::time::Instant::now();let report=formation_buildup::propose(&state,&input.strategy,2)?;let elapsed_ms=start.elapsed().as_secs_f64()*1000.;
 let source_unchanged=original==match_checkpoint::state_digest(&state)? && deployed_digest==match_checkpoint::state_digest(&deployed)?
  && session.save.bytes==bytes && std::fs::read(&input.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged{return Err("Buildup inspection changed source save/private input".into());}
 println!("{}",serde_json::to_string(&Output{deployed_digest,report,source_unchanged,elapsed_ms}).map_err(|e|e.to_string())?);Ok(())
}
