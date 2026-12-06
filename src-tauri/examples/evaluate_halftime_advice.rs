use std::io::{self,Read};
use serde::Deserialize;
#[derive(Deserialize)]
struct Input {#[serde(default)]native_ai_snapshot:Option<ftag_editor::native_ai::Snapshot>,#[serde(default)]execution_snapshot:Option<ftag_editor::match_execution::Snapshot>,scene:ftag_editor::play_calculator::Scene,contact_context:ftag_editor::discipline::Captured,
 draw_snapshot:ftag_editor::draw_forecast::Snapshot,#[serde(default)]priority:ftag_editor::turn_search::Priority}
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let mut input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if let Some(packet)=&input.execution_snapshot {input.contact_context=packet.restore(&input.contact_context)?;}
 let before=serde_json::to_vec(&(&input.scene,&input.contact_context,&input.draw_snapshot)).map_err(|e|e.to_string())?;
 let advice=ftag_editor::halftime_advice::evaluate_with_opening(&input.scene,&input.contact_context,&input.draw_snapshot,None,input.priority,input.native_ai_snapshot.as_ref())?;
 assert_eq!(serde_json::to_vec(&(&input.scene,&input.contact_context,&input.draw_snapshot)).unwrap(),before);
 println!("{}",serde_json::to_string_pretty(&advice).map_err(|e|e.to_string())?);Ok(())
}
