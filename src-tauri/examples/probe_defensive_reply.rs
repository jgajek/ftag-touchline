//! Declared short defensive choices, then the unchanged native opponent turn.
//! Every branch starts from an exactly replayed private match checkpoint.
use ftag_editor::{editor::Session,simulation::{self,State,Rules,FirstDecision,Event},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,preparation_advice,
 match_checkpoint,simulation_metrics,match_policy::{self,Policy,Clubs}};
use serde::{Deserialize,Serialize};use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Replay {event_index:usize,before_digest:String,after_digest:String,expected_events:serde_json::Value,choice:Option<FirstDecision>}
#[derive(Deserialize)]struct Trial {name:String,choices:Vec<FirstDecision>}
#[derive(Deserialize)]struct Input {source:Source,strategy:Strategy,replay:Vec<Replay>,root_index:usize,root_digest:String,trials:Vec<Trial>}
#[derive(Serialize)]struct Outcome {name:String,complete:bool,failure:Option<String>,events:Vec<Event>,score:[f32;2],
 metrics:[simulation_metrics::TeamMetrics;2],forecasts:usize,final_digest:String}
#[derive(Serialize)]struct Output {root_index:usize,root_digest:String,scene:ftag_editor::play_calculator::Scene,
 original:match_policy::Advice,trials:Vec<Outcome>,source_unchanged:bool}
fn active(s:&State)->u8 {s.contact_context.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||s.contact_context.active_team(),|p|p.active_team)}
fn run_trial(root:&State,rules:&Rules,trial:Trial)->Result<Outcome,String> {
 let mut state=root.clone();let mut events=vec![];let mut failure=None;let mut forecasts=0;let mut xp=[0.;2];
 for choice in trial.choices {
  if state.sides[active(&state) as usize]!=0 {failure=Some("Declared human path already ended".into());break;}
  match simulation::run_with_first_decision(&state,rules,&choice) {
   Err(error)=>{failure=Some(error);break;},
   Ok(out)=>{forecasts+=out.replays;for (i,m) in out.metrics.iter().enumerate(){xp[i]+=m.positional_xp;}events.extend(out.events);state=out.state;if let Some(error)=out.failure {failure=Some(error.message);break;}},
  }
 }
 // Close unused human points explicitly. Then inspect one actual native turn,
 // stopping at the next human decision; no substitute opposing planner is used.
 if failure.is_none() && state.sides[active(&state) as usize]==0 {
  let side=simulation_search::human_side(&state)?;
  let keeper=state.scene.players.iter().find(|p|p.team as usize==side && p.goalkeeper.unwrap_or(matches!(p.class.as_str(),"G"|"GK"))).ok_or("Missing human goalkeeper")?;
  let choice=FirstDecision::Play{actor:keeper.id,action:"end_turn".into(),target:[keeper.x,keeper.y],receiver:None};
  match simulation::run_with_first_decision(&state,rules,&choice) {
   Err(error)=>failure=Some(error),
   Ok(out)=>{forecasts+=out.replays;for (i,m) in out.metrics.iter().enumerate(){xp[i]+=m.positional_xp;}events.extend(out.events);state=out.state;if let Some(error)=out.failure {failure=Some(error.message);}},
  }
 }
 let mut native_steps=0;
 while failure.is_none() && state.sides[active(&state) as usize]!=0 {
  if state.contact_context.turn_state.as_ref().is_some_and(|t|t.terminated) {break;}
  if native_steps>=12 {failure=Some("Native turn exceeded declared twelve-decision bound".into());break;}
  let out=simulation::run(&state,rules)?;native_steps+=1;forecasts+=out.replays;for (i,m) in out.metrics.iter().enumerate(){xp[i]+=m.positional_xp;}
  if out.events.is_empty() {failure=Some("Native continuation produced no event".into());break;}
  events.extend(out.events);state=out.state;if let Some(error)=out.failure {failure=Some(error.message);}
 }
 let mut metrics=simulation_metrics::between(root,&state)?;for i in 0..2 {metrics[i].positional_xp=xp[i];}
 Ok(Outcome{name:trial.name,complete:failure.is_none(),failure,events,score:simulation::score(&state),
  metrics,forecasts,final_digest:match_checkpoint::state_digest(&state)?})
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if i.trials.is_empty() || i.trials.len()>12 || i.trials.iter().any(|t|t.choices.len()>3) {return Err("Declare at most twelve paths of at most three human decisions".into());}
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let source=Session::open(i.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&source,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let mut current=simulation_search::deploy(&initial,&i.strategy)?;
 let mut rules=Rules{max_decisions:1,..Default::default()};i.strategy.configure_rules(&mut rules);
 for e in i.replay {
  if current.contact_context.turn_state.as_ref().is_some_and(|t|t.terminated && t.period==1) {current=simulation::start_second_half(&current,&rules)?;}
  if match_checkpoint::state_digest(&current)?!=e.before_digest {return Err(format!("Replay before checkpoint differs at {}",e.event_index));}
  let next=match e.choice {Some(c)=>simulation::run_with_first_decision(&current,&rules,&c)?,None=>simulation::run(&current,&rules)?};
  // Round-trip through the wire representation: to_value promotes f32 contact
  // rolls to f64, whereas the original JSON encodes the shortest f32 decimal.
  let wire:serde_json::Value=serde_json::from_slice(&serde_json::to_vec(&next.events).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
  if next.failure.is_some() || wire!=e.expected_events || match_checkpoint::state_digest(&next.state)?!=e.after_digest {return Err(format!("Original native event replay differs at {}",e.event_index));}
  current=next.state;
 }
 let digest=match_checkpoint::state_digest(&current)?;if digest!=i.root_digest {return Err("Declared private defensive root differs".into());}
 let side=simulation_search::human_side(&current)?;
 let text=|side:usize,key:&str|current.contact_context.restarts[side].roster.as_ref().and_then(|r|r.team_fields.iter().find(|(k,_)|k==key)).and_then(|(_,v)|match v.as_value(){ftag_editor::roster::Value::Text(s)=>Some(s.as_str()),_=>None}).unwrap_or("Unknown").to_string();
 let clubs=Clubs{human:text(side,"name"),opponent:text(1-side,"name"),human_country:Some(text(side,"country")),opponent_country:Some(text(1-side,"country"))};
 let policy=Policy{label:i.strategy.label.clone(),policy:i.strategy.policy.clone(),objectives:i.strategy.objectives,management:i.strategy.management};
 let original=match_policy::evaluate(&current.scene,&current.draw_snapshot,&current.contact_context,&policy,&clubs,current.native_ai_snapshot.as_ref().ok_or("Missing native AI")?,current.zero_time_passes<2)?;
 let mut trials=vec![];for trial in i.trials {trials.push(run_trial(&current,&rules,trial)?);}
 let source_unchanged=digest==match_checkpoint::state_digest(&current)? && source.save.bytes==bytes && std::fs::read(&i.source.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Defensive probe changed immutable source".into());}
 println!("{}",serde_json::to_string(&Output{root_index:i.root_index,root_digest:digest,scene:current.scene,original,trials,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
