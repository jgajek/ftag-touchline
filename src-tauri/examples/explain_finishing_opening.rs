//! Replay private opening decisions and inspect actual pre-shot states.
use ftag_editor::{editor::Session,simulation::{self,State,Rules,Objectives,FirstDecision},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,preparation_advice,
 follow_simulation,match_checkpoint,match_policy::Policy,formation_finishing};
use serde::{Serialize,Deserialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]
struct Input {source:Source,strategy:Strategy,requested:Objectives,expected_digest:String}
#[derive(Serialize)]
struct Probe {action:String,score:[f32;2],metrics:[ftag_editor::simulation_metrics::TeamMetrics;2],failure:Option<ftag_editor::simulation_failure::Failure>,
 events:Vec<simulation::Event>,after_digest:String,same_primary_rng_as_chosen:bool,same_ai_generator_as_chosen:bool}
#[derive(Serialize)]
struct Shot {event_index:usize,before_digest:String,profile:formation_finishing::Profile,free_kick:bool,wall_tiles:Vec<[i32;2]>,phase:serde_json::Value,probes:Vec<Probe>}
#[derive(Serialize)]
struct Output {game:follow_simulation::Evaluation,final_digest:String,opening_events_verified:usize,shots:Vec<Shot>,source_unchanged:bool}
fn event_bytes(events:&[simulation::Event])->Result<Vec<u8>,String> {
 serde_json::to_vec(&(events,events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>())).map_err(|e|e.to_string())
}
fn replay(state:&State,strategy:&Strategy,weights:Objectives)->Result<follow_simulation::Evaluation,String> {
    let deployed=simulation_search::deploy(state,strategy)?;
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let plan=Policy{label:strategy.label.clone(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
    let direct=follow_simulation::run(&deployed,&rules,&plan,weights,true)?;
    if !direct.game.complete || direct.game.failure.is_some() {return Err("Independent recommendation did not complete".into());}
    let retained=follow_simulation::prepare_to_review(&deployed,&rules,&plan,weights)?.review(weights)?.evaluation;
    let events=|e:&follow_simulation::Evaluation|serde_json::to_vec(&(&e.game.events,
        e.game.events.iter().map(|x|(&x.step.native_logic,x.step.saved_shots)).collect::<Vec<_>>(),&e.game.metrics,e.utility,e.game.replays)).map_err(|e|e.to_string());
    if match_checkpoint::state_digest(&direct.game.state)?!=match_checkpoint::state_digest(&retained.game.state)?
        || events(&direct)?!=events(&retained)? {return Err("Selected private state/events/metrics/utility/forecast replay differs".into());}
    Ok(direct)
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let frozen=match_checkpoint::state_digest(&initial)?;
 let game=replay(&initial,&i.strategy,i.requested)?;let final_digest=match_checkpoint::state_digest(&game.game.state)?;
 if final_digest!=i.expected_digest {return Err("Old complete private golden changed".into());}
 let mut current=simulation_search::deploy(&initial,&i.strategy)?;let mut rules=Rules{max_decisions:1,..Default::default()};i.strategy.configure_rules(&mut rules);
 let mut index=0;let mut shots=vec![];
 while index<game.game.events.len() {
  let event=&game.game.events[index];if event.period!=1 || event.minute>24. {break;}
  let before_digest=match_checkpoint::state_digest(&current)?;
  let out=if event.team==0 {simulation::run_with_first_decision(&current,&rules,&FirstDecision::from_step(&event.step)?)?}else{simulation::run(&current,&rules)?};
  if out.failure.is_some() || out.events.is_empty() || index+out.events.len()>game.game.events.len()
   || event_bytes(&out.events)?!=event_bytes(&game.game.events[index..index+out.events.len()])? {return Err(format!("Opening replay differs at event {index}"));}
  if event.team==0 && matches!(event.step.action.as_str(),"precision"|"power") {
   if out.events.len()!=1 {return Err("Shot inspection needs one actual human operation".into());}
   let side=simulation_search::human_side(&current)?;
   let profile=formation_finishing::analyse(&current)?;
   let mut probes=vec![];
   for action in ["precision","power"] {
    let choice=FirstDecision::Play{actor:event.step.actor.ok_or("Shot actor missing")?,action:action.into(),target:event.step.target,receiver:None};
    let result=simulation::run_with_first_decision(&current,&rules,&choice)?;
    let same_primary_rng_as_chosen=serde_json::to_vec(&result.state.draw_snapshot).unwrap()==serde_json::to_vec(&out.state.draw_snapshot).unwrap();
    let same_ai_generator_as_chosen=serde_json::to_vec(&result.state.native_ai_snapshot.as_ref().map(|s|&s.generator)).unwrap()==serde_json::to_vec(&out.state.native_ai_snapshot.as_ref().map(|s|&s.generator)).unwrap();
    probes.push(Probe{action:action.into(),score:result.score,metrics:result.metrics,failure:result.failure,events:result.events,after_digest:match_checkpoint::state_digest(&result.state)?,same_primary_rng_as_chosen,same_ai_generator_as_chosen});
   }
   shots.push(Shot{event_index:index,before_digest:before_digest.clone(),profile,free_kick:current.contact_context.restarts[side].free_kick,
    wall_tiles:current.contact_context.walls[1-side].clone(),phase:serde_json::to_value(&current.contact_context.restarts[side].phase).unwrap(),probes});
  }
  if before_digest!=match_checkpoint::state_digest(&current)? {return Err("Opening probe mutated its checkpoint".into());}
  index+=out.events.len();current=out.state;
 }
 let source_unchanged=frozen==match_checkpoint::state_digest(&initial)? && session.save.bytes==bytes && std::fs::read(&i.source.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Opening inspection changed source".into());}
 println!("{}",serde_json::to_string(&Output{game,final_digest,opening_events_verified:index,shots,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
