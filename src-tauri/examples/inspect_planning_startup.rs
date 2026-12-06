//! Read-only binding/readiness and first-callback projection on a real capture.
//! This does not predict or execute the complete preparation-to-kickoff path.
use ftag_editor::{editor::Session,planning_capture::Snapshot,planning_advisor::{Registry,Request}};
use std::{io::{self,Read},path::PathBuf};
fn main()->Result<(),String>{
 let path=PathBuf::from(std::env::args().nth(1).ok_or("Save path required")?);
 let session=Session::open(path.clone())?;let original=session.save.bytes.clone();let disk=std::fs::read(&path).map_err(|e|e.to_string())?;
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let observed:Snapshot=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let captured=serde_json::to_vec(&observed).map_err(|e|e.to_string())?;
 let mut registry=Registry::default();let handle=registry.capture(&session,&observed)?;
 registry.validate_startup_entry(&session,&observed,&handle.capture)?;
 // Request shape is required to lease the owned entry; no virtual preparation
 // or match is run, and these explicit seeds never replace its actual stream.
 let request:Request=serde_json::from_value(serde_json::json!({"capture":handle.capture,"seeds":{"action_seed":11475,"global_seed":771,"tour":0},"manager_decisions":false,"use_observed_fixture":true})).map_err(|e|e.to_string())?;
 let job=registry.job(&session,&observed,&request)?;
 let network=job.startup_network().ok_or("Missing startup network")?.registration_without_teardown()?;
 let weather=job.replay_startup_weather()?;
 registry.validate_startup_entry(&session,&observed,&handle.capture)?;
 let source_unchanged=session.save.bytes==original && std::fs::read(&path).map_err(|e|e.to_string())?==disk
  && serde_json::to_vec(&observed).map_err(|e|e.to_string())?==captured;
 if !source_unchanged{return Err("Startup inspection changed its source".into());}
 println!("{}",serde_json::to_string(&serde_json::json!({
  "entry_ancestry_valid":true,"host_queues_idle":true,"network_reset_rng_free_branch":network,
  "repair_notifications":job.startup_notes(),"entry_generator":job.startup_generator()?,
  "stored_fixture_weather":observed.fixture.as_ref().and_then(|f|f.weather),"weather_callback":weather,
  "source_unchanged":source_unchanged,"native_transition_verified":false,"scheduled_kickoff_prediction_verified":false,
  "scope":"Owned real planning entry and first weather callback only. Existing stored weather may be retained after generated weather is discarded. Later manager/repair/host callbacks and native kickoff are not certified by this inspection."
 })).map_err(|e|e.to_string())?);Ok(())
}
