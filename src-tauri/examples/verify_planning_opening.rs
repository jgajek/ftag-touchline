//! Offline diagnostic: planning squads -> fresh field -> native AI opening.
//! Explicit already-resolved streams are research inputs, not product claims.
use ftag_editor::{draw_forecast::Generator,editor::Session,planning_capture,
    planning_preparation,simulation_context::{MatchContext,Competition},simulation_save};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
fn has_talk(v:&ftag_editor::roster::Value)->bool {
    use ftag_editor::roster::Value;
    match v {Value::Object(rows)|Value::Table(rows)=>rows.iter().any(|(k,v)|k=="motivation" && !matches!(v,Value::Null)),_=>true}
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    planning:planning_capture::Snapshot,action_seed:u32,campaign_generator:Generator,
    /// This bounded diagnostic excludes kickoff Motivation, including stored
    /// talks. It may not quietly apply the zero-chance ordinary case elsewhere.
    ai_selection_team:ftag_editor::roster::Value,
}
#[derive(Serialize)]
struct Output {
    kickoff:ftag_editor::simulation::State,
    opening:ftag_editor::native_ai_forecast::Forecast,
    source_save_unchanged:bool,
    complete_kickoff_reconstruction_verified:bool,
    product_prediction_enabled:bool,
    initialization_scope:&'static str,
}
fn main()->Result<(),String> {
    let path=PathBuf::from(std::env::args().nth(1).ok_or("Save path required")?);
    let original=Session::open(path)?;let original_bytes=original.save.bytes.clone();
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let i:Input=serde_json::from_str(&raw).map_err(|e|e.to_string())?;
    let fixture=i.planning.fixture.as_ref().ok_or("Missing captured fixture")?;
    if fixture.raw.competition!="amateur" || !matches!(fixture.raw.match_tour,ftag_editor::roster::Value::Number(n) if n==0.)
        || has_talk(&i.ai_selection_team)
        || i.planning.teams.iter().any(has_talk) {
        return Err("Diagnostic requires ordinary amateur opener with no kickoff talks".into());
    }
    let summary=fixture.summary(&i.planning.identities()?)?;
    let binding=planning_preparation::bind(&original,&i.planning)?;
    let context=MatchContext{competition:Competition::Amateur,weather:fixture.weather.ok_or("Missing observed weather")?,..Default::default()};
    let streams=simulation_save::InitializedKickoff::from_action_seed(i.action_seed,i.campaign_generator.clone(),summary.human_home)?;
    let kickoff=simulation_save::prepare_observed_initialized_match(&binding.session,binding.teams,&streams,&context)?;
    if kickoff.contact_context.campaign_generator!=i.campaign_generator {
        return Err("No-talk field setup unexpectedly advanced the source global stream".into());
    }
    let side=kickoff.native_ai_snapshot.as_ref().unwrap().teams.iter().position(|t|t.automatic).ok_or("Missing AI side")? as u8;
    let opening=ftag_editor::native_ai_forecast::forecast(&kickoff.scene,&kickoff.draw_snapshot,
        &kickoff.contact_context,kickoff.native_ai_snapshot.as_ref().unwrap(),side)?;
    let source_save_unchanged=std::fs::read(&original.path).map_err(|e|e.to_string())?==original_bytes;
    if !source_save_unchanged{return Err("Source save changed during diagnostic".into());}
    println!("{}",serde_json::to_string(&Output{kickoff,opening,source_save_unchanged,
        complete_kickoff_reconstruction_verified:false,product_prediction_enabled:false,
        initialization_scope:"Explicit field-entry streams; source callback/freshness certification remains external"}).map_err(|e|e.to_string())?);
    Ok(())
}
