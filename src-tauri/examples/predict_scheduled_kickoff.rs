//! Prospective diagnostic: writes the declared projection before native startup.
use std::io::{self,Read};
use serde::Deserialize;
#[derive(Deserialize)]
struct Input {planning:ftag_editor::planning_capture::Snapshot,inputs:ftag_editor::scheduled_startup::Inputs}
fn main()->Result<(),String>{
 let path=std::env::args().nth(1).ok_or("Save path required")?;
 let session=ftag_editor::editor::Session::open(path.into())?;
 let before=session.save.bytes.clone();let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let projected=ftag_editor::scheduled_startup::project(&session,&input.planning,&input.inputs)?;
 assert_eq!(before,session.save.bytes);
 if std::env::args().any(|a|a=="--ai-opening") {
  let s=&projected.kickoff;
  let out=ftag_editor::native_ai_forecast::forecast(&s.scene,&s.draw_snapshot,&s.contact_context,s.native_ai_snapshot.as_ref().ok_or("Missing AI")?,s.contact_context.active_team())?;
  println!("{}",serde_json::to_string(&out).map_err(|e|e.to_string())?);
 }else if std::env::args().any(|a|a=="--opening") {
  let opening=ftag_editor::opening_forecast::evaluate(&projected.kickoff,&Default::default())?;
  println!("{}",serde_json::to_string(&opening).map_err(|e|e.to_string())?);
 }else{println!("{}",serde_json::to_string(&projected).map_err(|e|e.to_string())?);}Ok(())
}
