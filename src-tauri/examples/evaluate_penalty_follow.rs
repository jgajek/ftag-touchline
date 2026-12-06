//! Current penalty predictor/policy/executor integration on explicit checkpoints.
use ftag_editor::{simulation::{self,State,Rules,FirstDecision},match_policy::{self,Policy,Clubs},penalty_advice,restart_decisions::Choice};
use serde::{Deserialize,Serialize};
use std::io::{self,Read};
#[derive(Deserialize)]
struct Input {cases:Vec<Case>}
#[derive(Deserialize)]
struct Case {label:String,scene:ftag_editor::play_calculator::Scene,snapshot:ftag_editor::draw_forecast::Snapshot,context:ftag_editor::discipline::Captured,native_ai_snapshot:ftag_editor::native_ai::Snapshot,plan:Policy,clubs:Clubs}
#[derive(Serialize)]
struct Cell {cell:u8,outcome:String,score:[f32;2],metrics:[ftag_editor::simulation_metrics::TeamMetrics;2],primary_draws:Vec<[u32;2]>,native_draws:Vec<u32>,final_digest:String}
#[derive(Serialize)]
struct Row {label:String,shooting:bool,selected:u8,immediate:u8,roll:u32,cells:Vec<Cell>,policy_execution_exact:bool,input_unchanged:bool}
fn main()->Result<(),String>{
 let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
 let input:Input=serde_json::from_str(&input).map_err(|e|e.to_string())?;let mut rows=vec![];
 for c in input.cases {
  let sides=if c.snapshot.human[0] {[0,1]}else{[1,0]};
  let state=State{scene:c.scene,draw_snapshot:c.snapshot,contact_context:c.context,native_ai_snapshot:Some(c.native_ai_snapshot),sides,zero_time_passes:0,manager_motivation:None,cup:None};
  let before=ftag_editor::match_checkpoint::state_digest(&state)?;
  let phase=state.contact_context.restarts.iter().find_map(|r|r.phase.as_ref()).ok_or("Missing penalty")?;
  let p=phase.penalty.as_ref().ok_or("Missing penalty participants")?;
  let ai=state.native_ai_snapshot.as_ref().unwrap();
  let penalty=penalty_advice::State{shootout:false,stage:if phase.move_count<2 {1}else{2},kick_team:phase.kick_team,active_team:phase.active_team,taker:p.taker,keeper:p.keeper,shooter_cell:p.fw_select,keeper_cell:p.gk_select,blocked:p.continue_mode,ai_teams:ai.teams.each_ref().map(|t|t.automatic),ai_generator:Some(ai.generator.clone()),select_weights:Some(serde_json::from_str::<serde_json::Value>(include_str!("../data/penalty.json")).unwrap()["select"].as_array().unwrap().iter().map(|x|x.as_f64().unwrap() as f32).collect()),home_team:0,scores:None,markers:None,round:0,sudden_death:false};
  let immediate=penalty_advice::recommend(&state.scene,&state.draw_snapshot,&penalty)?;
  let advice=match_policy::evaluate(&state.scene,&state.draw_snapshot,&state.contact_context,&c.plan,&c.clubs,ai,true)?;
  let step=&advice.lines[0].steps[0];let Some(Choice::PenaltyCell{cell:selected})=step.restart_choice else{return Err("Expected a penalty target from policy".into());};
  let mut rules=Rules{max_decisions:1,..Default::default()};rules.policies[0]=c.plan.policy.clone();rules.objectives[0]=c.plan.objectives;rules.management[0]=c.plan.management;
  let normal=simulation::run(&state,&rules)?;
  if normal.failure.is_some() || normal.events.len()!=1 || serde_json::to_value(&normal.events[0].step).unwrap()!=serde_json::to_value(step).unwrap(){return Err("Policy differs from simulated penalty choice".into());}
  let mut cells=vec![];
  for cell in 0..6 {
   let first=FirstDecision::Restart{choice:Choice::PenaltyCell{cell}};
   let out=simulation::run_with_first_decision(&state,&rules,&first)?;
   if out.failure.is_some() || out.events.len()!=1{return Err(format!("Could not execute penalty target {cell}"));}
   if cell==selected && ftag_editor::match_checkpoint::state_digest(&out.state)?!=ftag_editor::match_checkpoint::state_digest(&normal.state)? {return Err("Forced policy target differs from normal execution".into());}
   let mut events=out.events;let mut final_state=out.state;
   if immediate.shooting {
    let reply=simulation::run(&final_state,&rules)?;
    if reply.failure.is_some() || reply.events.len()!=1 || reply.events[0].step.action!="penalty_defend" {return Err("Native goalkeeper did not complete penalty".into());}
    events.extend(reply.events);final_state=reply.state;
   }
   let metrics=ftag_editor::simulation_metrics::between(&state,&final_state)?;
   let attack=state.sides[phase.kick_team as usize] as usize;let defend=1-attack;
   let outcome=if metrics[attack].goals_scored>0. {"goal"}else if metrics[defend].saves>0. {"save"}else{"miss"};
   if outcome!=immediate.candidates[cell as usize].outcome{return Err(format!("Predictor and executor disagree on cell {cell}: {outcome}"));}
   let accuracy=events.last().unwrap().step.draws.first().ok_or("Missing accuracy result")?;
   if accuracy[0]!=immediate.accuracy_roll{return Err("Predictor and executor disagree on accuracy roll".into());}
   let next_ai=immediate.next_ai_generator.as_ref().ok_or("Missing predictor private RNG")?;
   if &final_state.native_ai_snapshot.as_ref().unwrap().generator!=next_ai{return Err("Private RNG consumed differently from predictor".into());}
   let native_draws=events.iter().flat_map(|e|e.native_selection_draws.clone()).collect::<Vec<_>>();
   if native_draws!=immediate.ai_raw{return Err("Native penalty target draw ledger differs".into());}
   cells.push(Cell{cell,outcome:outcome.into(),score:simulation::score(&final_state),metrics,primary_draws:events.iter().flat_map(|e|e.step.draws.clone()).collect(),native_draws,final_digest:ftag_editor::match_checkpoint::state_digest(&final_state)?});
  }
  if before!=ftag_editor::match_checkpoint::state_digest(&state)?{return Err("Penalty evaluation mutated input".into());}
  rows.push(Row{label:c.label,shooting:immediate.shooting,selected,immediate:immediate.recommended_cell,roll:immediate.accuracy_roll,cells,policy_execution_exact:true,input_unchanged:true});
 }
 println!("{}",serde_json::to_string(&rows).map_err(|e|e.to_string())?);Ok(())
}
