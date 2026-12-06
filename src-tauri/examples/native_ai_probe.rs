//! Read-only inspection of native dispatch at a simulation checkpoint.
use std::io::{self,Read};
fn main()->Result<(),String>{
    let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
    let json:serde_json::Value=serde_json::from_str(&input).map_err(|e|e.to_string())?;
    let state:ftag_editor::simulation::State=serde_json::from_value(json.get("state").cloned().unwrap_or(json)).map_err(|e|e.to_string())?;
    let c=&state.contact_context;
    let team=c.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||c.active_team(),|p|p.active_team);
    let ai=state.native_ai_snapshot.as_ref().ok_or("Missing native snapshot")?;
    let out=ftag_editor::native_ai_controller::advance(&state.scene,c,team,ai)?;
    println!("{}",serde_json::to_string(&serde_json::json!({"team":team,"attempts":out.attempts,"snapshot":out.snapshot,"selection_words":out.raw.len()})).unwrap());
    Ok(())
}
