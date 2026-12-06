//! Read-only replay of a captured kickoff (or interval before side switching).
use std::io::{self,Read};
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let value:serde_json::Value=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 // Deserialize State directly: flatten buffers object keys as strings, which
 // loses serde_json's numeric-key handling for captured field-player maps.
 let mut initial:ftag_editor::simulation::State=serde_json::from_value(value.clone()).map_err(|e|e.to_string())?;
 let rules:ftag_editor::simulation::Rules=if value["rules"].is_null(){Default::default()}else{serde_json::from_value(value["rules"].clone()).map_err(|e|e.to_string())?};
 if !value["execution_snapshot"].is_null(){
  let packet:ftag_editor::match_execution::Snapshot=serde_json::from_value(value["execution_snapshot"].clone()).map_err(|e|e.to_string())?;
  initial.contact_context=packet.restore(&initial.contact_context)?;
 }
 let human=initial.draw_snapshot.human.iter().position(|h|*h).ok_or("Missing human side")?;
 initial.sides=if human==0 {[0,1]}else{[1,0]};
 let before=ftag_editor::match_checkpoint::state_digest(&initial)?;
 let state=if ftag_editor::halftime_advice::is_halftime(&initial.contact_context){
  ftag_editor::simulation::start_second_half(&initial,&rules)?
 }else{initial.clone()};
 let result=ftag_editor::opening_forecast::evaluate(&state,&rules)?;
 assert_eq!(before,ftag_editor::match_checkpoint::state_digest(&initial)?);
 println!("{}",serde_json::to_string_pretty(&result).map_err(|e|e.to_string())?);Ok(())
}
