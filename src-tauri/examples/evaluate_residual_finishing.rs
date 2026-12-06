//! Matched Broad -> coordinated sequences with one residual duty hypothesis.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,simulation_context::MatchContext,
 simulation_adversarial::Strategy,simulation_search::{self,Options,Evaluation},preparation_advice,follow_search::{self,Evaluator,Refinement,ResultSet},
 follow_simulation,match_policy::Policy,match_checkpoint,turn_search::Priority};
use serde::{Serialize,Deserialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool,priority:Priority,
 #[serde(default)] expected_broad_digest:Option<String>,#[serde(default)] expected_control_digest:Option<String>,#[serde(default)] order:usize}
#[derive(Serialize)]
struct Arm {kind:&'static str,broad:ResultSet,result:ResultSet,inherited_broad:bool,selected:Evaluation,replay:follow_simulation::Evaluation,private_digest:String}
#[derive(Serialize)]
struct Output {arms:Vec<Arm>,prefix_evaluations_exact:usize,broad_private_digest:String,source_unchanged:bool,order:usize}
fn normalize<T:Serialize+?Sized>(value:&T)->Result<serde_json::Value,String> {
 fn walk(v:&mut serde_json::Value) {match v {serde_json::Value::Object(m)=>{m.remove("elapsed_ms");for v in m.values_mut(){walk(v);}},serde_json::Value::Array(v)=>for v in v {walk(v);},_=>{}}}
 let mut v=serde_json::to_value(value).map_err(|e|e.to_string())?;walk(&mut v);Ok(v)
}
fn run(state:&State,s:&Strategy,w:Objectives)->Result<follow_simulation::Evaluation,String> {
 let deployed=simulation_search::deploy(state,s)?;let mut rules=Rules::default();s.configure_rules(&mut rules);
 let plan=Policy{label:s.label.clone(),policy:s.policy.clone(),objectives:s.objectives,management:s.management};
 let direct=follow_simulation::run(&deployed,&rules,&plan,w,true)?;
 if !direct.game.complete || direct.game.failure.is_some() {return Err("Selected full match did not complete".into());}
 let retained=follow_simulation::prepare_to_review(&deployed,&rules,&plan,w)?.review(w)?.evaluation;
 let evidence=|e:&follow_simulation::Evaluation|serde_json::to_vec(&(&e.game.events,e.game.events.iter().map(|x|(&x.step.native_logic,x.step.saved_shots)).collect::<Vec<_>>(),&e.game.metrics,&e.game.cup_result,e.utility,e.game.replays)).map_err(|e|e.to_string());
 if match_checkpoint::state_digest(&direct.game.state)?!=match_checkpoint::state_digest(&retained.game.state)? || evidence(&direct)?!=evidence(&retained)? {return Err("Selected private full/retained replay differs".into());}Ok(direct)
}
fn selected(r:&ResultSet)->Result<&Evaluation,String> {r.search.selected.and_then(|i|r.search.evaluations.get(i)).filter(|e|e.complete).ok_or("No completed selection".into())}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.path).map_err(|e|e.to_string())?;let session=Session::open(i.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.teams,i.seeds,save::Preparation::Saved,&i.context,None,i.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let frozen=match_checkpoint::state_digest(&state)?;
 let seed=preparation_advice::advise_with_health_candidate(&state,i.priority)?;let weights=seed.scoring_objectives;
 let options=Options{generations:1,candidates_per_generation:4,elites:1,match_budget:30};let mut results=vec![];
 for residual in if i.order%2==0 {[false,true]}else{[true,false]} {
  let mut evaluator=Evaluator::default();
  let broad=follow_search::refine(std::slice::from_ref(&state),&seed.selected.strategy,&Rules::default(),weights,&options,Refinement::Broad,&mut evaluator)?;
  let result=if residual {follow_search::refine_with_finishing_reserve(std::slice::from_ref(&state),&seed.selected.strategy,&Rules::default(),weights,&options,&mut evaluator)?}
   else {follow_search::refine(std::slice::from_ref(&state),&seed.selected.strategy,&Rules::default(),weights,&options,Refinement::Coordinated,&mut evaluator)?};
  if broad.search.matches>30 || result.search.matches>30 {return Err("Review attempt budget exceeded".into());}
  results.push((residual,broad,result));
 }
 results.sort_by_key(|(residual,_,_)|*residual);let (old,_,control)=&results[0];assert!(!old);
 let (_,_,experimental)=&results[1];let n=control.search.evaluations.len();
 if normalize(&results[0].1)?!=normalize(&results[1].1)? || experimental.search.evaluations.len()<n
  || normalize(&control.search.evaluations)?!=normalize(&experimental.search.evaluations[..n])? {return Err("Original Broad/coordinated comparisons changed".into());}
 if selected(experimental)?.worst_utility<selected(control)?.worst_utility {return Err("Completed incumbent was lost".into());}
 let mut cache=Vec::<(Vec<u8>,follow_simulation::Evaluation)>::new();
 let mut checked=|s:&Strategy|->Result<follow_simulation::Evaluation,String>{
  let key=serde_json::to_vec(&(&s.policy,s.objectives,s.management,&s.talks,&s.lineup,&s.edits)).map_err(|e|e.to_string())?;
  if let Some((_,g))=cache.iter().find(|(k,_)|*k==key) {return Ok(g.clone());}
  let g=run(&state,s,weights)?;cache.push((key,g.clone()));Ok(g)
 };
 let broad_game=checked(&selected(&results[0].1)?.strategy)?;let broad_private_digest=match_checkpoint::state_digest(&broad_game.game.state)?;
 if i.expected_broad_digest.as_ref().is_some_and(|h|*h!=broad_private_digest) {return Err("Old Broad private golden changed".into());}
 let mut arms=vec![];
 for (residual,broad,result) in results {
  let inherited_broad=selected(&broad)?.worst_utility>selected(&result)?.worst_utility;
  let selected=if inherited_broad {selected(&broad)?}else{selected(&result)?}.clone();let replay=checked(&selected.strategy)?;
  let outcome=&selected.outcomes[0];let g=&replay.game;
  if serde_json::to_vec(&(&outcome.metrics,outcome.score,&outcome.cup_result,outcome.utility,outcome.replays)).map_err(|e|e.to_string())?
   !=serde_json::to_vec(&(&g.metrics[0],g.score,&g.cup_result,replay.utility.ok_or("No selected utility")?,g.replays)).map_err(|e|e.to_string())? {return Err("Selected search outcome differs from full replay".into());}
  let private_digest=match_checkpoint::state_digest(&g.state)?;
  if !residual && i.expected_control_digest.as_ref().is_some_and(|h|*h!=private_digest) {return Err("Old coordinated private golden changed".into());}
  arms.push(Arm{kind:if residual {"residual"}else{"control"},broad,result,inherited_broad,selected,replay,private_digest});
 }
 let source_unchanged=frozen==match_checkpoint::state_digest(&state)? && session.save.bytes==bytes && std::fs::read(&i.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Review changed original source/private kickoff".into());}
 println!("{}",serde_json::to_string(&Output{arms,prefix_evaluations_exact:n,broad_private_digest,source_unchanged,order:i.order}).map_err(|e|e.to_string())?);Ok(())
}
