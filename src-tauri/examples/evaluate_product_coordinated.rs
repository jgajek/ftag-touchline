//! Actual product Broad-to-Coordinated review with bounded private reuse.
use ftag_editor::{editor::Session,simulation::{State,Rules},simulation_save as save,simulation_context::MatchContext,
 simulation_search,preparation_advice::{self,Advice},preparation_follow::{self,Mode},follow_search,
 follow_simulation,match_checkpoint,match_policy::Policy,simulation_adversarial::Strategy,simulation::Objectives,turn_search::Priority};
use serde::{Serialize,Deserialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Input {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool,
 #[serde(default)] priority:Priority,#[serde(default)] expected_broad_digest:Option<String>}
#[derive(Serialize)]
struct Output {state:State,broad:Advice,coordinated:Advice,cached_broad:Advice,cold:follow_search::ResultSet,
 broad_replay:follow_simulation::Evaluation,coordinated_replay:follow_simulation::Evaluation,cold_replay:follow_simulation::Evaluation,
 broad_digest:String,coordinated_digest:String,cold_digest:String,gain_over_broad:f64,gain_over_cold:f64,source_unchanged:bool}
fn normalize<T:Serialize+?Sized>(value:&T)->Result<serde_json::Value,String> {
    fn walk(v:&mut serde_json::Value) {match v {serde_json::Value::Object(m)=>{
        m.remove("elapsed_ms");for x in m.values_mut(){walk(x);}
    },serde_json::Value::Array(xs)=>for x in xs {walk(x);},_=>{}}}
    let mut v=serde_json::to_value(value).map_err(|e|e.to_string())?;walk(&mut v);Ok(v)
}
fn replay(state:&State,strategy:&Strategy,weights:Objectives)->Result<follow_simulation::Evaluation,String> {
    let deployed=simulation_search::deploy(state,strategy)?;
    let mut rules=Rules::default();strategy.configure_rules(&mut rules);
    let plan=Policy{label:strategy.label.clone(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
    let direct=follow_simulation::run(&deployed,&rules,&plan,weights,true)?;
    if !direct.game.complete || direct.game.failure.is_some() {return Err("Independent recommendation did not complete".into());}
    let retained=follow_simulation::prepare_to_review(&deployed,&rules,&plan,weights)?.review(weights)?.evaluation;
    let events=|e:&follow_simulation::Evaluation|serde_json::to_vec(&(&e.game.events,
        e.game.events.iter().map(|x|(&x.step.native_logic,x.step.saved_shots)).collect::<Vec<_>>(),&e.game.metrics,e.utility,e.game.replays)).map_err(|e|e.to_string());
    if match_checkpoint::state_digest(&direct.game.state)?!=match_checkpoint::state_digest(&retained.game.state)?
        || events(&direct)?!=events(&retained)? {return Err("Selected private state/events/metrics/utility/forecast replay differs".into());}
    Ok(direct)
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&i.path).map_err(|e|e.to_string())?;let session=Session::open(i.path.clone())?;
 let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.teams,i.seeds,save::Preparation::Saved,&i.context,None,i.human_home)?;
 let state=preparation_advice::human_perspective(&state)?;let frozen=match_checkpoint::state_digest(&state)?;
 let broad=preparation_follow::advise(&state,i.priority,true,false,Mode::Broad)?;
 let seed=preparation_advice::advise_with_health_candidate(&state,i.priority)?;
 let options=simulation_search::Options{generations:1,candidates_per_generation:4,elites:1,match_budget:30};
 let cold=follow_search::optimize_with_protected_attack(std::slice::from_ref(&state),&seed.selected.strategy,&Rules::default(),seed.scoring_objectives,&options,false)?;
 let coordinated=preparation_follow::advise(&state,i.priority,true,false,Mode::Coordinated)?;
 let cached_broad=preparation_follow::advise(&state,i.priority,true,false,Mode::Broad)?;
 for advice in [&broad,&coordinated] {
  let review=advice.follow.as_ref().ok_or("Missing product review")?;
  if !review.scored || review.attempts>30 || review.work.is_none() {return Err("Product review completeness, budget or work invalid".into());}
 }
 if coordinated.selected.utility<broad.selected.utility || cached_broad.selected.utility<coordinated.selected.utility || !cached_broad.cache_hit
  || cached_broad.follow.as_ref().unwrap().work.is_some() {return Err("Best completed plan was not retained, or cached work was misreported".into());}
 let mut cache=Vec::<(Vec<u8>,follow_simulation::Evaluation)>::new();
 let mut checked=|strategy:&Strategy|->Result<follow_simulation::Evaluation,String>{
  let key=serde_json::to_vec(&(&strategy.policy,&strategy.objectives,&strategy.management,&strategy.talks,&strategy.lineup,&strategy.edits)).map_err(|e|e.to_string())?;
  if let Some((_,g))=cache.iter().find(|(k,_)|*k==key) {return Ok(g.clone());}
  let g=replay(&state,strategy,seed.scoring_objectives)?;cache.push((key,g.clone()));Ok(g)
 };
 let broad_replay=checked(&broad.selected.strategy)?;let coordinated_replay=checked(&coordinated.selected.strategy)?;
 let cached_replay=checked(&cached_broad.selected.strategy)?;
 let selected=&cold.search.evaluations[cold.search.selected.ok_or("No completed cold control")?];
 let cold_replay=checked(&selected.strategy)?;
 for (advice,g) in [(&broad,&broad_replay),(&coordinated,&coordinated_replay),(&cached_broad,&cached_replay)] {
  if serde_json::to_vec(&(&advice.selected.metrics,advice.selected.score,&advice.selected.cup_result,advice.selected.utility)).map_err(|e|e.to_string())?
   !=serde_json::to_vec(&(&g.game.metrics[0],g.game.score,&g.game.cup_result,g.utility.ok_or("Missing replay utility")?)).map_err(|e|e.to_string())? {
   return Err("Product selected metrics/score/cup/utility differ from replay".into());
  }
 }
 let o=&selected.outcomes[0];let g=&cold_replay;
 if serde_json::to_vec(&(&o.metrics,o.score,&o.cup_result,o.utility,o.replays)).map_err(|e|e.to_string())?
  !=serde_json::to_vec(&(&g.game.metrics[0],g.game.score,&g.game.cup_result,g.utility.ok_or("Missing cold replay utility")?,g.game.replays)).map_err(|e|e.to_string())? {return Err("Cold control replay differs".into());}
 let broad_digest=match_checkpoint::state_digest(&broad_replay.game.state)?;
 if i.expected_broad_digest.as_ref().is_some_and(|h|*h!=broad_digest) {return Err("Old Broad private golden changed".into());}
 let coordinated_digest=match_checkpoint::state_digest(&coordinated_replay.game.state)?;let cold_digest=match_checkpoint::state_digest(&cold_replay.game.state)?;
 let gain_over_broad=coordinated.selected.utility-broad.selected.utility;let gain_over_cold=coordinated.selected.utility-selected.worst_utility.unwrap();
 let source_unchanged=frozen==match_checkpoint::state_digest(&state)? && session.save.bytes==bytes && std::fs::read(&i.path).map_err(|e|e.to_string())?==bytes;
 if !source_unchanged {return Err("Product review changed source save or private kickoff".into());}
 println!("{}",serde_json::to_string(&Output{state,broad,coordinated,cached_broad,cold,broad_replay,coordinated_replay,cold_replay,broad_digest,coordinated_digest,cold_digest,gain_over_broad,gain_over_cold,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
