//! Actual reserves-to-Broad reuse versus independently replayed cold controls.
use ftag_editor::{editor::Session,simulation::{State,Rules,Objectives},simulation_save as save,simulation_context::MatchContext,
    simulation_adversarial::Strategy,simulation_search,preparation_advice::{self,Advice},preparation_follow::{self,Mode},
    follow_simulation,match_policy::Policy,match_checkpoint,turn_search::Priority};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]
struct Input {source:Source,old_strategy:Strategy,requested:Objectives,expected_old_digest:String,expected_old_utility:f64}
#[derive(Serialize)]
struct Output {reserves:Advice,advice:Advice,old_replay:follow_simulation::Evaluation,selected_replay:follow_simulation::Evaluation,
    old_final_digest:String,selected_final_digest:String,utility_gain:f64,source_unchanged:bool}
fn run(state:&State,s:&Strategy,w:Objectives)->Result<follow_simulation::Evaluation,String> {
    let state=simulation_search::deploy(state,s)?;let mut rules=Rules::default();s.configure_rules(&mut rules);
    let plan=Policy{label:s.label.clone(),policy:s.policy.clone(),objectives:s.objectives,management:s.management};
    let game=follow_simulation::run(&state,&rules,&plan,w,true)?;
    if !game.game.complete || game.game.failure.is_some() {return Err("Selected/control Follow match did not complete".into());}
    Ok(game)
}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;let session=Session::open(i.source.path.clone())?;let original=session.save.bytes.clone();
    let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
    let state=preparation_advice::human_perspective(&state)?;let frozen=match_checkpoint::state_digest(&state)?;
    let reserves=preparation_follow::advise(&state,Priority::Balanced,true,false,Mode::Reserves)?;
    let advice=preparation_follow::advise(&state,Priority::Balanced,true,false,Mode::Broad)?;
    if advice.selected.utility<reserves.selected.utility {return Err("Earlier completed reserve plan was lost".into());}
    let review=advice.follow.as_ref().ok_or("Missing Broad review")?;
    if !review.scored || review.attempts>30 || serde_json::to_vec(&advice.scoring_objectives).unwrap()!=serde_json::to_vec(&i.requested).unwrap() {
        return Err("Broad priorities, completeness or work bound differs".into());
    }
    let old_replay=run(&state,&i.old_strategy,i.requested)?;let old_final_digest=match_checkpoint::state_digest(&old_replay.game.state)?;
    if old_final_digest!=i.expected_old_digest || old_replay.utility!=Some(i.expected_old_utility) {return Err("Old valid plan control changed".into());}
    let semantic=|s:&Strategy|serde_json::to_vec(&(&s.policy,s.objectives,s.management,&s.talks,&s.lineup,&s.edits)).map_err(|e|e.to_string());
    let selected_replay=if semantic(&i.old_strategy)?==semantic(&advice.selected.strategy)? {old_replay.clone()}else{run(&state,&advice.selected.strategy,i.requested)?};
    if selected_replay.utility!=Some(advice.selected.utility) || selected_replay.game.score!=advice.selected.score
        || serde_json::to_vec(&(&selected_replay.game.metrics[0],&selected_replay.game.cup_result)).unwrap()!=serde_json::to_vec(&(&advice.selected.metrics,&advice.selected.cup_result)).unwrap() {
        return Err("Actual advisor selection differs from independent replay".into());
    }
    let s=&advice.selected.strategy;let deployed=simulation_search::deploy(&state,s)?;let mut rules=Rules::default();s.configure_rules(&mut rules);
    let plan=Policy{label:s.label.clone(),policy:s.policy.clone(),objectives:s.objectives,management:s.management};
    let retained=follow_simulation::prepare_to_review(&deployed,&rules,&plan,i.requested)?.review(i.requested)?.evaluation;
    let selected_final_digest=match_checkpoint::state_digest(&selected_replay.game.state)?;
    let evidence=|g:&follow_simulation::Evaluation|serde_json::to_vec(&(&g.game.events,g.game.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>(),&g.game.metrics,g.utility,g.game.replays)).unwrap();
    if selected_final_digest!=match_checkpoint::state_digest(&retained.game.state)? || evidence(&selected_replay)!=evidence(&retained) {return Err("Selected retained-prefix replay differs".into());}
    let source_unchanged=frozen==match_checkpoint::state_digest(&state)? && session.save.bytes==original && std::fs::read(&i.source.path).map_err(|e|e.to_string())?==bytes;
    if !source_unchanged {return Err("Broad verification changed source".into());}
    let utility_gain=advice.selected.utility-i.expected_old_utility;
    println!("{}",serde_json::to_string(&Output{reserves,advice,old_replay,selected_replay,old_final_digest,selected_final_digest,utility_gain,source_unchanged}).map_err(|e|e.to_string())?);Ok(())
}
