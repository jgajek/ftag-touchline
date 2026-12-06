//! Actual full-match evidence and optional bounded native shot probes; no game writes.
use ftag_editor::{editor::Session,simulation::{self,State,Rules,Objectives,FirstDecision},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,preparation_advice,
 follow_simulation,match_checkpoint,match_policy::Policy,formation_finishing};
use serde::{Serialize,Deserialize};use std::{io::{self,Read},path::PathBuf,collections::BTreeMap};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Job {case:String,source:Source,strategy:Strategy,requested:Objectives,expected_score:[f32;2],expected_utility:f64,expected_metrics:serde_json::Value,#[serde(default)]full_match:bool,
 #[serde(default)]probe_ordinary_shots:bool}
#[derive(Deserialize)]struct Input {jobs:Vec<Job>}
#[derive(Serialize)]struct Owner {logical_team:u8,manage_id:usize,field_id:u32,name:String,position:[i32;2]}
#[derive(Serialize)]struct Decision {event_index:usize,before_digest:String,after_digest:String,owner_before:Option<Owner>,owner_after:Option<Owner>,
 ball_before:[i32;2],ball_after:[i32;2],head_before:bool,hand_before:bool,finishing:Option<formation_finishing::Profile>,
 #[serde(skip_serializing_if="Option::is_none")] finishing_error:Option<String>,
 points_before:Option<f32>,phase_before:Option<String>,
 finishing_skills:Option<Vec<ftag_editor::movement::FinishingSkillMatchup>>,
 #[serde(skip_serializing_if="Option::is_none")] finishing_skills_error:Option<String>,
 ordinary_shot_probes:Vec<ShotProbe>,events:Vec<simulation::Event>}
#[derive(Serialize)]struct ShotProbe {actor:u32,action:&'static str,target:[i32;2],score_before:[f32;2],
 operation_known:bool,score_after:Option<[f32;2]>,step:Option<ftag_editor::turn_search::Step>,error:Option<String>}
#[derive(Serialize)]struct Row {case:String,score:[f32;2],utility:f64,metrics:[ftag_editor::simulation_metrics::TeamMetrics;2],
 final_digest:String,complete_event_digest:String,full_retained_exact:bool,opening_events_verified:usize,all_events_verified:bool,opening:Vec<Decision>,
 human_actions:BTreeMap<String,usize>,human_outcomes:BTreeMap<String,usize>,ordinary_probes_inspected:usize,source_unchanged:bool}
