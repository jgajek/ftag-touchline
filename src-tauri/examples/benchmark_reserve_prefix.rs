//! Research-only paired CPU harness; includes source collection and both reviews.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,
 preparation_advice,follow_simulation as follow,match_policy::Policy,match_checkpoint};
use serde::Deserialize;use std::{path::PathBuf,io::{self,Read}};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input {source:Source,strategy:Strategy,requested:Objectives,mode:String}
fn signature(e:&follow::Evaluation)->Result<String,String> {
 use sha2::{Digest,Sha256};
 let mut audit=serde_json::to_value(&e.advisor).unwrap();audit.as_object_mut().unwrap().remove("policy_cache_hits");
 let data=serde_json::to_vec(&(match_checkpoint::state_digest(&e.game.state)?,&e.game.events,
 e.game.events.iter().map(|x|(&x.step.native_logic,x.step.saved_shots)).collect::<Vec<_>>(),
 &e.game.metrics,e.game.score,&e.game.cup_result,e.utility,&e.benefits,e.game.replays,e.game.decisions,
 e.game.complete,&e.game.stop,&e.game.failure,e.game.manager_policy_opportunity(),e.game.reserve_quality_opportunity(),audit)).map_err(|e|e.to_string())?;
 Ok(format!("{:x}",Sha256::digest(data)))
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&input.source.path).map_err(|e|e.to_string())?;let session=Session::open(input.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&session,input.source.teams,input.source.seeds,
    save::Preparation::Saved,&input.source.context,None,input.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let state=simulation_search::deploy(&initial,&input.strategy)?;
 let digest=match_checkpoint::state_digest(&state)?;
 let mut rules=Rules::default();input.strategy.configure_rules(&mut rules);
 let plan=Policy{label:"Reserve prefix validation".into(),policy:input.strategy.policy,objectives:input.strategy.objectives,management:input.strategy.management};
 let mut alternate:Policy=serde_json::from_value(serde_json::to_value(&plan).unwrap()).unwrap();
 let mut value=serde_json::to_value(alternate.management).unwrap();
 if !matches!(value["mode"].as_str(),Some("rest"|"tactical_rest")) {return Err("Declare a timed-rest source".into());}
 if value["reserve_choice"]=="quality" {value.as_object_mut().unwrap().remove("reserve_choice");}else{value["reserve_choice"]="quality".into();}
 alternate.management=serde_json::from_value(value).map_err(|e|e.to_string())?;
 let mut changed=rules.clone();changed.management[0]=alternate.management;
 let (baseline,actual,skipped,actual_forecasts,available)=match input.mode.as_str() {
 "fresh"=>{
  let baseline=follow::prepare_to_review(&state,&rules,&plan,input.requested)?.review(input.requested)?.evaluation;
  let actual=follow::prepare_to_review(&state,&changed,&alternate,input.requested)?.review(input.requested)?.evaluation;
  let forecasts=baseline.game.replays+actual.game.replays;
  (baseline,actual,0,forecasts,false)
 },
 "root"=>{
  let source=follow::prepare_to_review(&state,&rules,&plan,input.requested)?;
  let baseline=source.review(input.requested)?.evaluation;
  let reused=source.alternate_reserve_root(&state,&changed,&alternate)?;
  let available=reused.is_some();
  let (actual,skipped,forecasts)=if let Some(reused)=reused {
   let skipped=reused.control().game.replays;let reviewed=reused.review(input.requested)?;
   (reviewed.evaluation,skipped,reviewed.remaining_reported_forecasts)
  }else{let e=follow::prepare_to_review(&state,&changed,&alternate,input.requested)?.review(input.requested)?.evaluation;let f=e.game.replays;(e,0,f)};
  let total=baseline.game.replays+forecasts;(baseline,actual,skipped,total,available)
 },
 "collected"=>{
  let source=follow::prepare_reserve_source(&state,&rules,&plan,input.requested)?;
  let baseline=source.prepared().review(input.requested)?.evaluation;
  let reused=source.prepare_alternate(&changed,&alternate,input.requested)?;
  let available=reused.is_some();
  let (actual,skipped,forecasts)=if let Some(reused)=reused {
   let reviewed=reused.prepared.review(input.requested)?;
   (reviewed.evaluation,reused.skipped_reported_forecasts,reused.remaining_control_forecasts+reviewed.remaining_reported_forecasts)
  }else{let e=follow::prepare_to_review(&state,&changed,&alternate,input.requested)?.review(input.requested)?.evaluation;let f=e.game.replays;(e,0,f)};
  let total=baseline.game.replays+forecasts;(baseline,actual,skipped,total,available)
 },_=>return Err("Unknown benchmark mode".into())};
 if actual_forecasts+skipped!=baseline.game.replays+actual.game.replays {return Err("Invalid pair ledger".into());}
 if digest!=match_checkpoint::state_digest(&state)? || bytes!=std::fs::read(&input.source.path).map_err(|e|e.to_string())? {return Err("Benchmark changed source".into());}
 println!("{}",serde_json::json!({"mode":input.mode,"baseline_signature":signature(&baseline)?,"alternate_signature":signature(&actual)?,
 "complete":baseline.game.complete && actual.game.complete && baseline.game.failure.is_none() && actual.game.failure.is_none(),
 "baseline_score":baseline.game.score,"alternate_score":actual.game.score,"baseline_utility":baseline.utility,"alternate_utility":actual.utility,
 "historical_forecasts":baseline.game.replays+actual.game.replays,"actual_forecasts":actual_forecasts,"skipped_forecasts":skipped,
 "reuse_available":available,"source_unchanged":true}));Ok(())
}
