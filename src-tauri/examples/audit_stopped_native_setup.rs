//! Read-only audit of a declared stopped native restart, without inventing a continuation.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,preparation_advice,
 follow_simulation,match_checkpoint,match_policy::Policy,native_ai_controller};
use serde::Deserialize;
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]struct Source{path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input{source:Source,strategy:Strategy,requested:Objectives,expected_final:String}
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
 let original=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let initial=simulation_search::deploy(&initial,&i.strategy)?;
 let frozen=match_checkpoint::state_digest(&initial)?;let mut rules=Rules::default();i.strategy.configure_rules(&mut rules);
 let plan=Policy{label:i.strategy.label.clone(),policy:i.strategy.policy.clone(),objectives:i.strategy.objectives,management:i.strategy.management};
 let full=follow_simulation::run(&initial,&rules,&plan,i.requested,true)?;let current=&full.game.state;
 let before=match_checkpoint::state_digest(current)?;
 if full.game.complete ||full.utility.is_some() ||before!=i.expected_final{return Err("Stopped source golden changed".into());}
 let phase=current.contact_context.restarts.iter().find_map(|r|r.phase.as_ref()).ok_or("Missing stopped restart")?;
 let side=phase.active_team;let snapshot=current.native_ai_snapshot.as_ref().ok_or("Missing native AI")?;
 let audited=native_ai_controller::advance_audited(&current.scene,&current.contact_context,side,snapshot)?;
 let normal=native_ai_controller::advance(&current.scene,&current.contact_context,side,snapshot)?;
 let exact=serde_json::to_value(&normal.snapshot).unwrap()==serde_json::to_value(&audited.snapshot).unwrap() &&normal.raw==audited.raw;
 if !exact ||before!=match_checkpoint::state_digest(current)? ||frozen!=match_checkpoint::state_digest(&initial)?
  || original!=session.save.bytes ||original!=std::fs::read(&i.source.path).map_err(|e|e.to_string())?{return Err("Audit changed native result or source".into());}
 println!("{}",serde_json::json!({"failure":full.game.failure,"utility":full.utility,"phase":phase,"before_digest":before,
  "native_before":snapshot.teams[side as usize],"native_after":audited.snapshot.teams[side as usize],"attempts":audited.attempts,
  "selection_audit":audited.audit,"selection_draws":audited.raw,"audit_matches_normal":exact,"source_unchanged":true}));Ok(())
}
