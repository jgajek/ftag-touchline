//! Actual product baselines and static shortcut applicability; no integration.
use ftag_editor::{editor::Session,simulation::{State,Rules},simulation_save as save,
 simulation_context::MatchContext,preparation_advice::{self,Advice},preparation_follow::{self,Mode},
 simulation_search,formation_buildup,follow_simulation,match_policy::Policy,match_checkpoint,turn_search::Priority};
use serde::{Deserialize,Serialize};use std::{path::PathBuf,io::{self,Read}};
#[derive(Deserialize)]struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool,#[serde(default)] priority:Priority}
#[derive(Serialize)]struct Arm {mode:&'static str,advice:Advice,shortcuts:formation_buildup::Report}
#[derive(Serialize)]struct Output {arms:Vec<Arm>,selected_replay:follow_simulation::Evaluation,selected_private_digest:String,source_unchanged:bool}
fn replay(state:&State,advice:&Advice)->Result<follow_simulation::Evaluation,String>{
 let s=&advice.selected.strategy;let deployed=simulation_search::deploy(state,s)?;
 let mut rules=Rules::default();s.configure_rules(&mut rules);
 let policy=Policy{label:s.label.clone(),policy:s.policy.clone(),objectives:s.objectives,management:s.management};
 let full=follow_simulation::run(&deployed,&rules,&policy,advice.scoring_objectives,true)?;
 if !full.game.complete || full.game.failure.is_some(){return Err("Product selection did not complete".into());}
 if full.utility!=Some(advice.selected.utility) || full.game.score!=advice.selected.score
  || serde_json::to_vec(&full.game.metrics[0]).unwrap()!=serde_json::to_vec(&advice.selected.metrics).unwrap()
  || serde_json::to_vec(&full.game.cup_result).unwrap()!=serde_json::to_vec(&advice.selected.cup_result).unwrap(){return Err("Product advice differs from replay".into());}
 let retained=follow_simulation::prepare_to_review(&deployed,&rules,&policy,advice.scoring_objectives)?.review(advice.scoring_objectives)?.evaluation;
 let evidence=|e:&follow_simulation::Evaluation|serde_json::to_vec(&(&e.game.events,e.game.events.iter().map(|s|(&s.step.native_logic,s.step.saved_shots)).collect::<Vec<_>>(),&e.game.metrics,&e.game.cup_result,e.game.replays,e.utility)).map_err(|e|e.to_string());
 if evidence(&full)?!=evidence(&retained)? || match_checkpoint::state_digest(&full.game.state)?!=match_checkpoint::state_digest(&retained.game.state)? {
  return Err("Independent private full/retained product replay differs".into());
 }Ok(full)
}
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&input.path).map_err(|e|e.to_string())?;let session=Session::open(input.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,input.teams,input.seeds,save::Preparation::Saved,&input.context,None,input.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let initial=match_checkpoint::state_digest(&state)?;
 let mut arms=vec![];
 let seed=preparation_advice::advise_with_health_candidate(&state,input.priority)?;
 let shortcuts=formation_buildup::propose(&state,&seed.selected.strategy,2)?;arms.push(Arm{mode:"initial",advice:seed,shortcuts});
 for (mode,label) in [(Mode::Broad,"broad"),(Mode::Coordinated,"coordinated")] {
  let advice=preparation_follow::advise(&state,input.priority,true,false,mode)?;
  if advice.selected.utility<arms.last().unwrap().advice.selected.utility{return Err("Product comparison discarded a better completed plan".into());}
  let shortcuts=formation_buildup::propose(&state,&advice.selected.strategy,2)?;arms.push(Arm{mode:label,advice,shortcuts});
 }
 let selected_replay=replay(&state,&arms.last().unwrap().advice)?;let selected_private_digest=match_checkpoint::state_digest(&selected_replay.game.state)?;
 let source_unchanged=initial==match_checkpoint::state_digest(&state)? && session.save.bytes==bytes && std::fs::read(&input.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged{return Err("Product baseline changed source save/private kickoff".into());}
 println!("{}",serde_json::to_string(&Output{arms,selected_replay,selected_private_digest,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
