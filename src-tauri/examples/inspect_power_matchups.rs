//! Source-backed recommended-deployment assessment, without running a match.
use ftag_editor::{editor::Session,simulation_save as save,simulation_context::MatchContext,
 simulation_adversarial::Strategy,simulation_search,preparation_advice,formation_matchup,match_checkpoint};
use serde::{Serialize,Deserialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool,
 strategy:Strategy,expected_own:serde_json::Value,expected_opponent:serde_json::Value}
#[derive(Serialize)]
struct Output {matchup:formation_matchup::Assessment,deployed_private_digest:String,legacy_precision_exact:bool,source_unchanged:bool}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.path).map_err(|e|e.to_string())?;let session=Session::open(i.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&session,i.teams,i.seeds,save::Preparation::Saved,&i.context,None,i.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let frozen=match_checkpoint::state_digest(&initial)?;
 let state=simulation_search::deploy(&initial,&i.strategy)?;let deployed_private_digest=match_checkpoint::state_digest(&state)?;
 let matchup=formation_matchup::assess(&state)?;
 let legacy_precision_exact=serde_json::to_value(&matchup.ordinary_shots).unwrap()==i.expected_own
  && serde_json::to_value(&matchup.opponent_ordinary_shots).unwrap()==i.expected_opponent;
 if !legacy_precision_exact {return Err("Existing selected precision analysis changed".into());}
 let source_unchanged=frozen==match_checkpoint::state_digest(&initial)? && deployed_private_digest==match_checkpoint::state_digest(&state)?
  && session.save.bytes==bytes && std::fs::read(&i.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Power matchup inspection changed source".into());}
 println!("{}",serde_json::to_string(&Output{matchup,deployed_private_digest,legacy_precision_exact,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
