//! Lossless native checkpoint for an observed scoring-goal tie regression.
use ftag_editor::{editor::Session,simulation::{self,Rules,State,Objectives,FirstDecision},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,preparation_advice,
 follow_simulation,match_checkpoint::{self,Checkpoint,Competition,ManagerObservation},match_policy::Policy};
use serde::Deserialize;
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]struct Source{path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input{source:Source,strategy:Strategy,requested:Objectives,event_index:usize,before_digest:String,
 expected_score:[f32;2],expected_utility:f64,expected_final:String,league:String}
fn bytes(events:&[simulation::Event])->Result<Vec<u8>,String>{serde_json::to_vec(&(events,events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>())).map_err(|e|e.to_string())}
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
 let original=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let initial=simulation_search::deploy(&initial,&i.strategy)?;
 let frozen=match_checkpoint::state_digest(&initial)?;let mut rules=Rules::default();i.strategy.configure_rules(&mut rules);
 let plan=Policy{label:i.strategy.label.clone(),policy:i.strategy.policy.clone(),objectives:i.strategy.objectives,management:i.strategy.management};
 let full=follow_simulation::run(&initial,&rules,&plan,i.requested,true)?;
 if !full.game.complete || full.game.failure.is_some() || full.game.score!=i.expected_score || full.utility!=Some(i.expected_utility)
  ||match_checkpoint::state_digest(&full.game.state)?!=i.expected_final{return Err("Completed checkpoint source golden changed".into());}
 let mut current:State=initial.clone();let mut one=rules.clone();one.max_decisions=1;let mut index=0;
 while index<i.event_index{
  if current.contact_context.turn_state.as_ref().is_some_and(|t|t.terminated && t.period==1){current=simulation::start_second_half(&current,&one)?;}
  let event=full.game.events.get(index).ok_or("Checkpoint beyond actual events")?;
  let out=if event.team==0{simulation::run_with_first_decision(&current,&one,&FirstDecision::from_step(&event.step)?)?}else{simulation::run(&current,&one)?};
  let end=index+out.events.len();
  if out.failure.is_some() ||out.events.is_empty() ||end>i.event_index ||bytes(&out.events)?!=bytes(&full.game.events[index..end])?{return Err("Native checkpoint prefix replay differs".into());}
  current=out.state;index=end;
 }
 if current.contact_context.turn_state.as_ref().is_some_and(|t|t.terminated && t.period==1){current=simulation::start_second_half(&current,&one)?;}
 if match_checkpoint::state_digest(&current)?!=i.before_digest{return Err("Private checkpoint root differs".into());}
 let checkpoint=Checkpoint::capture_with_unknown_prefix(&initial,&current,&rules,&plan,i.requested,Competition::League{id:i.league},ManagerObservation::Managed)?;
 let encoded=serde_json::to_vec(&checkpoint).map_err(|e|e.to_string())?;let portable:Checkpoint=serde_json::from_slice(&encoded).map_err(|e|e.to_string())?;
 if match_checkpoint::state_digest(&portable.restore()?)?!=i.before_digest{return Err("Portable checkpoint lost private cache state".into());}
 if frozen!=match_checkpoint::state_digest(&initial)? ||original!=session.save.bytes ||original!=std::fs::read(&i.source.path).map_err(|e|e.to_string())?{return Err("Checkpoint capture changed source".into());}
 println!("{}",serde_json::json!({"checkpoint":portable,"before_digest":i.before_digest,"prefix_events_verified":index,"private_roundtrip_exact":true,"source_unchanged":true}));Ok(())
}
