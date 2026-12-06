//! Source-bound substitution prefixes; no save or live process is changed.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives,State,FirstDecision},
 simulation_save as save,simulation_context::MatchContext,simulation_adversarial::Strategy,
 simulation_search,preparation_advice,follow_simulation,match_policy::{self,Policy,Clubs},match_checkpoint};
use serde::Deserialize;use std::{path::PathBuf,io::{self,Read}};
fn portable<T:serde::Serialize>(v:&T)->serde_json::Value {
 serde_json::from_str(&serde_json::to_string(v).unwrap()).unwrap()
}
#[derive(Deserialize)]struct Source{path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input{source:Source,strategy:Strategy,requested:Objectives,
 expected_initial:String,expected_deployed:String,expected_events:Vec<serde_json::Value>,begin:usize,count:usize}
fn frame(state:&State,plan:&Policy)->Result<serde_json::Value,String>{
 let side=simulation_search::human_side(state)?;
 let text=|i:usize,key:&str|->Result<String,String>{state.contact_context.restarts[i].roster.as_ref()
  .and_then(|r|r.team_fields.iter().find(|(k,_)|k==key))
  .and_then(|(_,v)|if let ftag_editor::roster::Value::Text(s)=v {Some(s.clone())} else {None}).ok_or("Missing club".into())};
 let clubs=Clubs{human:text(side,"name")?,opponent:text(1-side,"name")?,human_country:Some(text(side,"country")?),opponent_country:Some(text(1-side,"country")?)};
 let digest=match_checkpoint::state_digest(state)?;
 let advice=match_policy::evaluate(&state.scene,&state.draw_snapshot,&state.contact_context,plan,&clubs,
  state.native_ai_snapshot.as_ref().ok_or("Missing AI")?,true);
 if digest!=match_checkpoint::state_digest(state)? {return Err("Inspection mutated frame".into());}
 Ok(serde_json::json!({"digest":digest,"state":state,"advice":advice}))
}
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if (v.count==0 && v.begin!=0) || v.count>10 || v.begin+v.count>v.expected_events.len(){return Err("Invalid chain bounds".into());}
 let bytes=std::fs::read(&v.source.path).map_err(|e|e.to_string())?;let session=Session::open(v.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&session,v.source.teams,v.source.seeds,
  save::Preparation::Saved,&v.source.context,None,v.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;
 if match_checkpoint::state_digest(&initial)?!=v.expected_initial{return Err("Initial state differs".into());}
 let deployed=simulation_search::deploy(&initial,&v.strategy)?;
 if match_checkpoint::state_digest(&deployed)?!=v.expected_deployed{return Err("Deployed state differs".into());}
 let mut rules=Rules::default();v.strategy.configure_rules(&mut rules);
 let plan=Policy{label:v.strategy.label.clone(),policy:v.strategy.policy.clone(),objectives:v.strategy.objectives,management:v.strategy.management};
 if v.begin==0 && v.count==0 {
  let captured=frame(&deployed,&plan)?;
  if std::fs::read(&v.source.path).map_err(|e|e.to_string())?!=bytes {return Err("Source save changed".into());}
  println!("{}",serde_json::json!({"frames":[captured],"expected_deployment_exact":true,"source_unchanged":true}));return Ok(());
 }
 let prefix=follow_simulation::run(&deployed,&Rules{max_decisions:v.begin,..rules.clone()},&plan,v.requested,true)?;
 if portable(&prefix.game.events)!=serde_json::Value::Array(v.expected_events[..v.begin].to_vec()) {
  let actual=portable(&prefix.game.events);
  for (i,(a,b)) in actual.as_array().unwrap().iter().zip(&v.expected_events).enumerate() {if a!=b {eprintln!("{}",serde_json::json!({"first_different":i,"actual":a,"expected":b}));break;}}
  return Err("Prefix events differ".into());
 }
 let mut state=prefix.game.state;let mut frames=vec![frame(&state,&plan)?];
 for i in v.begin..v.begin+v.count {
  let choice=serde_json::from_value(v.expected_events[i]["step"]["substitution_choice"].clone()).map_err(|e|e.to_string())?;
  let next=ftag_editor::simulation::run_with_first_decision(&state,&Rules{max_decisions:1,..rules.clone()},&FirstDecision::Substitute{choice})?;
  if next.failure.is_some() || next.events.len()!=1 || portable(&next.events[0])!=v.expected_events[i] {return Err("Substitution event differs".into());}
  state=next.state;frames.push(frame(&state,&plan)?);
 }
 let independent=follow_simulation::run(&deployed,&Rules{max_decisions:v.begin+v.count,..rules},&plan,v.requested,true)?;
 if portable(&independent.game.events)!=serde_json::Value::Array(v.expected_events[..v.begin+v.count].to_vec())
  || match_checkpoint::state_digest(&independent.game.state)?!=match_checkpoint::state_digest(&state)? {return Err("Independent Follow prefix differs".into());}
 if std::fs::read(&v.source.path).map_err(|e|e.to_string())?!=bytes || session.save.bytes!=bytes {return Err("Source save changed".into());}
 println!("{}",serde_json::json!({"frames":frames,"prefix_events_exact":true,"independent_follow_private_state_exact":true,"source_unchanged":true}));Ok(())
}
