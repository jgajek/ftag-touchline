//! Fresh save-backed product comparison against its own pre-expert incumbent.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,
 preparation_follow::{self,Mode},match_policy::Policy,turn_search::Priority};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
fn field<'a>(v:&'a ftag_editor::roster::Value,k:&str)->Option<&'a ftag_editor::roster::Value> {
 match v {ftag_editor::roster::Value::Object(xs)|ftag_editor::roster::Value::Table(xs)=>xs.iter().find(|(key,_)|key==k).map(|(_,v)|v),_=>None}
}
fn opponent(s:&State,side:usize)->Result<Value,String> {
 let r=s.contact_context.restarts[side].roster.as_ref().ok_or("Missing opponent roster")?;
 let rows=r.players.iter().enumerate().map(|(id,p)|(id,field(p,"name"),field(p,"placement"),field(p,"class"),field(p,"class2").and_then(|c|field(c,"a")))).collect::<Vec<_>>();
 serde_json::to_value((rows,r.team_fields.iter().find(|(k,_)|k=="order"))).map_err(|e|e.to_string())
}
fn plan(s:&Strategy)->Policy {Policy{label:"Independent expert generalization".into(),policy:s.policy.clone(),objectives:s.objectives,management:s.management}}
fn run(s:&State,strategy:&Strategy,weights:Objectives)->Result<ftag_editor::follow_simulation::Evaluation,String> {
 let mut rules=Rules::default();strategy.configure_rules(&mut rules);
 ftag_editor::follow_simulation::run(s,&rules,&plan(strategy),weights,true)
}
fn events(g:&ftag_editor::simulation::Report)->Value {json!((&g.events,g.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>()))}
fn verify(state:&State)->Result<Value,String> {
 let advice=match preparation_follow::advise(state,Priority::Balanced,true,false,Mode::Broad) {
  Ok(a)=>a,Err(e)=>return Ok(json!({"status":"unknown","phase":"advice","error":e}))};
 let review=advice.follow.as_ref().ok_or("VALIDATION: Missing broad review")?;
 if review.attempts>30 {return Err("VALIDATION: Broad budget exceeded".into());}
 let Some(incumbent)=review.formation.as_ref().and_then(|f|f.counterplay.as_ref()).and_then(|c|c.incumbent.as_ref()) else {
  return Ok(json!({"status":"unknown","phase":"incumbent","advice":advice}));};
 if !incumbent.complete || incumbent.outcomes.len()!=1 {return Err("VALIDATION: Invalid recorded incumbent".into());}
 let before=ftag_editor::simulation_search::deploy(state,&incumbent.strategy)?;
 let control=match run(&before,&incumbent.strategy,advice.scoring_objectives) {Ok(g)=>g,Err(e)=>return Ok(json!({"status":"unknown","phase":"incumbent_replay","error":e,"advice":advice}))};
 let expected=&incumbent.outcomes[0];
 if !control.game.complete || control.game.failure.is_some() || control.utility!=incumbent.worst_utility
  || control.game.score!=expected.score || json!(control.game.metrics[0])!=json!(expected.metrics) || json!(control.game.cup_result)!=json!(expected.cup_result) {
  return Err("VALIDATION: Recorded incumbent differs from independent replay".into());}
 let deployed=ftag_editor::simulation_search::deploy(state,&advice.selected.strategy)?;
 let other=1-ftag_editor::simulation_search::human_side(state)?;
 let setup_ok=opponent(&deployed,other)?==opponent(state,other)? && opponent(&before,other)?==opponent(state,other)?;
 let streams=|s:&State|json!((&s.draw_snapshot,&s.native_ai_snapshot));
 let rng_ok=streams(&deployed)==streams(state) && streams(&before)==streams(state);
 if !setup_ok || !rng_ok {return Err("VALIDATION: Human deployment changed opponent or action/private streams".into());}
 let semantic=|s:&Strategy|json!((&s.policy,&s.objectives,&s.management,&s.talks,&s.lineup,&s.edits));
 let reused=semantic(&incumbent.strategy)==semantic(&advice.selected.strategy);
 let selected=if reused {control.clone()} else {run(&deployed,&advice.selected.strategy,advice.scoring_objectives).map_err(|e|format!("VALIDATION: Selected replay failed: {e}"))?};
 if !selected.game.complete || selected.game.failure.is_some() || selected.utility!=Some(advice.selected.utility)
  || selected.game.score!=advice.selected.score || json!(selected.game.metrics[0])!=json!(advice.selected.metrics)
  || json!(selected.game.cup_result)!=json!(advice.selected.cup_result) {return Err("VALIDATION: Selected recommendation differs from independent replay".into());}
 if selected.utility.unwrap()<control.utility.unwrap() {return Err("VALIDATION: Expert result regressed from its incumbent".into());}
 let mut rules=Rules::default();advice.selected.strategy.configure_rules(&mut rules);
 let resumed=ftag_editor::follow_simulation::prepare_to_review(&deployed,&rules,&plan(&advice.selected.strategy),advice.scoring_objectives)?
  .review(advice.scoring_objectives)?.evaluation;
 let direct_digest=ftag_editor::match_checkpoint::state_digest(&selected.game.state)?;
 let resumed_digest=ftag_editor::match_checkpoint::state_digest(&resumed.game.state)?;
 if direct_digest!=resumed_digest || events(&selected.game)!=events(&resumed.game) || selected.utility!=resumed.utility
  || json!(selected.game.metrics)!=json!(resumed.game.metrics) {return Err("VALIDATION: Retained continuation changed private final state, events or metrics".into());}
 Ok(json!({"status":"verified","incumbent_replay":control,"selected_replay":selected,"advice":advice,
  "identical_strategy_reused_control":reused,"selected_final_digest":direct_digest,"resumed_final_digest":resumed_digest,
  "native_opponent_lineup_unchanged":setup_ok,"action_and_private_rng_unchanged":rng_ok,"selected_events_exact":true}))
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let v:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let file=std::fs::read(&v.path).map_err(|e|e.to_string())?;
 let session=Session::open(v.path.clone())?;let original=session.save.bytes.clone();let fingerprint=session.fingerprint.clone();
 let prepared=save::prepare_managed_opponent_oriented_seeded_match(&session,v.teams,v.seeds,save::Preparation::Saved,&v.context,None,v.human_home);
 let mut result=match prepared {
  Err(e)=>json!({"status":"unknown","phase":"startup","error":e}),
  Ok(state)=>{
   let side=usize::from(!v.human_home);let ai=state.native_ai_snapshot.as_ref().ok_or("VALIDATION: Missing native AI")?;
   if state.sides[side]!=0 || !state.draw_snapshot.human[side] || ai.teams[side].automatic || !ai.teams[1-side].automatic {return Err("VALIDATION: Incorrect physical controllers".into());}
   let digest=ftag_editor::match_checkpoint::state_digest(&state)?;
   let mut result=verify(&state)?;
   if digest!=ftag_editor::match_checkpoint::state_digest(&state)? {return Err("VALIDATION: Mutated source kickoff".into());}
   result["initial_digest"]=json!(digest);result["state"]=json!(state);result
  }
 };
 if session.save.bytes!=original || session.fingerprint!=fingerprint || std::fs::read(&v.path).map_err(|e|e.to_string())?!=file {return Err("VALIDATION: Mutated session/save".into());}
 result["source_session_unchanged"]=json!(true);result["source_file_unchanged"]=json!(true);
 println!("{}",serde_json::to_string(&result).map_err(|e|e.to_string())?);Ok(())
}
