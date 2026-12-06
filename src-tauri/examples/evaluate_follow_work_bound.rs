//! Research proof for staged reservation; does not change the product search.
use ftag_editor::{editor::Session,simulation::{Rules,Objectives},simulation_adversarial::Strategy,
    simulation_save as save,simulation_context::MatchContext,simulation_search,follow_simulation,
    follow_search::Evaluator,match_checkpoint,match_policy::Policy};
use serde::{Deserialize,Serialize};
use std::{io::{self,Read},path::PathBuf};
#[derive(Deserialize)]
struct Source {path:PathBuf,teams:[u32;2],seeds:save::OpponentPreparationSeeds,context:MatchContext,human_home:bool}
#[derive(Deserialize)]
struct Input {source:Source,strategy:Strategy,requested:Objectives,expected_final_digest:String,used:usize,budget:usize,expected_cost:usize}
#[derive(Serialize)]
struct Output {final_digest:String,remaining_bound:usize,inspection_forecasts:usize,total_cost:usize,utility:Option<f64>,
    direct_replays:usize,staged_work:ftag_editor::follow_search::Work,deferred_work:ftag_editor::follow_search::Work,
    exact_private_state_events_metrics:bool,save_and_input_unchanged:bool}
fn main()->Result<(),String> {
    let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let i:Input=serde_json::from_str(raw.trim_start_matches('\u{feff}')).map_err(|e|e.to_string())?;
    let bytes=std::fs::read(&i.source.path).map_err(|e|e.to_string())?;
    let session=Session::open(i.source.path.clone())?;let original=session.save.bytes.clone();
    let state=save::prepare_managed_opponent_oriented_seeded_match(&session,i.source.teams,i.source.seeds,
        save::Preparation::Saved,&i.source.context,None,i.source.human_home)?;
    let input_hash=match_checkpoint::state_digest(&state)?;
    let deployed=simulation_search::deploy(&state,&i.strategy)?;
    let mut rules=Rules::default();i.strategy.configure_rules(&mut rules);
    let plan=Policy{label:"Follow preparation evaluation".into(),policy:i.strategy.policy.clone(),objectives:i.strategy.objectives,management:i.strategy.management};
    let direct=follow_simulation::run(&deployed,&rules,&plan,i.requested,true)?;
    if !direct.game.complete || direct.game.failure.is_some() {return Err("Expected a completed control".into());}
    let final_digest=match_checkpoint::state_digest(&direct.game.state)?;
    if final_digest!=i.expected_final_digest {return Err("Recorded private final state changed".into());}
    let prepared=follow_simulation::prepare_to_review(&deployed,&rules,&plan,i.requested)?;
    let work_bound=prepared.remaining_work_bound(i.requested)?;
    let remaining_bound=work_bound.attempts;
    if remaining_bound!=prepared.remaining_attempt_bound(i.requested)? {return Err("Unstable work bound".into());}
    let resumed=prepared.review(i.requested)?.evaluation;
    // Cache-hit telemetry depends on preceding controls; historical forecast
    // counts and all gameplay/review decisions must remain identical.
    let events=|e:&follow_simulation::Evaluation| {let mut audit=e.advisor.clone();audit.policy_cache_hits=0;
        serde_json::to_vec(&(&e.game.events,
        e.game.events.iter().map(|x|(&x.step.native_logic,x.step.saved_shots)).collect::<Vec<_>>(),
        &e.game.metrics,e.utility,e.game.replays,&audit)).map_err(|e|e.to_string())};
    if match_checkpoint::state_digest(&resumed.game.state)?!=final_digest || events(&direct)?!=events(&resumed)? {
        return Err("Bound inspection changed state, events, metrics, utility or forecast accounting".into());
    }
    if 1+remaining_bound!=i.expected_cost || i.used+i.expected_cost!=i.budget {return Err("Incorrect declared budget fixture".into());}
    let mut legacy=Evaluator::default();let mut old_used=i.used;
    let old=legacy.evaluate(&[state.clone()],i.strategy.clone(),2,&rules,&i.requested,&mut old_used,i.budget)?;
    if old.complete || old_used!=i.used || !old.outcomes.is_empty() {return Err("Legacy reservation unexpectedly fit".into());}
    let mut staged=Evaluator::default();let mut used=i.used;
    let evaluated=staged.evaluate_remaining(&[state.clone()],i.strategy.clone(),2,&rules,&i.requested,&mut used,i.budget)?;
    if !evaluated.complete || used!=i.budget || evaluated.worst_utility!=direct.utility || evaluated.outcomes[0].replays!=direct.game.replays {
        return Err("Staged evaluation failed exact budget/utility/cost comparison".into());
    }
    let mut deferred=Evaluator::default();let mut tight_used=i.used;
    let tight=deferred.evaluate_remaining(&[state.clone()],i.strategy.clone(),2,&rules,&i.requested,&mut tight_used,i.budget-1)?;
    if tight.complete || tight.worst_utility.is_some() || !tight.outcomes.is_empty() || tight_used!=i.used+1 {
        return Err("Insufficient continuation budget was scored or mischarged".into());
    }
    let completed=deferred.evaluate_remaining(&[state.clone()],i.strategy.clone(),2,&rules,&i.requested,&mut tight_used,i.budget)?;
    if !completed.complete || tight_used!=i.budget || completed.worst_utility!=direct.utility || deferred.work.control_matches!=1 {
        return Err("Deferred prefix was not resumed exactly once".into());
    }
    let cached=deferred.evaluate_remaining(&[state.clone()],i.strategy,2,&rules,&i.requested,&mut tight_used,i.budget)?;
    if !cached.complete || tight_used!=i.budget || cached.worst_utility!=direct.utility || deferred.work.completed_cache_hits!=1 {
        return Err("Completed cache reuse changed score or charged work".into());
    }
    if staged.work.reservation_forecasts!=work_bound.inspection_forecasts || deferred.work.reservation_forecasts!=work_bound.inspection_forecasts
        || staged.work.reservation_inspections!=1 || deferred.work.reservation_inspections!=1 || deferred.work.reservation_cache_hits!=1 {
        return Err("Reservation forecast work was omitted or repeated".into());
    }
    let unchanged=input_hash==match_checkpoint::state_digest(&state)? && session.save.bytes==original
        && std::fs::read(&i.source.path).map_err(|e|e.to_string())?==bytes;
    if !unchanged {return Err("Source mutated".into());}
    println!("{}",serde_json::to_string(&Output{final_digest,remaining_bound,inspection_forecasts:work_bound.inspection_forecasts,total_cost:used-i.used,utility:direct.utility,
        direct_replays:direct.game.replays,staged_work:staged.work,deferred_work:deferred.work,
        exact_private_state_events_metrics:true,save_and_input_unchanged:unchanged}).map_err(|e|e.to_string())?);
    Ok(())
}
