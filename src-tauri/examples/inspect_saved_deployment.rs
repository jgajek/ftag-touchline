//! Read-only deployed squad evidence for mechanics-directed preparation studies.
use ftag_editor::{editor::Session,simulation_save as save,simulation_context::MatchContext,
 simulation_adversarial::Strategy,simulation_search,preparation_advice,match_checkpoint};
use serde::Deserialize;use std::{path::PathBuf,io::{self,Read}};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input {source:Source,strategy:Strategy}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let frozen=match_checkpoint::state_digest(&initial)?;
 let deployed=simulation_search::deploy(&initial,&i.strategy)?;let side=simulation_search::human_side(&deployed)?;
 let source_unchanged=frozen==match_checkpoint::state_digest(&initial)? && session.save.bytes==bytes && std::fs::read(&i.source.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Deployment inspection changed source".into());}
 println!("{}",serde_json::to_string(&serde_json::json!({"initial_digest":frozen,"deployed_digest":match_checkpoint::state_digest(&deployed)?,"scene":deployed.scene,"lineup":simulation_search::current_lineup(&deployed)?,"active":deployed.contact_context.restarts[side].roster.as_ref().ok_or("Missing deployed roster")?.active,"source_unchanged":true})).map_err(|e|e.to_string())?);Ok(())
}
