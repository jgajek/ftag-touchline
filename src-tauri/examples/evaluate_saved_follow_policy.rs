//! An unchanged saved-club plan with native opposing AI and full Follow play.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,preparation_advice,
 follow_simulation,match_checkpoint,match_policy::Policy};
use serde::Deserialize;use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input {source:Source,strategy:Strategy,requested:Objectives}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let source=Session::open(i.source.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&source,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let frozen=match_checkpoint::state_digest(&state)?;
 let deployed=simulation_search::deploy(&state,&i.strategy)?;let mut rules=Rules::default();i.strategy.configure_rules(&mut rules);
 let policy=Policy{label:i.strategy.label.clone(),policy:i.strategy.policy.clone(),objectives:i.strategy.objectives,management:i.strategy.management};
 let evaluation=follow_simulation::run(&deployed,&rules,&policy,i.requested,true)?;
 let final_digest=match_checkpoint::state_digest(&evaluation.game.state)?;
 let mut output=serde_json::json!({"evaluation":evaluation,"initial_digest":frozen,"final_digest":final_digest,"source_unchanged":true});
 #[cfg(feature="possession-exit-review")]
 {output["exit_review"]=ftag_editor::turn_search::possession_exit_stats();}
 if frozen!=match_checkpoint::state_digest(&state)? || bytes!=source.save.bytes || bytes!=std::fs::read(&i.source.path).map_err(|e|e.to_string())? {return Err("Policy study changed source".into());}
 println!("{}",serde_json::to_string(&output).map_err(|e|e.to_string())?);Ok(())
}
