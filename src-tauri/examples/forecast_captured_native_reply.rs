//! Offline full native reply audit; never accesses the running process.
use ftag_editor::{native_ai,native_ai_runtime::Operation};
use std::io::{self,Read};
#[derive(serde::Serialize,serde::Deserialize)]
struct Input {scene:ftag_editor::play_calculator::Scene,
 draw_snapshot:ftag_editor::draw_forecast::Snapshot,
 contact_context:ftag_editor::discipline::Captured,native_ai_snapshot:native_ai::Snapshot,
 execution_snapshot:Option<ftag_editor::match_execution::Snapshot>}
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let mut i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if let Some(packet)=i.execution_snapshot.take() {i.contact_context=packet.restore(&i.contact_context)?;}
 let args: Vec<_> = std::env::args().collect();
 if args.iter().any(|a|a=="--audit-decision") {
  let side=i.contact_context.restarts.iter().find_map(|r|r.phase.as_ref())
   .map_or_else(||i.contact_context.active_team(),|p|p.active_team);
  let decision=ftag_editor::native_ai_controller::advance_audited(
   &i.scene,&i.contact_context,side,&i.native_ai_snapshot)?;
  println!("{}",serde_json::json!({"snapshot":decision.snapshot,
   "attempts":decision.attempts,"audit":decision.audit,"raw":decision.raw}));
  return Ok(());
 }
 if args.iter().any(|a|a=="--after-halftime") {
  let state=ftag_editor::simulation::State {scene:i.scene,draw_snapshot:i.draw_snapshot,
   contact_context:i.contact_context,native_ai_snapshot:Some(i.native_ai_snapshot),
   zero_time_passes:0,manager_motivation:None,cup:None,sides:[0,1]};
  let next=ftag_editor::simulation::start_second_half(&state,&Default::default())?;
  i=Input {scene:next.scene,draw_snapshot:next.draw_snapshot,contact_context:next.contact_context,
   native_ai_snapshot:next.native_ai_snapshot.ok_or("Halftime lost native AI state")?,execution_snapshot:None};
 }
 if let Some(k) = args.iter().position(|a|a=="--after-penalty-cell") {
  let cell=args.get(k+1).ok_or("Missing penalty cell")?.parse::<u8>().map_err(|e|e.to_string())?;
  let side=i.contact_context.restarts.iter().find_map(|r|r.phase.as_ref())
   .ok_or("No captured penalty phase")?.active_team;
  let (s,d,c,step)=ftag_editor::native_ai_adapter::replay(&i.scene,&i.draw_snapshot,&i.contact_context,
   side,&Operation::PenaltyCell{cell})?;
  step.native_logic.apply(&mut i.native_ai_snapshot);
  i.scene=s;i.draw_snapshot=d;i.contact_context=c;
 }
 if let Some(k) = args.iter().position(|a|a=="--after-skip-setup") {
  let restart = args.get(k+1).ok_or("Missing restart kind")?.clone();
  let side = i.contact_context.restarts.iter().find_map(|r| r.phase.as_ref())
   .ok_or("No captured restart phase")?.active_team;
  let (s,d,c,step)=ftag_editor::native_ai_adapter::replay(&i.scene,&i.draw_snapshot,&i.contact_context,
   side,&Operation::SkipSetup{restart})?;
  step.native_logic.apply(&mut i.native_ai_snapshot);
  ftag_editor::native_ai_runtime::Resets{state:true,memory:false}.apply(&mut i.native_ai_snapshot);
  i.scene=s;i.draw_snapshot=d;i.contact_context=c;
 }
 if let Some(k) = args.iter().position(|a|a=="--after-play") {
  let id = args.get(k+1).ok_or("Missing actor")?.parse::<u32>().map_err(|e|e.to_string())?;
  let action = args.get(k+2).ok_or("Missing action")?;
  let x = args.get(k+3).ok_or("Missing target x")?.parse::<i32>().map_err(|e|e.to_string())?;
  let y = args.get(k+4).ok_or("Missing target y")?.parse::<i32>().map_err(|e|e.to_string())?;
  let p=i.scene.players.iter().find(|p|p.id==id).ok_or("Missing actor")?;
  let (s,d,c,step)=ftag_editor::native_ai_adapter::replay(&i.scene,&i.draw_snapshot,&i.contact_context,
   p.team,&Operation::Play{native_id:action.clone(),origin:[p.x,p.y],target:[x,y],via:None})?;
  eprintln!("Human action: {}",serde_json::to_string(&step).map_err(|e|e.to_string())?);
  step.native_logic.apply(&mut i.native_ai_snapshot);
  ftag_editor::native_ai_runtime::Resets{state:true,memory:false}.apply(&mut i.native_ai_snapshot);
  i.scene=s;i.draw_snapshot=d;i.contact_context=c;
 }
 if std::env::args().any(|a|a=="--after-selected-pass-and-end-turn") {
  let p=i.scene.players.iter().find(|p|p.id==i.scene.actor).ok_or("Missing actor")?;
  let (s,d,c,step)=ftag_editor::native_ai_adapter::replay(&i.scene,&i.draw_snapshot,&i.contact_context,
   p.team,&Operation::Play{native_id:"pass".into(),origin:[p.x,p.y],target:i.scene.target,via:None})?;
  step.native_logic.apply(&mut i.native_ai_snapshot);
  i.scene=s;i.draw_snapshot=d;i.contact_context=c;
 }
 if std::env::args().any(|a|a=="--after-selected-pass-and-end-turn"||a=="--after-end-turn") {
  let (s,d,c,step)=ftag_editor::native_ai_adapter::replay(&i.scene,&i.draw_snapshot,&i.contact_context,
   i.contact_context.active_team(),&Operation::EndTurn)?;
  step.native_logic.apply(&mut i.native_ai_snapshot);
  ftag_editor::native_ai_runtime::Resets{state:true,memory:false}.apply(&mut i.native_ai_snapshot);
  i.scene=s;i.draw_snapshot=d;i.contact_context=c;
 }
 if args.iter().any(|a|a=="--only-replay") {
  println!("{}",serde_json::to_string(&i).map_err(|e|e.to_string())?);
  return Ok(());
 }
 let side=i.native_ai_snapshot.teams.iter().position(|t|t.automatic).ok_or("No automatic team")? as u8;
 let f=ftag_editor::native_ai_forecast::forecast(&i.scene,&i.draw_snapshot,&i.contact_context,&i.native_ai_snapshot,side)?;
 println!("{}",serde_json::to_string(&f).map_err(|e|e.to_string())?);Ok(())
}
