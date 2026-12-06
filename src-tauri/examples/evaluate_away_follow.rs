use ftag_editor::{simulation::{State,Rules},preparation_follow::{self,Mode},turn_search::Priority,match_policy::Policy};
use serde::{Deserialize,Serialize};
use std::io::{self,Read};
#[derive(Deserialize)]
struct Input {state:State,#[serde(default)] priority:Priority,#[serde(default)] formation:bool,modes:Vec<Mode>}
#[derive(Serialize)]
struct Output {advice:Vec<ftag_editor::preparation_advice::Advice>,independent_matches:usize,monotonic_refinement:bool,original_kickoff_unchanged:bool,late_kickoff_rejected:bool}
fn main()->Result<(),String>{
 let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
 let v:Input=serde_json::from_str(input.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let normalized=ftag_editor::preparation_advice::human_perspective(&v.state)?;
 if ftag_editor::simulation_search::human_side(&normalized)?!=1 {return Err("Away-human input required".into());}
 let mut expected=serde_json::to_value(&v.state).unwrap();expected["sides"]=serde_json::json!([1,0]);
 if serde_json::to_value(&normalized).unwrap()!=expected {return Err("Normalization changed physical execution facts".into());}
 let original=ftag_editor::match_checkpoint::state_digest(&v.state)?;let mut advice=vec![];let mut prior=f64::NEG_INFINITY;let mut independent_matches=0;
 for mode in v.modes {
  let result=preparation_follow::advise(&v.state,v.priority,true,v.formation,mode)?;
  if !result.follow.as_ref().is_some_and(|f|f.scored) {return Err("Product refinement did not establish a complete comparison".into());}
  if mode==Mode::Broad {
   let review=result.follow.as_ref().unwrap();
   let diversity=review.formation.as_ref().and_then(|f|f.diversity.as_ref()).ok_or("Product broad refinement omitted distinct-shape coverage")?;
   if diversity.target!=3 || review.attempts>30 {return Err("Product broad refinement changed its shape target or exceeded its attempt budget".into());}
  }
  if result.selected.utility<prior {return Err("Changing refinement mode discarded a better known plan".into());}prior=result.selected.utility;
  for plan in std::iter::once(&result.selected).chain(result.baseline.iter()) {
   let state=ftag_editor::simulation_search::deploy(&normalized,&plan.strategy)?;if serde_json::to_value(&state.draw_snapshot).unwrap()!=serde_json::to_value(&normalized.draw_snapshot).unwrap()
    || serde_json::to_value(&state.native_ai_snapshot).unwrap()!=serde_json::to_value(&normalized.native_ai_snapshot).unwrap()
    || serde_json::to_value(&state.contact_context.campaign_generator).unwrap()!=serde_json::to_value(&normalized.contact_context.campaign_generator).unwrap()
    || serde_json::to_value(&state.contact_context.restarts[0]).unwrap()!=serde_json::to_value(&normalized.contact_context.restarts[0]).unwrap()
    {return Err("Deployment changed opponent or RNG execution facts".into());}
   let mut rules=Rules::default();plan.strategy.configure_rules(&mut rules);
   let policy=Policy{label:"Follow preparation evaluation".into(),policy:plan.strategy.policy.clone(),objectives:plan.strategy.objectives,management:plan.strategy.management};
   let actual=ftag_editor::follow_simulation::run(&state,&rules,&policy,result.scoring_objectives,true)?;
   if actual.utility!=Some(plan.utility) || actual.game.score!=plan.score || serde_json::to_value(&actual.game.metrics[0]).unwrap()!=serde_json::to_value(&plan.metrics).unwrap()
    || serde_json::to_value(&actual.game.cup_result).unwrap()!=serde_json::to_value(&plan.cup_result).unwrap() {return Err("Product advice differs from an independent full Follow match".into());}
   independent_matches+=1;
  }
  advice.push(result);
 }
 let unchanged=original==ftag_editor::match_checkpoint::state_digest(&v.state)?;if !unchanged{return Err("Product refinement mutated its kickoff".into());}
 let mut late=v.state;late.contact_context.game.duration=1.;
 let late_rejected=preparation_follow::advise(&late,v.priority,true,v.formation,Mode::Reserves).is_err();if !late_rejected{return Err("Late kickoff accepted cached advice".into());}
 println!("{}",serde_json::to_string(&Output{advice,independent_matches,monotonic_refinement:true,original_kickoff_unchanged:unchanged,late_kickoff_rejected:late_rejected}).map_err(|e|e.to_string())?);Ok(())
}
