use ftag_editor::{simulation::{Rules,State,Objectives},simulation_adversarial::Strategy,simulation_search::{Options,Outcome},match_policy::Policy,follow_search,follow_simulation};
use serde::{Deserialize,Serialize};
use std::io::{self,Read};
#[derive(Deserialize)]
struct Input {states:Vec<State>,strategy:Strategy,requested:Objectives,#[serde(default)] options:Options,#[serde(default)] rules:Rules,#[serde(default)] verify:bool,#[serde(default)] replacements_only:bool,#[serde(default)] formation_coverage:bool,#[serde(default)] formation_diversity:bool,#[serde(default)] verify_selected_only:bool,alternate_requested:Option<Objectives>}
#[derive(Serialize)]
struct Verification {independent_matches:usize,cached_selected_exact:bool,alternate_independent_exact:bool,cache_work:follow_search::Work,cache_attempts:usize}
#[derive(Serialize)]
struct Output {#[serde(flatten)] result:follow_search::ResultSet,verification:Option<Verification>,shapes:Vec<Vec<Option<[usize;4]>>>,original_kickoffs_unchanged:bool}
fn compare(outcome:&Outcome,game:&follow_simulation::Evaluation)->Result<(),String>{
 if !game.game.complete || game.game.failure.is_some() || game.utility!=Some(outcome.utility)
  || game.game.score!=outcome.score || serde_json::to_value(&game.game.metrics[0]).unwrap()!=serde_json::to_value(&outcome.metrics).unwrap()
  || serde_json::to_value(&game.game.cup_result).unwrap()!=serde_json::to_value(&outcome.cup_result).unwrap()
  || game.benefits!=Some(outcome.benefits) || game.game.decisions!=outcome.decisions {return Err("Search outcome differs from independent live Follow execution".into());}Ok(())
}
fn run(state:&State,strategy:&Strategy,rules:&Rules,requested:Objectives)->Result<follow_simulation::Evaluation,String>{
 let state=ftag_editor::simulation_search::deploy(state,strategy)?;let mut rules=rules.clone();strategy.configure_rules(&mut rules);
 let plan=Policy{label:"Follow preparation evaluation".into(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
 let direct=follow_simulation::run(&state,&rules,&plan,requested,true)?;
 let collected=follow_simulation::prepare_to_review(&state,&rules,&plan,requested)?;
 let resumed=collected.review(requested)?.evaluation;
 let events=|g:&ftag_editor::simulation::Report|serde_json::to_value((&g.events,g.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>())).unwrap();
 if ftag_editor::match_checkpoint::state_digest(&direct.game.state)?!=ftag_editor::match_checkpoint::state_digest(&resumed.game.state)?
  || events(&direct.game)!=events(&resumed.game) || serde_json::to_value(&direct.game.metrics).unwrap()!=serde_json::to_value(&resumed.game.metrics).unwrap()
  || direct.utility!=resumed.utility || direct.benefits!=resumed.benefits {return Err("Short collection changed private execution, events or full-match metrics".into());}
 Ok(direct)
}
fn main()->Result<(),String>{
 let mut input=String::new();io::stdin().read_to_string(&mut input).map_err(|e|e.to_string())?;
 let v:Input=serde_json::from_str(input.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 if v.replacements_only && (v.formation_coverage || v.formation_diversity) {return Err("Choose reserve-only or formation coverage".into());}
 let initial=v.states.iter().map(ftag_editor::match_checkpoint::state_digest).collect::<Result<Vec<_>,_>>()?;
 let optimize=if v.replacements_only {follow_search::optimize_replacements}else if v.formation_diversity {follow_search::optimize_with_formation_diversity}else if v.formation_coverage {follow_search::optimize_with_formation}else{follow_search::optimize};
 let result=optimize(&v.states,&v.strategy,&v.rules,v.requested,&v.options)?;
 let verification=if v.verify {
  let mut independent_matches=0;
  for (index,evaluation) in result.search.evaluations.iter().enumerate() {if evaluation.complete && (!v.verify_selected_only || result.search.selected==Some(index)) {for outcome in &evaluation.outcomes {
   compare(outcome,&run(&v.states[outcome.scenario],&evaluation.strategy,&v.rules,v.requested)?)?;independent_matches+=1;
  }}}
  let selected=result.search.selected.ok_or("No complete Follow candidate")?;let strategy=result.search.evaluations[selected].strategy.clone();
  let mut cache=follow_search::Evaluator::default();let mut attempts=0;
  let a=cache.evaluate(&v.states,strategy.clone(),0,&v.rules,&v.requested,&mut attempts,512)?;
  let before=attempts;let b=cache.evaluate(&v.states,strategy.clone(),1,&v.rules,&v.requested,&mut attempts,before)?;
  let same=|a:&Outcome,b:&Outcome| {let mut x=a.clone();let mut y=b.clone();x.elapsed_ms=0;y.elapsed_ms=0;x.reused_scenario=None;y.reused_scenario=None;serde_json::to_value(x).unwrap()==serde_json::to_value(y).unwrap()};
  let exact=a.complete && b.complete && before==attempts && a.outcomes.iter().zip(&b.outcomes).all(|(a,b)|same(a,b));
  if !exact {return Err("Completed Follow cache changed ranking or consumed match budget".into());}
  let mut alternate_independent_exact=false;
  if let Some(weights)=v.alternate_requested {
   let alt=cache.evaluate(&v.states,strategy,2,&v.rules,&weights,&mut attempts,512)?;
   if !alt.complete {return Err("Alternate objective evaluation incomplete".into());}
   for outcome in &alt.outcomes {compare(outcome,&run(&v.states[outcome.scenario],&alt.strategy,&v.rules,weights)?)?;independent_matches+=1;}
   alternate_independent_exact=true;
  }
  Some(Verification{independent_matches,cached_selected_exact:exact,alternate_independent_exact,cache_work:cache.work,cache_attempts:attempts})
 }else{None};
 let shapes=result.search.evaluations.iter().map(|evaluation|v.states.iter().map(|state| {
  let deployed=ftag_editor::simulation_search::deploy(state,&evaluation.strategy).ok()?;
  let mut shape=[0;4];
  for player in ftag_editor::simulation_search::current_lineup(&deployed).ok()? {shape[ftag_editor::formation_placement::position(player.placement,0.).ok()?.role]+=1;}
  Some(shape)
 }).collect()).collect();
 let original_kickoffs_unchanged=initial==v.states.iter().map(ftag_editor::match_checkpoint::state_digest).collect::<Result<Vec<_>,_>>()?;
 if !original_kickoffs_unchanged {return Err("Search or verification mutated an input kickoff".into());}
 println!("{}",serde_json::to_string(&Output{result,verification,shapes,original_kickoffs_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
