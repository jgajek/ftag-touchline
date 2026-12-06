//! Save-backed fresh native preparation and actual product Follow advice.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,
    simulation_context::MatchContext,simulation_adversarial::Strategy,
    preparation_follow::{self,Mode},match_policy::Policy,turn_search::Priority};
use serde::{Serialize,Deserialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Serialize)]
struct Output {state:State,initial_digest:String,baseline:ftag_editor::follow_simulation::Evaluation,
 advice:ftag_editor::preparation_advice::Advice,selected_replay:ftag_editor::follow_simulation::Evaluation,
 selected_final_digest:String,resumed_final_digest:String,selected_events_exact:bool,
 source_session_unchanged:bool,source_file_unchanged:bool,native_opponent_lineup_unchanged:bool,action_and_private_rng_unchanged:bool}
fn field<'a>(value:&'a ftag_editor::roster::Value,key:&str)->Option<&'a ftag_editor::roster::Value> {
 match value {ftag_editor::roster::Value::Object(items)|ftag_editor::roster::Value::Table(items)=>items.iter().find(|(k,_)|k==key).map(|(_,v)|v),_=>None}
}
fn opponent_lineup(s:&State,side:usize)->Result<serde_json::Value,String> {
 let r=s.contact_context.restarts[side].roster.as_ref().ok_or("Missing opponent roster")?;
 let mut rows=vec![];
 for (id,p) in r.players.iter().enumerate() {rows.push((id,field(p,"name"),field(p,"placement"),field(p,"class"),field(p,"class2").and_then(|c|field(c,"a"))));}
 serde_json::to_value((rows,r.team_fields.iter().find(|(k,_)|k=="order"))).map_err(|e|e.to_string())
}
fn run(state:&State,strategy:&Strategy,requested:Objectives)->Result<ftag_editor::follow_simulation::Evaluation,String> {
 let mut rules=Rules::default();strategy.configure_rules(&mut rules);
 let plan=Policy{label:"Fresh fixture independent Follow".into(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
 ftag_editor::follow_simulation::run(state,&rules,&plan,requested,true)
}
fn main()->Result<(),String> {
 let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
 let v:Input=serde_json::from_str(input.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let session=Session::open(v.path.clone())?;let original=session.save.bytes.clone();let fingerprint=session.fingerprint.clone();
 let file=std::fs::read(&v.path).map_err(|e|e.to_string())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,v.teams,v.seeds,save::Preparation::Saved,&v.context,None,v.human_home)?;
 let side=usize::from(!v.human_home);let other=1-side;
 if state.sides[side]!=0 || state.draw_snapshot.human[side]!=true || state.native_ai_snapshot.as_ref().unwrap().teams[side].automatic
  || !state.native_ai_snapshot.as_ref().unwrap().teams[other].automatic {return Err("Fresh fixture has wrong physical controller assignment".into());}
 let initial_digest=ftag_editor::match_checkpoint::state_digest(&state)?;
 let advice=preparation_follow::advise(&state,Priority::Balanced,true,false,Mode::Broad)?;
 let review=advice.follow.as_ref().ok_or("Missing broad review")?;
 if !review.scored || review.attempts>30 || review.formation.as_ref().and_then(|f|f.diversity.as_ref()).is_none() {return Err("Fresh broad preparation did not return a bounded completed comparison".into());}
 let seed=Strategy{label:"Saved XI with default Follow".into(),policy:Default::default(),objectives:Default::default(),management:Default::default(),talks:None,lineup:None,edits:vec![]};
 let baseline=run(&state,&seed,advice.scoring_objectives)?;
 let deployed=ftag_editor::simulation_search::deploy(&state,&advice.selected.strategy)?;
 let native_opponent_lineup_unchanged=opponent_lineup(&deployed,other)?==opponent_lineup(&state,other)?;
 let action_and_private_rng_unchanged=serde_json::to_value((&deployed.draw_snapshot,&deployed.native_ai_snapshot)).unwrap()==serde_json::to_value((&state.draw_snapshot,&state.native_ai_snapshot)).unwrap();
 if !native_opponent_lineup_unchanged || !action_and_private_rng_unchanged {return Err("Human preparation changed native opponent setup or action/private RNG".into());}
 let selected_replay=run(&deployed,&advice.selected.strategy,advice.scoring_objectives)?;
 if !selected_replay.game.complete || selected_replay.game.failure.is_some() || selected_replay.utility!=Some(advice.selected.utility)
  || selected_replay.game.score!=advice.selected.score || serde_json::to_value(&selected_replay.game.metrics[0]).unwrap()!=serde_json::to_value(&advice.selected.metrics).unwrap()
  || serde_json::to_value(&selected_replay.game.cup_result).unwrap()!=serde_json::to_value(&advice.selected.cup_result).unwrap() {return Err("Fresh product recommendation differs from independent complete Follow execution".into());}
 let mut rules=Rules::default();advice.selected.strategy.configure_rules(&mut rules);
 let plan=Policy{label:"Fresh fixture independent Follow".into(),policy:advice.selected.strategy.policy.clone(),objectives:advice.selected.strategy.objectives,management:advice.selected.strategy.management};
 let resumed=ftag_editor::follow_simulation::prepare_to_review(&deployed,&rules,&plan,advice.scoring_objectives)?.review(advice.scoring_objectives)?.evaluation;
 let selected_final_digest=ftag_editor::match_checkpoint::state_digest(&selected_replay.game.state)?;
 let resumed_final_digest=ftag_editor::match_checkpoint::state_digest(&resumed.game.state)?;
 let events=|g:&ftag_editor::simulation::Report|serde_json::to_value((&g.events,g.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>())).unwrap();
 let selected_events_exact=events(&selected_replay.game)==events(&resumed.game);
 if selected_final_digest!=resumed_final_digest || !selected_events_exact || selected_replay.utility!=resumed.utility
  || serde_json::to_value(&selected_replay.game.metrics).unwrap()!=serde_json::to_value(&resumed.game.metrics).unwrap() {return Err("Fresh retained-prefix execution changed private state, events or metrics".into());}
 let source_session_unchanged=session.save.bytes==original && session.fingerprint==fingerprint;
 let source_file_unchanged=std::fs::read(&v.path).map_err(|e|e.to_string())?==file;
 if !source_session_unchanged || !source_file_unchanged || initial_digest!=ftag_editor::match_checkpoint::state_digest(&state)? {return Err("Fresh study mutated kickoff, session or save".into());}
 println!("{}",serde_json::to_string(&Output{state,initial_digest,baseline,advice,selected_replay,selected_final_digest,resumed_final_digest,selected_events_exact,source_session_unchanged,source_file_unchanged,native_opponent_lineup_unchanged,action_and_private_rng_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
