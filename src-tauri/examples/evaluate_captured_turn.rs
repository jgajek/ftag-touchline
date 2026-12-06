//! Offline advice from a captured state, retaining private execution caches.
use std::io::{self,Read};
#[derive(serde::Deserialize)]
struct Input {
 scene:ftag_editor::play_calculator::Scene,
 #[serde(alias="snapshot")]draw_snapshot:ftag_editor::draw_forecast::Snapshot,
 #[serde(alias="context")]contact_context:ftag_editor::discipline::Captured,
 native_ai_snapshot:Option<ftag_editor::native_ai::Snapshot>,
 execution_snapshot:Option<ftag_editor::match_execution::Snapshot>,
 #[serde(default)]options:ftag_editor::turn_search::Options,
}
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let mut i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if let Some(packet)=i.execution_snapshot.take(){i.contact_context=packet.restore(&i.contact_context)?;}
 let before=serde_json::to_vec(&(&i.scene,&i.draw_snapshot,&i.contact_context,ftag_editor::match_execution::Snapshot::capture(&i.contact_context)?,&i.native_ai_snapshot)).unwrap();
 let result=ftag_editor::recommendation_cache::evaluate_with_ai(&i.scene,&i.draw_snapshot,&i.contact_context,i.options,i.native_ai_snapshot.as_ref())?;
 assert_eq!(serde_json::to_vec(&(&i.scene,&i.draw_snapshot,&i.contact_context,ftag_editor::match_execution::Snapshot::capture(&i.contact_context)?,&i.native_ai_snapshot)).unwrap(),before);
 println!("{}",serde_json::to_string(&result).map_err(|e|e.to_string())?);Ok(())
}
