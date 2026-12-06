//! Offline reconstruction of the reported opening round from post-round state.
//! The starting snapshot is reconstructed, not a directly observed capture.
use ftag_editor::{draw_forecast::{Generator,Snapshot},play_calculator::Scene,discipline::Captured,native_ai,roster::Value};
#[derive(serde::Deserialize,serde::Serialize)]
struct Input {scene:Scene,draw_snapshot:Snapshot,contact_context:Captured,native_ai_snapshot:native_ai::Snapshot}
fn get<'a>(v:&'a Value,key:&str)->Result<&'a Value,String>{match v {Value::Object(rows)|Value::Table(rows)=>rows.iter().find(|(k,_)|k==key).map(|(_,v)|v).ok_or(format!("Missing {key}")),_=>Err("Expected object".into())}}
fn num(v:&Value)->Result<f32,String>{if let Value::Number(n)=v {Ok(*n as f32)}else{Err("Expected number".into())}}
fn put(v:&mut Value,key:&str,value:Value)->Result<(),String>{if let Value::Object(rows)|Value::Table(rows)=v {if let Some((_,v))=rows.iter_mut().find(|(k,_)|k==key){*v=value}else{rows.push((key.into(),value));}Ok(())}else{Err("Expected object".into())}}
fn main()->Result<(),String>{
 let mut i:Input=serde_json::from_str(&std::fs::read_to_string("test-output/sobczuk-reply-current.json").map_err(|e|e.to_string())?.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let offset=std::env::args().nth(1).unwrap_or("0".into()).parse::<usize>().unwrap();
 i.draw_snapshot.generator.index=offset as u32;i.draw_snapshot.generator.cursor=offset;
 i.draw_snapshot.history.fill(-1);
 i.native_ai_snapshot.generator=Generator::from_native_seed(i.native_ai_snapshot.generator.seed);
 let private_offset=std::env::args().nth(2).unwrap_or("0".into()).parse::<usize>().unwrap();
 for _ in 0..private_offset {i.native_ai_snapshot.generator.random_sequence(&[0u8],&mut vec![]);}

 for t in &mut i.native_ai_snapshot.teams {t.armed=false;t.action=None;t.sequence_length=None;t.selected_value=None;t.idea=None;}
 let c=&mut i.contact_context;
 c.game.duration=0.;c.game.ball_team_turn=0;
 let turn=c.turn_state.as_mut().unwrap();turn.ball_age=0;turn.skip=[false;2];turn.extra_points=[0;2];
 c.ball_position=[5,2];c.ball_hand=false;c.ball_head=false;
 for team in 0..2 {
  c.restarts[team].turns_remaining=if team==0 {3.}else{0.};
  c.restarts[team].ball_slot=if team==0 {7}else{-1};
  c.restarts[team].first_move=team==0;
  let r=c.restarts[team].roster.as_mut().unwrap();
  for identity in &mut r.active {
   let runtime=identity.runtime.as_mut().unwrap();
   let energy=num(get(&r.players[identity.manage_id as usize],"energy")?)?;
   let pos=get(&runtime.values,"p0")?.clone();
   put(&mut runtime.values,"p",pos.clone())?;put(&mut runtime.values,"turn_p0",pos)?;
   put(&mut runtime.values,"energy",Value::Number(energy as f64))?;
   for (key,v) in [("on",1.),("luck",0.),("offside",0.),("has_ball",if identity.field_id==8 {1.}else{0.}),("team_turn",if team==0 {1.}else{0.})] {put(&mut runtime.values,key,Value::Number(v))?;}
   runtime.patches.retain(|p|p.id=="class_bonus_gk");
   ftag_editor::field_player::update_physics(&mut runtime.values,&i.scene.weather,i.scene.genius_factor as f32,0,&runtime.patches)?;
   let (p,mut n)=ftag_editor::field_projection::project(&runtime.values,ftag_editor::field_projection::Context {
    weather:&i.scene.weather,genius_factor:i.scene.genius_factor as f32,red_cards:0,
    anger_rate:if team==0 {100.}else{50.},recovery_days:0.,wall:false,is_presser:false,
   },&runtime.patches)?;
   let old=&c.players[&identity.field_id]; n.pressing_cache_known=old.pressing_cache_known;
   c.players.insert(identity.field_id,n);
   *i.scene.players.iter_mut().find(|q|q.id==identity.field_id).unwrap()=p;
  }
 }
 i.scene.actor=8;i.scene.ball=8;i.scene.action="pass".into();i.scene.target=[5,4];
 std::fs::write("test-output/sobczuk-reconstructed-start.json",serde_json::to_string_pretty(&i).unwrap()).unwrap();
 for (actor,action,target) in [(8,"pass",[5,4]),(9,"pass",[8,5]),(1,"move",[1,2])] {
  if actor==1 {std::fs::write("test-output/sobczuk-reconstructed-before-keeper-move.json",serde_json::to_string_pretty(&i).unwrap()).unwrap();}
  let p=i.scene.players.iter().find(|p|p.id==actor).unwrap();
  let (s,d,c,step)=ftag_editor::native_ai_adapter::replay(&i.scene,&i.draw_snapshot,&i.contact_context,0,
   &ftag_editor::native_ai_runtime::Operation::Play{native_id:action.into(),origin:[p.x,p.y],target,via:None})?;
  println!("{} {} {:?} {:?}",actor,action,step.outcome,step.draws);
  println!("automatic {} points {:?} duration {}",serde_json::to_string(&step.automatic_moves).unwrap(),c.restarts.each_ref().map(|r|r.turns_remaining),c.game.duration);
  step.native_logic.apply(&mut i.native_ai_snapshot);
  ftag_editor::native_ai_runtime::Resets{state:true,memory:false}.apply(&mut i.native_ai_snapshot);
  i.scene=s;i.draw_snapshot=d;i.contact_context=c;
 }
 std::fs::write("test-output/sobczuk-reconstructed-before-reply.json",serde_json::to_string_pretty(&i).unwrap()).unwrap();
 let mut probe=serde_json::from_str::<Input>(&serde_json::to_string(&i).unwrap()).unwrap();
 for k in 0..3 {
  if k==1 && std::env::var_os("FTAG_REWIND_CAPTURE_AUDIT").is_some() {probe.native_ai_snapshot.generator.index-=4;probe.native_ai_snapshot.generator.cursor-=4;}
  if k==1 {std::fs::write("test-output/sobczuk-reconstructed-after-tackle.json",serde_json::to_string_pretty(&probe).unwrap()).unwrap();}
  if !probe.native_ai_snapshot.teams[1].armed {
   let chosen=ftag_editor::native_ai_controller::advance(&probe.scene,&probe.contact_context,1,&probe.native_ai_snapshot)?;
   println!("selection {} index {} attempts {}",k,chosen.snapshot.generator.index,serde_json::to_string(&chosen.attempts).unwrap());
   println!("last selection raw {:?}",chosen.raw.last());
   if k==1 && std::env::var_os("FTAG_REWIND_CAPTURE_AUDIT").is_some() {probe.native_ai_snapshot.generator.index-=4;probe.native_ai_snapshot.generator.cursor-=4;}
  if k==1 {std::fs::write("test-output/sobczuk-port-after-kick-selection.json",serde_json::to_string_pretty(&chosen.snapshot).unwrap()).unwrap();}
   probe.native_ai_snapshot=chosen.snapshot;
  }
  println!("queue {}",serde_json::to_string(&probe.native_ai_snapshot.teams[1].action).unwrap());
  let cmd=probe.native_ai_snapshot.teams[1].action.as_ref().unwrap().commands[0].clone();
  let ftag_editor::native_ai_runtime::Command::Play{native_id,origin,target,via}=cmd else{unreachable!()};
  let(s,d,c,step)=ftag_editor::native_ai_adapter::replay(&probe.scene,&probe.draw_snapshot,&probe.contact_context,1,&ftag_editor::native_ai_runtime::Operation::Play{native_id,origin,target,via})?;
  step.native_logic.apply(&mut probe.native_ai_snapshot);
  if probe.native_ai_snapshot.teams[1].armed {let t=&mut probe.native_ai_snapshot.teams[1];t.action.as_mut().unwrap().commands.remove(0);t.sequence_length=Some(t.action.as_ref().unwrap().commands.len());t.armed=t.sequence_length!=Some(0);}
  println!("step {} {} state-reset {}",step.name,step.action,step.native_logic.state);
  probe.scene=s;probe.draw_snapshot=d;probe.contact_context=c;
 }
 let f=ftag_editor::native_ai_forecast::forecast(&i.scene,&i.draw_snapshot,&i.contact_context,&i.native_ai_snapshot,1)?;
 for s in &f.steps {println!("{} {} {:?} {:?}",s.name,s.action,s.outcome,s.draws);}
 std::fs::write("test-output/sobczuk-reconstructed-reply.json",serde_json::to_string_pretty(&f).unwrap()).unwrap();
 Ok(())
}
