//! Inspect actual proposed reserve parents without altering cache behavior.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,
 preparation_advice,follow_simulation as follow,match_policy::Policy,match_checkpoint};
use serde::Deserialize;use std::{path::PathBuf,io::{self,Read}};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input {source:Source,strategy:Strategy,requested:Objectives}
fn main()->Result<(),String> {
 let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
 let input:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
 let bytes=std::fs::read(&input.source.path).map_err(|e|e.to_string())?;let session=Session::open(input.source.path.clone())?;
 let initial=save::prepare_managed_opponent_oriented_seeded_match(&session,input.source.teams,input.source.seeds,
    save::Preparation::Saved,&input.source.context,None,input.source.human_home)?;
 let initial=preparation_advice::human_perspective(&initial)?;let state=simulation_search::deploy(&initial,&input.strategy)?;
 let digest=match_checkpoint::state_digest(&state)?;
 let mut rules=Rules::default();input.strategy.configure_rules(&mut rules);
 let plan=Policy{label:"Follow preparation evaluation".into(),policy:input.strategy.policy,objectives:input.strategy.objectives,management:input.strategy.management};
 let source=follow::prepare_to_review(&state,&rules,&plan,input.requested)?;
 let mut alternate=plan.clone();let mut management=serde_json::to_value(alternate.management).unwrap();
 if !matches!(management["mode"].as_str(),Some("rest"|"tactical_rest")){return Err("Expected timed rest".into());}
 if management["reserve_choice"]=="quality"{management.as_object_mut().unwrap().remove("reserve_choice");}
 else{management["reserve_choice"]="quality".into();}
 alternate.management=serde_json::from_value(management).map_err(|e|e.to_string())?;
 let mut changed=rules.clone();changed.management[0]=alternate.management;
 let eligible=source.alternate_reserve_root(&state,&changed,&alternate)?.is_some();
 if digest!=match_checkpoint::state_digest(&state)? || bytes!=std::fs::read(&input.source.path).map_err(|e|e.to_string())?{return Err("Inspector changed source".into());}
 println!("{}",serde_json::json!({"initial_digest":match_checkpoint::state_digest(&initial)?,"deployed_digest":digest,
 "has_review_root":source.has_review_root(),"prior_disagreement":source.control().game.reserve_quality_opportunity(),
 "eligible":eligible,"control_complete":source.control().game.complete,"control_failure":source.control().game.failure,
 "control_decisions":source.control().game.decisions,"control_forecasts":source.control().game.replays,"source_unchanged":true}));Ok(())
}
