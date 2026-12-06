//! Actual product/cache routing against frozen residual-review private goldens.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,simulation_context::MatchContext,
 simulation_adversarial::Strategy,simulation_search,preparation_advice::{self,Advice},preparation_follow::{self,Mode},
 follow_simulation,match_policy::Policy,match_checkpoint,turn_search::Priority};
use serde::{Serialize,Deserialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool,priority:Priority,
 expected_broad_digest:String,expected_selected_digest:String,expected_utility:f64}
#[derive(Serialize)]
struct Output {state:State,broad:Advice,coordinated:Advice,cached_broad:Advice,cached_coordinated:Advice,
 broad_private_digest:String,selected_private_digest:String,source_unchanged:bool}
fn run(state:&State,s:&Strategy,w:Objectives)->Result<follow_simulation::Evaluation,String> {
 let deployed=simulation_search::deploy(state,s)?;let mut rules=Rules::default();s.configure_rules(&mut rules);
 let plan=Policy{label:s.label.clone(),policy:s.policy.clone(),objectives:s.objectives,management:s.management};
 let direct=follow_simulation::run(&deployed,&rules,&plan,w,true)?;
 if !direct.game.complete || direct.game.failure.is_some() {return Err("Selected product match did not complete".into());}
 let retained=follow_simulation::prepare_to_review(&deployed,&rules,&plan,w)?.review(w)?.evaluation;
 let bytes=|e:&follow_simulation::Evaluation|serde_json::to_vec(&(&e.game.events,e.game.events.iter().map(|x|(&x.step.native_logic,x.step.saved_shots)).collect::<Vec<_>>(),&e.game.metrics,&e.game.cup_result,e.utility,e.game.replays)).map_err(|e|e.to_string());
 if match_checkpoint::state_digest(&direct.game.state)?!=match_checkpoint::state_digest(&retained.game.state)? || bytes(&direct)?!=bytes(&retained)? {return Err("Product full/private retained replay differs".into());}Ok(direct)
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.path).map_err(|e|e.to_string())?;let session=Session::open(i.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.teams,i.seeds,save::Preparation::Saved,&i.context,None,i.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let frozen=match_checkpoint::state_digest(&state)?;
 let broad=preparation_follow::advise(&state,i.priority,true,false,Mode::Broad)?;
 let coordinated=preparation_follow::advise(&state,i.priority,true,false,Mode::Coordinated)?;
 let review=coordinated.follow.as_ref().ok_or("Missing product review")?;
 if !review.scored || review.attempts>30 || review.work.is_none() || review.formation.as_ref().and_then(|f|f.finishing_reserve.as_ref()).is_none() {return Err("Product did not execute bounded residual review".into());}
 let cached_broad=preparation_follow::advise(&state,i.priority,true,false,Mode::Broad)?;
 let cached_coordinated=preparation_follow::advise(&state,i.priority,true,false,Mode::Coordinated)?;
 for a in [&cached_broad,&cached_coordinated] {
  if !a.cache_hit || a.follow.as_ref().ok_or("Missing cached review")?.work.is_some() || a.selected.utility!=coordinated.selected.utility {return Err("Cached advice lost the best plan or misreported new work".into());}
 }
 if coordinated.selected.utility<broad.selected.utility || coordinated.selected.utility!=i.expected_utility {return Err("Product selection differs from frozen residual experiment".into());}
 let broad_replay=run(&state,&broad.selected.strategy,broad.scoring_objectives)?;
 let selected_replay=run(&state,&coordinated.selected.strategy,coordinated.scoring_objectives)?;
 for (a,g) in [(&broad,&broad_replay),(&coordinated,&selected_replay)] {
  if serde_json::to_vec(&(&a.selected.metrics,a.selected.score,&a.selected.cup_result,a.selected.utility)).map_err(|e|e.to_string())?
   !=serde_json::to_vec(&(&g.game.metrics[0],g.game.score,&g.game.cup_result,g.utility.ok_or("Missing replay utility")?)).map_err(|e|e.to_string())? {return Err("Actual advice differs from full replay".into());}
 }
 let broad_private_digest=match_checkpoint::state_digest(&broad_replay.game.state)?;let selected_private_digest=match_checkpoint::state_digest(&selected_replay.game.state)?;
 if broad_private_digest!=i.expected_broad_digest || selected_private_digest!=i.expected_selected_digest {return Err("Product private final golden changed".into());}
 let source_unchanged=frozen==match_checkpoint::state_digest(&state)? && session.save.bytes==bytes && std::fs::read(&i.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Product review modified original source/private state".into());}
 println!("{}",serde_json::to_string(&Output{state,broad,coordinated,cached_broad,cached_coordinated,broad_private_digest,selected_private_digest,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
