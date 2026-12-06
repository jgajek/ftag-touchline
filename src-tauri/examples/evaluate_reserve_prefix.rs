//! Research-only reserve-prefix reuse against independent complete executions.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_save as save,
 simulation_context::MatchContext,simulation_adversarial::Strategy,simulation_search,
 preparation_advice,follow_simulation as follow,match_policy::Policy,match_checkpoint};
use serde::{Deserialize,Serialize};use std::{path::PathBuf,io::{self,Read}};
#[derive(Deserialize)]struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]struct Input {source:Source,strategy:Strategy,requested:Objectives}
#[derive(Serialize)]struct Output {baseline_exact:bool,alternate_exact:bool,source_unchanged:bool,
 complete:bool,score:[f32;2],utility:Option<f64>,skipped_decisions:usize,skipped_forecasts:usize,
 fresh_forecasts:usize,remaining_control_forecasts:usize,remaining_review_forecasts:usize,actual_alternate_forecasts:usize,
 reserve_prefix_available:bool,baseline_final:String,alternate_final:String}
fn exact(a:&follow::Evaluation,b:&follow::Evaluation)->Result<bool,String> {
 let metadata=|e:&follow::Evaluation| {
    let mut audit=serde_json::to_value(&e.advisor).unwrap();audit.as_object_mut().unwrap().remove("policy_cache_hits");
    serde_json::to_vec(&(&e.game.events,
    e.game.events.iter().map(|x|(&x.step.native_logic,x.step.saved_shots)).collect::<Vec<_>>(),
    &e.game.metrics,e.game.score,&e.game.cup_result,e.utility,&e.benefits,e.game.replays,e.game.decisions,
    e.game.complete,&e.game.stop,&e.game.failure,e.game.manager_policy_opportunity(),e.game.reserve_quality_opportunity(),audit)).map_err(|e|e.to_string())};
 Ok(match_checkpoint::state_digest(&a.game.state)?==match_checkpoint::state_digest(&b.game.state)? && metadata(a)?==metadata(b)?)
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
 let full_baseline=follow::run(&state,&rules,&plan,input.requested,true)?;
 let source=follow::prepare_reserve_source(&state,&rules,&plan,input.requested)?;
 let baseline=source.prepared().review(input.requested)?.evaluation;
 if !exact(&full_baseline,&baseline)? {return Err("Reserve collection changed the source evaluation".into());}
 let fresh=follow::run(&state,&changed,&alternate,input.requested,true)?;
 let reused=source.prepare_alternate(&changed,&alternate,input.requested)?;
 let available=reused.is_some();
 let (actual,skipped_decisions,skipped_forecasts,control_forecasts,review_forecasts)=if let Some(reused)=reused {
    let reviewed=reused.prepared.review(input.requested)?;
    (reviewed.evaluation,reused.skipped_decisions,reused.skipped_reported_forecasts,reused.remaining_control_forecasts,reviewed.remaining_reported_forecasts)
 }else{(follow::run(&state,&changed,&alternate,input.requested,true)?,0,0,fresh.game.replays,0)};
 if !exact(&fresh,&actual)? {return Err("Reused alternate differs from independent full execution".into());}
 let actual_forecasts=control_forecasts+review_forecasts;
 if actual_forecasts+skipped_forecasts!=fresh.game.replays {return Err("Reserve-prefix work ledger differs from historical forecasts".into());}
 if digest!=match_checkpoint::state_digest(&state)? || bytes!=std::fs::read(&input.source.path).map_err(|e|e.to_string())? {return Err("Reserve-prefix research changed its source".into());}
 println!("{}",serde_json::to_string(&Output{baseline_exact:true,alternate_exact:true,source_unchanged:true,
    complete:actual.game.complete && actual.game.failure.is_none(),score:actual.game.score,utility:actual.utility,
    skipped_decisions,skipped_forecasts,fresh_forecasts:fresh.game.replays,remaining_control_forecasts:control_forecasts,
    remaining_review_forecasts:review_forecasts,actual_alternate_forecasts:actual_forecasts,reserve_prefix_available:available,
    baseline_final:match_checkpoint::state_digest(&baseline.game.state)?,alternate_final:match_checkpoint::state_digest(&actual.game.state)?}).map_err(|e|e.to_string())?);Ok(())
}
