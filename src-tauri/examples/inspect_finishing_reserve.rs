//! Compare a soft finishing-repertoire prior with unchanged native proposals.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,simulation_context::MatchContext,
 simulation_adversarial::Strategy,simulation_search,preparation_advice,formation_attack,movement,match_checkpoint,
 follow_simulation,match_policy::Policy};
use serde::{Serialize,Deserialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]
struct Input {source:Source,strategy:Strategy,expected_native:serde_json::Value,#[serde(default)] replay:bool,requested:Objectives}
#[derive(Serialize)]
struct Trial {kind:&'static str,strategy:Strategy,evaluation:follow_simulation::Evaluation,private_digest:String,replay_exact:bool}
#[derive(Serialize)]
struct Output {native:formation_attack::Report,duties:formation_attack::Report,reserve:Vec<(usize,movement::FinishingReserve)>,
 changed:bool,trials:Vec<Trial>,source_unchanged:bool,elapsed_ms:f64}
fn run(initial:&State,strategy:&Strategy,weights:Objectives,kind:&'static str)->Result<Trial,String> {
 let deployed=simulation_search::deploy(initial,strategy)?;let mut rules=Rules::default();strategy.configure_rules(&mut rules);
 let plan=Policy{label:strategy.label.clone(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
 let evaluation=follow_simulation::run(&deployed,&rules,&plan,weights,true)?;
 let private_digest=match_checkpoint::state_digest(&evaluation.game.state)?;
 let replay_exact=if evaluation.game.complete && evaluation.game.failure.is_none() {
  let retained=follow_simulation::prepare_to_review(&deployed,&rules,&plan,weights)?.review(weights)?.evaluation;
  let bytes=|e:&follow_simulation::Evaluation|serde_json::to_vec(&(&e.game.events,
   e.game.events.iter().map(|x|(&x.step.native_logic,x.step.saved_shots)).collect::<Vec<_>>(),&e.game.metrics,&e.game.cup_result,e.utility,e.game.replays)).map_err(|e|e.to_string());
  if private_digest!=match_checkpoint::state_digest(&retained.game.state)? || bytes(&evaluation)?!=bytes(&retained)? {return Err("Completed full/retained private replay differs".into());}true
 }else{if evaluation.utility.is_some() {return Err("Unknown outcome has a score".into());}false};
 Ok(Trial{kind,strategy:strategy.clone(),evaluation,private_digest,replay_exact})
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let frozen=match_checkpoint::state_digest(&state)?;
 let before=simulation_search::deploy(&state,&i.strategy)?;let original=match_checkpoint::state_digest(&before)?;let start=std::time::Instant::now();
 let side=simulation_search::human_side(&before)?;let roster=before.contact_context.restarts[side].roster.as_ref().ok_or("Missing reserve identities")?;
 let reserve=movement::finishing_reserves(&before.scene,&before.contact_context,&before.draw_snapshot,side as u8)?.into_iter().map(|p|{
  let id=roster.active.iter().find(|m|m.field_id==p.actor).ok_or("Missing reserve actor")?.manage_id as usize;Ok((id,p))
 }).collect::<Result<Vec<_>,String>>()?;
 let native=formation_attack::propose(&state,&i.strategy,1)?;let duties=formation_attack::propose_duty_aware(&state,&i.strategy,1)?;
 let native_value:serde_json::Value=serde_json::from_str(&serde_json::to_string(&native.proposals).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
 if native_value!=i.expected_native {return Err("Legacy native proposals changed".into());}
 let key=|r:&formation_attack::Report|r.proposals.first().map(|p|{let s=&p.strategy;serde_json::to_vec(&(&s.policy,s.objectives,s.management,&s.talks,&s.lineup,&s.edits)).map_err(|e|e.to_string())}).transpose();
 let changed=key(&native)?!=key(&duties)?;let elapsed_ms=start.elapsed().as_secs_f64()*1000.;let mut trials=vec![];
 if i.replay {
  trials.push(run(&state,&i.strategy,i.requested,"parent")?);
  if let Some(p)=native.proposals.first() {trials.push(run(&state,&p.strategy,i.requested,"native")?);}
  if changed {if let Some(p)=duties.proposals.first() {trials.push(run(&state,&p.strategy,i.requested,"duties")?);}}
 }
 let source_unchanged=frozen==match_checkpoint::state_digest(&state)? && original==match_checkpoint::state_digest(&before)?
  && session.save.bytes==bytes && std::fs::read(&i.source.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Reserve analysis changed source save or private input".into());}
 println!("{}",serde_json::to_string(&Output{native,duties,reserve,changed,trials,source_unchanged,elapsed_ms}).map_err(|e|e.to_string())?);Ok(())
}
