//! Exercise the bounded evaluator across reserve directions and global weights.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,preparation_advice,
 follow_search::Evaluator,match_checkpoint};
use serde::Deserialize;use std::{path::PathBuf,io::{self,Read}};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input {source:Source,strategy:Strategy,requested:Objectives}
fn normalized(e:&ftag_editor::simulation_search::Evaluation)->serde_json::Value {
 let mut v=serde_json::to_value(e).unwrap();
 for o in v["outcomes"].as_array_mut().unwrap(){o.as_object_mut().unwrap().remove("elapsed_ms");o.as_object_mut().unwrap().remove("reused_scenario");}
 v
}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&input.source.path).map_err(|e|e.to_string())?;let session=Session::open(input.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&session,input.source.teams,input.source.seeds,
 save::Preparation::Saved,&input.source.context,None,input.source.human_home)?;
 let state=preparation_advice::human_perspective(&initial)?;let digest=match_checkpoint::state_digest(&state)?;
 let a=input.strategy;let mut b=a.clone();let mut management=serde_json::to_value(a.management).unwrap();
 if !matches!(management["mode"].as_str(),Some("rest"|"tactical_rest")){return Err("Expected timed rest".into());}
 if management["reserve_choice"]=="quality"{management.as_object_mut().unwrap().remove("reserve_choice");}
 else{management["reserve_choice"]="quality".into();}
 b.management=serde_json::from_value(management).map_err(|e|e.to_string())?;
 let w=input.requested;let mut changed=w;changed.positional_xp+=1.;
 let sequence=[(&a,w),(&b,w),(&b,changed),(&a,changed),(&a,w),(&b,w)];
 let mut cached=Evaluator::default();let mut used=0;let mut calls=vec![];
 for (strategy,weights) in sequence {
  let before=used;let result=cached.evaluate_remaining(std::slice::from_ref(&state),strategy.clone(),0,&Rules::default(),&weights,&mut used,100)?;
  let mut independent=Evaluator::default();let mut fresh_used=0;
  let fresh=independent.evaluate_remaining(std::slice::from_ref(&state),strategy.clone(),0,&Rules::default(),&weights,&mut fresh_used,100)?;
  if normalized(&result)!=normalized(&fresh){return Err("Cached reserve/weight result differs from independent execution".into());}
  if !result.complete{return Err("Declared cache test is incomplete; no efficacy result".into());}
  calls.push(serde_json::json!({"management":strategy.management,"weights":weights,"logical_attempts":used-before,
   "independent_attempts":fresh_used,"utility":result.worst_utility,"exact":true}));
 }
 if digest!=match_checkpoint::state_digest(&state)? || bytes!=std::fs::read(&input.source.path).map_err(|e|e.to_string())? {return Err("Cache exercise changed source".into());}
 println!("{}",serde_json::json!({"calls":calls,"work":cached.work,"independent_checks":6,"source_unchanged":true,"logical_attempts":used}));Ok(())
}
