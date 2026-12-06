//! Offline full native reply audit; never accesses the running process.
use ftag_editor::{native_ai,native_ai_runtime::Operation};
use std::io::{self,Read};
#[derive(serde::Serialize,serde::Deserialize)]
struct Input {scene:ftag_editor::play_calculator::Scene,
 draw_snapshot:ftag_editor::draw_forecast::Snapshot,
 contact_context:ftag_editor::discipline::Captured,native_ai_snapshot:native_ai::Snapshot,
 #[serde(default,skip_serializing_if="Option::is_none")]
 execution:Option<ftag_editor::match_execution::Snapshot>,
 #[serde(default,skip_serializing_if="Option::is_none")]
 manager_motivation:Option<ftag_editor::match_motivation::Context>}
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let mut i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if let Some(packet)=i.execution.take() {i.contact_context=packet.restore(&i.contact_context)?;}
 let args: Vec<_> = std::env::args().collect();
 let retain_execution=args.iter().any(|a|a=="--execution-packet");
 if args.iter().any(|a|a=="--after-halftime") {
  let state=ftag_editor::simulation::State {scene:i.scene,draw_snapshot:i.draw_snapshot,
   contact_context:i.contact_context,native_ai_snapshot:Some(i.native_ai_snapshot),
   zero_time_passes:0,manager_motivation:i.manager_motivation,cup:None,sides:[0,1]};
  let next=ftag_editor::simulation::start_second_half(&state,&Default::default())?;
  i=Input {scene:next.scene,draw_snapshot:next.draw_snapshot,contact_context:next.contact_context,
   native_ai_snapshot:next.native_ai_snapshot.ok_or("Halftime lost native AI state")?,execution:None,
   manager_motivation:next.manager_motivation};
 }
 if let Some(k)=args.iter().position(|a|a=="--after-manager-close") {
  let side=args.get(k+1).ok_or("Missing manager side")?.parse::<usize>().map_err(|e|e.to_string())?;
  if side>1 {return Err("Invalid manager side".into());}
  i.contact_context.synchronize_roster(&i.scene)?;
  for r in &mut i.contact_context.restarts {r.roster.as_mut().ok_or("Missing manager roster")?.save_team(false)?;}
  let clock=i.contact_context.turn_state.as_ref().ok_or("Missing manager clock")?;
  let time=ftag_editor::roster::time_position(i.contact_context.game.duration,clock.duration_base,45.)?;
  i.contact_context.restarts[side].roster.as_mut().unwrap().confirm_manual_substitutions(time)?;
  for r in &mut i.contact_context.restarts {
   let r=r.roster.as_mut().unwrap();
   let ftag_editor::roster::Value::Object(fields)=&mut r.replacement else {return Err("Missing manager replacement object".into());};
   let Some((_,ftag_editor::roster::Value::Object(backups)))=fields.iter().find(|(k,_)|k=="backup") else {return Err("Missing manager backups".into());};
   let index=backups.len().checked_sub(1).ok_or("Missing manager backup")?;
   let (_,required)=fields.iter_mut().find(|(k,_)|k=="required").ok_or("Missing publication counter")?;
   *required=ftag_editor::roster::Value::Number(index as f64);
  }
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
  if retain_execution {i.execution=Some(ftag_editor::match_execution::Snapshot::capture(&i.contact_context)?);}
  println!("{}",serde_json::to_string(&i).map_err(|e|e.to_string())?);
  return Ok(());
 }
 let side=i.native_ai_snapshot.teams.iter().position(|t|t.automatic).ok_or("No automatic team")? as u8;
 let f=ftag_editor::native_ai_forecast::forecast(&i.scene,&i.draw_snapshot,&i.contact_context,&i.native_ai_snapshot,side)?;
 if retain_execution {
  #[derive(serde::Serialize)]
  struct Output<'a> {#[serde(flatten)] forecast:&'a ftag_editor::native_ai_forecast::Forecast,
   execution:ftag_editor::match_execution::Snapshot,
   #[serde(skip_serializing_if="Option::is_none")]
   manager_motivation:&'a Option<ftag_editor::match_motivation::Context>}
  let out=Output {execution:ftag_editor::match_execution::Snapshot::capture(&f.contact_context)?,forecast:&f,
   manager_motivation:&i.manager_motivation};
  println!("{}",serde_json::to_string(&out).map_err(|e|e.to_string())?);return Ok(());
 }
 println!("{}",serde_json::to_string(&f).map_err(|e|e.to_string())?);Ok(())
}
