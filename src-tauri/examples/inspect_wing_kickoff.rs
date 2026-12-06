//! Bounded native-rule wing kickoff proposals, without playing a match.
use ftag_editor::{editor::Session,simulation_save as save,simulation_context::MatchContext,
 simulation_adversarial::Strategy,preparation_advice,match_checkpoint,formation_kickoff};
use serde::Deserialize;use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]struct Source{path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input{source:Source,strategy:Strategy}
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let frozen=match_checkpoint::state_digest(&initial)?;
 let model=formation_kickoff::propose_wing_pair(&initial,&i.strategy,1)?;
 if frozen!=match_checkpoint::state_digest(&initial)? ||bytes!=session.save.bytes ||bytes!=std::fs::read(&i.source.path).map_err(|e|e.to_string())?{return Err("Wing inspection changed source".into());}
 println!("{}",serde_json::json!({"initial_digest":frozen,"report":model,"source_unchanged":true}));Ok(())
}