fn event_bytes(events:&[simulation::Event])->Result<Vec<u8>,String> {serde_json::to_vec(&(events,events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>())).map_err(|e|e.to_string())}
fn owner(state:&State)->Option<Owner> {
 let mut owners=state.contact_context.restarts.iter().enumerate().filter(|(_,r)|r.ball_slot>=0);
 let (side,restart)=owners.next()?;if owners.next().is_some(){return None;}
 let roster=restart.roster.as_ref()?;let active=roster.active.get(restart.ball_slot as usize)?;
 let player=state.scene.players.iter().find(|p|p.id==active.field_id && p.team as usize==side)?;
 Some(Owner{logical_team:state.sides[side],manage_id:active.manage_id as usize,field_id:active.field_id,name:player.name.clone(),position:[player.x,player.y]})
}
fn shot_probe(state:&State,rules:&Rules,actor:u32,action:&'static str,target:[i32;2],score_before:[f32;2])->ShotProbe {
 let choice=FirstDecision::Play{actor,action:action.into(),target,receiver:None};
 match simulation::run_with_first_decision(state,rules,&choice) {
  Err(error)=>ShotProbe{actor,action,target,score_before,operation_known:false,score_after:None,step:None,error:Some(error)},
  Ok(out)=>{
   let known=out.failure.is_none() && out.events.len()==1 && out.events[0].step.actor==Some(actor) && out.events[0].step.action==action;
   let error=out.failure.map(|f|f.message).or_else(||(!known).then(||"Probe did not yield exactly one validated requested operation".into()));
   ShotProbe{actor,action,target,score_before,operation_known:known,score_after:known.then_some(out.score),step:out.events.first().map(|e|e.step.clone()),error}
  }
 }
}
fn run(i:Job)->Result<Row,String> {
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let frozen=match_checkpoint::state_digest(&initial)?;
 let deployed=simulation_search::deploy(&initial,&i.strategy)?;let mut rules=Rules::default();i.strategy.configure_rules(&mut rules);
 let policy=Policy{label:i.strategy.label.clone(),policy:i.strategy.policy.clone(),objectives:i.strategy.objectives,management:i.strategy.management};
 let game=follow_simulation::run(&deployed,&rules,&policy,i.requested,true)?;
 if !game.game.complete || game.game.failure.is_some() {return Err("Declared match remained unknown".into());}
 if game.game.score!=i.expected_score || game.utility!=Some(i.expected_utility) {return Err("Immutable parent/trial score or utility changed".into());}
 let actual=serde_json::to_value(&game.game.metrics[0]).map_err(|e|e.to_string())?;
 for (key,value) in i.expected_metrics.as_object().ok_or("Expected numeric metric map missing")? {
  if actual.get(key)!=Some(value) {return Err(format!("Immutable metric changed: {key}"));}
 }
 let retained=follow_simulation::prepare_to_review(&deployed,&rules,&policy,i.requested)?.review(i.requested)?.evaluation;
 let final_digest=match_checkpoint::state_digest(&game.game.state)?;let events=event_bytes(&game.game.events)?;
 if final_digest!=match_checkpoint::state_digest(&retained.game.state)? || events!=event_bytes(&retained.game.events)?
  || serde_json::to_vec(&(&game.game.metrics,&game.game.cup_result,game.utility,game.game.replays)).unwrap()!=serde_json::to_vec(&(&retained.game.metrics,&retained.game.cup_result,retained.utility,retained.game.replays)).unwrap() {return Err("Full/retained private state or event/metric/forecast replay differs".into());}
 use sha2::{Digest,Sha256};let complete_event_digest=format!("{:x}",Sha256::digest(&events));
 let mut current=deployed;rules.max_decisions=1;let mut index=0;let mut opening=vec![];let mut ordinary_probes_inspected=0;
 while index<game.game.events.len() {
  let event=&game.game.events[index];if !i.full_match && (event.period!=1 || event.minute>24.) {break;}
  if current.contact_context.turn_state.as_ref().is_some_and(|t|t.terminated && t.period==1) {
   current=simulation::start_second_half(&current,&rules)?;
  }
  let before_digest=match_checkpoint::state_digest(&current)?;let owner_before=owner(&current);
  // Descriptive envelopes are optional at transient squad boundaries. Preserve
  // their error without weakening the independent native event/state replay.
  let (finishing,finishing_error)=if event.team==0 {match formation_finishing::analyse(&current) {
   Ok(p)=>(Some(p),None),Err(e)=>(None,Some(e)),
  }}else{(None,None)};
  let (points_before,finishing_skills,finishing_skills_error)=if event.team==0 {
   let side=simulation_search::human_side(&current)?;
   let points=Some(current.contact_context.restarts[side].turns_remaining);
   match ftag_editor::movement::finishing_skill_matchups(&current.scene,&current.contact_context,&current.draw_snapshot,side as u8) {
    Ok(rows)=>(points,Some(rows),None),Err(error)=>(points,None,Some(error)),
   }
  }else{(None,None,None)};
  let phase_before=current.contact_context.restarts.iter().find_map(|r|r.phase.as_ref()).map(|p|p.kind.clone());
  let mut ordinary_shot_probes=vec![];
  if i.probe_ordinary_shots && event.team==0 && ordinary_probes_inspected<64 && phase_before.is_none()
   && !current.contact_context.ball_head && !current.contact_context.ball_hand && points_before.is_some_and(|p|p>0.) {
   if let Some(own)=owner_before.as_ref().filter(|o|o.logical_team==0) {
    let side=simulation_search::human_side(&current)?;
    let mut score_before=[0.;2];
    for physical in 0..2 {score_before[current.sides[physical] as usize]=current.contact_context.restarts[physical].roster.as_ref().ok_or("Missing native probe score roster")?.score;}
    for action in ["precision","power"] {
     if ordinary_probes_inspected>=64 {break;}
     ordinary_shot_probes.push(shot_probe(&current,&rules,own.field_id,action,[if side==0 {11}else{0},3],score_before));
     ordinary_probes_inspected+=1;
    }
   }
  }
  let out=if event.team==0 {simulation::run_with_first_decision(&current,&rules,&FirstDecision::from_step(&event.step)?)?}else{simulation::run(&current,&rules)?};
  if out.failure.is_some() || out.events.is_empty() || index+out.events.len()>game.game.events.len() || event_bytes(&out.events)?!=event_bytes(&game.game.events[index..index+out.events.len()])? {return Err(format!("Actual opening decision replay differs at event {index}"));}
  if before_digest!=match_checkpoint::state_digest(&current)? {return Err("Opening inspection mutated checkpoint".into());}
  let count=out.events.len();let next=out.state;
  opening.push(Decision{event_index:index,before_digest,after_digest:match_checkpoint::state_digest(&next)?,owner_before,owner_after:owner(&next),
   ball_before:current.contact_context.ball_position,ball_after:next.contact_context.ball_position,head_before:current.contact_context.ball_head,hand_before:current.contact_context.ball_hand,finishing,finishing_error,
   points_before,phase_before,finishing_skills,finishing_skills_error,ordinary_shot_probes,events:out.events});
  index+=count;current=next;
 }
 let mut human_actions=BTreeMap::new();let mut human_outcomes=BTreeMap::new();
 for e in game.game.events.iter().filter(|e|e.team==0) {*human_actions.entry(e.step.action.clone()).or_default()+=1;*human_outcomes.entry(e.step.outcome.clone()).or_default()+=1;}
 let source_unchanged=frozen==match_checkpoint::state_digest(&initial)? && session.save.bytes==bytes && std::fs::read(&i.source.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Possession audit changed source".into());}
 let all_events_verified=index==game.game.events.len();
 if i.full_match && !all_events_verified {return Err("Full declared trajectory was not verified".into());}
 if i.full_match && match_checkpoint::state_digest(&current)?!=final_digest {return Err("Full step replay differs from the original private final state".into());}
 Ok(Row{case:i.case,score:game.game.score,utility:game.utility.unwrap(),metrics:game.game.metrics,final_digest,complete_event_digest,full_retained_exact:true,opening_events_verified:index,all_events_verified,opening,human_actions,human_outcomes,ordinary_probes_inspected,source_unchanged})
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if input.jobs.is_empty() || input.jobs.len()>4 {return Err("Declare one to four immutable trajectory audits".into());}
 let rows=input.jobs.into_iter().map(run).collect::<Result<Vec<_>,String>>()?;println!("{}",serde_json::to_string(&rows).map_err(|e|e.to_string())?);Ok(())
}
