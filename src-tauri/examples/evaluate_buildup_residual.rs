//! Append bounded buildup hypotheses after the unchanged product comparisons.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,simulation_context::MatchContext,
 simulation_search::{self,Options,Evaluation},preparation_advice,follow_search::{self,Evaluator,Refinement,ResultSet},
 formation_buildup,follow_simulation,match_policy::Policy,match_checkpoint,turn_search::Priority};
use serde::{Serialize,Deserialize};use std::{path::PathBuf,io::{self,Read},collections::BTreeSet};
#[derive(Deserialize)]struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool,priority:Priority,expected_control_digest:String}
#[derive(Serialize)]struct Trial {proposal:usize,evaluation:Option<Evaluation>,stop:String}
#[derive(Serialize)]struct Output {broad:ResultSet,coordinated:ResultSet,control:Evaluation,selected:Evaluation,
 model:formation_buildup::Report,trials:Vec<Trial>,used_before:usize,used_after:usize,inspection_ms:f64,extra_work:follow_search::Work,
 prefix_evaluations_exact:usize,control_replay:follow_simulation::Evaluation,selected_replay:follow_simulation::Evaluation,
 control_private_digest:String,selected_private_digest:String,source_unchanged:bool}
fn key(s:&ftag_editor::simulation_adversarial::Strategy)->Result<Vec<u8>,String>{
 serde_json::to_vec(&(&s.policy,&s.objectives,&s.lineup,&s.management,&s.edits,&s.talks)).map_err(|e|e.to_string())
}
fn selected(r:&ResultSet)->Result<&Evaluation,String>{r.search.selected.and_then(|i|r.search.evaluations.get(i)).filter(|e|e.complete).ok_or("No completed product selection".into())}
fn checked(state:&State,s:&Evaluation,w:Objectives)->Result<follow_simulation::Evaluation,String>{
 let deployed=simulation_search::deploy(state,&s.strategy)?;let mut rules=Rules::default();s.strategy.configure_rules(&mut rules);
 let policy=Policy{label:s.strategy.label.clone(),policy:s.strategy.policy.clone(),objectives:s.strategy.objectives,management:s.strategy.management};
 let full=follow_simulation::run(&deployed,&rules,&policy,w,true)?;
 if !full.game.complete || full.game.failure.is_some() || full.utility!=s.worst_utility{return Err("Completed selection differs from full replay".into());}
 let o=&s.outcomes[0];if serde_json::to_vec(&(&o.metrics,o.score,&o.cup_result,o.utility,o.replays)).unwrap()
  !=serde_json::to_vec(&(&full.game.metrics[0],full.game.score,&full.game.cup_result,full.utility.unwrap(),full.game.replays)).unwrap(){return Err("Selected outcome differs from independent replay".into());}
 let retained=follow_simulation::prepare_to_review(&deployed,&rules,&policy,w)?.review(w)?.evaluation;
 let evidence=|e:&follow_simulation::Evaluation|serde_json::to_vec(&(&e.game.events,e.game.events.iter().map(|s|(&s.step.native_logic,s.step.saved_shots)).collect::<Vec<_>>(),&e.game.metrics,&e.game.cup_result,e.utility,e.game.replays)).unwrap();
 if evidence(&full)!=evidence(&retained) || match_checkpoint::state_digest(&full.game.state)?!=match_checkpoint::state_digest(&retained.game.state)?{return Err("Private full/retained selection differs".into());}Ok(full)
}
fn main()->Result<(),String>{
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.path).map_err(|e|e.to_string())?;let session=Session::open(i.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.teams,i.seeds,save::Preparation::Saved,&i.context,None,i.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let initial=match_checkpoint::state_digest(&state)?;
 let seed=preparation_advice::advise_with_health_candidate(&state,i.priority)?;let weights=seed.scoring_objectives;
 let options=Options{generations:1,candidates_per_generation:4,elites:1,match_budget:30};let mut evaluator=Evaluator::default();
 let broad=follow_search::refine(std::slice::from_ref(&state),&seed.selected.strategy,&Rules::default(),weights,&options,Refinement::Broad,&mut evaluator)?;
 let coordinated=follow_search::refine_with_finishing_reserve(std::slice::from_ref(&state),&seed.selected.strategy,&Rules::default(),weights,&options,&mut evaluator)?;
 if broad.search.matches>30 || coordinated.search.matches>30{return Err("Original product exceeded cap".into());}
 let control=if selected(&broad)?.worst_utility>selected(&coordinated)?.worst_utility {selected(&broad)?}else{selected(&coordinated)?}.clone();
 let control_replay=checked(&state,&control,weights)?;let control_private_digest=match_checkpoint::state_digest(&control_replay.game.state)?;
 if control_private_digest!=i.expected_control_digest{return Err("Actual completed product private golden changed".into());}
 let prefix=serde_json::to_vec(&(&broad,&coordinated)).map_err(|e|e.to_string())?;
 let start=std::time::Instant::now();let model=formation_buildup::propose(&state,&control.strategy,2)?;let inspection_ms=start.elapsed().as_secs_f64()*1000.;
 let used_before=coordinated.search.matches;let mut used_after=used_before;let mut trials=vec![];let mut best=control.clone();
 let mut seen=broad.search.evaluations.iter().chain(&coordinated.search.evaluations).map(|e|key(&e.strategy)).collect::<Result<BTreeSet<_>,_>>()?;
 evaluator.work=Default::default();
 for (index,p) in model.proposals.iter().enumerate(){
  if !seen.insert(key(&p.strategy)?){trials.push(Trial{proposal:index,evaluation:None,stop:"Already compared in the original prefix".into()});continue;}
  if used_after>=30{trials.push(Trial{proposal:index,evaluation:None,stop:"No unused attempt units".into()});continue;}
  let e=evaluator.evaluate_remaining(std::slice::from_ref(&state),p.strategy.clone(),4,&Rules::default(),&weights,&mut used_after,30)?;
  let stop=if e.complete {"Completed within remaining units"}else{"Unknown continuation; retained completed advice"}.to_string();
  if e.complete && e.worst_utility>best.worst_utility{best=e.clone();}
  trials.push(Trial{proposal:index,evaluation:Some(e),stop});
 }
 if used_after>30 || used_after<used_before || prefix!=serde_json::to_vec(&(&broad,&coordinated)).unwrap(){return Err("Old prefix or fixed cap changed".into());}
 let same=key(&control.strategy)?==key(&best.strategy)?;
 let selected_replay=if same{control_replay.clone()}else{checked(&state,&best,weights)?};
 let selected_private_digest=match_checkpoint::state_digest(&selected_replay.game.state)?;
 let source_unchanged=initial==match_checkpoint::state_digest(&state)? && session.save.bytes==bytes && std::fs::read(&i.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged{return Err("Residual buildup changed source/private kickoff".into());}
 let n=coordinated.search.evaluations.len();
 println!("{}",serde_json::to_string(&Output{broad,coordinated,control,selected:best,model,trials,used_before,used_after,inspection_ms,extra_work:evaluator.work,
  prefix_evaluations_exact:n,control_replay,selected_replay,control_private_digest,selected_private_digest,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
