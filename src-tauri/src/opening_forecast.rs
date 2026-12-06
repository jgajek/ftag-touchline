//! Isolated opening turn, ending after the native reply or at a setup decision.
use crate::{format::Result,simulation::{self,State,Rules},turn_search::Step};
use serde::Serialize;
#[derive(Clone,Serialize)]
pub struct Forecast {
 #[serde(skip_serializing_if="crate::simulation::development_zero")]
 pub injury_cost:f64,
 pub human_starts:bool,pub goals:[f32;2],pub steps:Vec<Step>,pub reply:Vec<Step>,
 pub complete:bool,pub stop:String,
}
pub fn evaluate(initial:&State,rules:&Rules)->Result<Forecast>{
 let human=crate::simulation_search::human_side(initial)?;
 let mut state=initial.clone();let before=simulation::score(&state);
 let human_starts=state.contact_context.active_team() as usize==human;
 let mut steps=vec![];let mut reply=vec![];let mut complete=false;
 let mut stop="Opening decision limit reached".to_string();
 let mut single=rules.clone();single.max_decisions=1;
 for _ in 0..16 {
  let c=&state.contact_context;
  if c.turn_state.as_ref().is_some_and(|t|t.terminated){complete=true;stop="Period ended".into();break;}
  if c.restarts.iter().any(|r|r.phase.is_some()){stop="Setup decision next".into();break;}
  let side=c.active_team() as usize;
  if side!=human {
   let ai=state.native_ai_snapshot.as_ref().ok_or("Opening requires the captured native AI")?;
   let out=crate::native_ai_forecast::forecast(&state.scene,&state.draw_snapshot,c,ai,side as u8)?;
   state.scene=out.scene;state.draw_snapshot=out.draw_snapshot;state.contact_context=out.contact_context;
   reply=out.steps;stop=out.stop;
   complete=state.contact_context.restarts.iter().all(|r|r.phase.is_none());
   break;
  }
  let out=simulation::run(&state,&single)?;
  if let Some(f)=out.failure{return Err(format!("Opening replay failed: {}",serde_json::to_string(&f).unwrap_or_default()));}
  if out.events.is_empty(){return Err("Opening replay produced no play".into());}
  steps.extend(out.events.into_iter().map(|e|e.step));state=out.state;
  if simulation::score(&state)!=before {complete=true;stop="Goal scored".into();break;}
 }
 let after=simulation::score(&state);
 let injury_cost=crate::turn_search::human_injury_cost(&initial.contact_context,&state.contact_context,human as u8);
 Ok(Forecast{injury_cost,human_starts,goals:[after[0]-before[0],after[1]-before[1]],steps,reply,complete,stop})
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 fn kickoff_first_play_matches_the_existing_native_simulation_and_keeps_rng(){
  let s:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
  let before=crate::match_checkpoint::state_digest(&s).unwrap();
  let mut rules=Rules::default();rules.max_decisions=1;
  let first=simulation::run(&s,&rules).unwrap();
  let forecast=evaluate(&s,&rules).unwrap();
  let step=if forecast.human_starts {&forecast.steps[0]}else{&forecast.reply[0]};
  assert_eq!(serde_json::to_value(step).unwrap(),serde_json::to_value(&first.events[0].step).unwrap());
  assert!(!forecast.steps.is_empty()||!forecast.reply.is_empty());
  assert_eq!(crate::match_checkpoint::state_digest(&s).unwrap(),before);
 }
 #[test]
 fn halftime_reloads_substitutes_before_forecasting_and_preserves_the_capture(){
  let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/halftime-opening-before.json")).unwrap();
  let mut s:State=serde_json::from_value(v.clone()).unwrap();
  let packet:crate::match_execution::Snapshot=serde_json::from_value(v["execution_snapshot"].clone()).unwrap();
  s.contact_context=packet.restore(&s.contact_context).unwrap();
  let human=s.draw_snapshot.human.iter().position(|h|*h).unwrap();s.sides=if human==0 {[0,1]}else{[1,0]};
  let before=crate::match_checkpoint::state_digest(&s).unwrap();
  let a=crate::halftime_advice::evaluate_with_opening(&s.scene,&s.contact_context,&s.draw_snapshot,None,
   crate::turn_search::Priority::Energy,s.native_ai_snapshot.as_ref()).unwrap();
  let review=a.opening.unwrap();
  assert!(review.baseline.is_some(),"{}",review.note);assert!(review.selected.is_some(),"{}",review.note);
  assert!(review.compared<=9);assert!(review.compared>=2);
  let mut staged=s.clone();
  staged.contact_context.synchronize_roster(&staged.scene).unwrap();
  let roster=staged.contact_context.restarts[human].roster.as_mut().unwrap();roster.save_team(false).unwrap();
  for ch in &a.substitutions {roster.stage_manual_substitution(ch.choice.outgoing,ch.choice.incoming).unwrap();}
  if !a.substitutions.is_empty(){roster.confirm_manual_substitutions(0.5).unwrap();}
  let mut rules=Rules::default();rules.policies[0].priority=crate::turn_search::Priority::Energy;
  rules.policies[0].beam_width=4;rules.policies[0].replay_budget=240;
  let restarted=simulation::start_second_half(&staged,&rules).unwrap();
  for ch in &a.substitutions {assert!(restarted.contact_context.restarts[1-human].roster.as_ref().unwrap().active.iter().any(|m|m.manage_id as usize==ch.choice.incoming));}
  let independent=evaluate(&restarted,&rules).unwrap();
  assert_eq!(serde_json::to_value(review.selected).unwrap(),serde_json::to_value(independent).unwrap());
  assert_eq!(crate::match_checkpoint::state_digest(&s).unwrap(),before);
 }
}
