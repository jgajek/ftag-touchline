//! Conditional policy comparison after all existing full Follow refinements.
//! Only unused caller budget may pay for a new control or retained tail.
use super::{Evaluator,ResultSet};
use crate::{format::Result,simulation::{State,Rules,Objectives},simulation_search,
    simulation_adversarial::Strategy};
use serde::Serialize;
#[derive(Clone,Serialize)]
pub struct Trial {pub strategy:Strategy,pub evaluation_index:Option<usize>,pub attempts:usize,
    pub complete:bool,pub selected:bool,pub utility:Option<f64>,pub reason:String}
#[derive(Clone,Serialize)]
pub struct Report {pub incumbent:Option<simulation_search::Evaluation>,pub used_before:usize,
    pub budget:usize,pub proposed:usize,pub trials:Vec<Trial>,pub extra_attempts:usize,pub cost:Cost,pub stop:String}
/// Actual work performed by this stage, separate from historical outcome costs.
/// Cached advice retains this original ledger; consult the enclosing cache flag.
#[derive(Clone,Default,Serialize)]
pub struct Cost {pub reported_forecasts:usize,pub inspection_forecasts:usize,
    pub completed_cache_hits:usize,pub elapsed_ms:u64}
fn outcome_reason(e:&simulation_search::Evaluation)->String {
    if let Some(error)=&e.invalid {format!("Unavailable: {error}")}
    else if let Some(failure)=e.outcomes.iter().find_map(|o|o.failure.as_ref()) {
        format!("Native continuation remains unknown: {}",failure.message)
    }
    else if !e.complete {"Deferred or incomplete Follow continuation remains unknown".into()}
    else {"Completed full Follow utility comparison".into()}
}

/// Append to a result evaluated from these same private kickoffs, rules and
/// weights with this caller-owned evaluator. Never reserves another budget.
pub fn compare(states:&[State],result:&mut ResultSet,rules:&Rules,weights:&Objectives,
    budget:usize,evaluator:&mut Evaluator)->Result<()> {
    if result.manager_changes.is_some() {return Err("Manager review has already been applied to this result".into());}
    let proposals=crate::preparation_manager_changes::proposals(&result.search)?;
    result.manager_changes=compare_proposals(states,result,rules,weights,budget,evaluator,proposals)?;
    Ok(())
}
/// Shared complete-outcome selection; callers supply bounded, private proposals.
pub(super) fn compare_proposals(states:&[State],result:&mut ResultSet,rules:&Rules,weights:&Objectives,
    budget:usize,evaluator:&mut Evaluator,proposals:Vec<Strategy>)->Result<Option<Report>> {
    weights.validate()?;
    if states.len()!=result.search.scenario_count {return Err("Policy review scenario count differs".into());}
    if result.search.matches>budget {return Err("Policy review cannot reduce an already spent Follow budget".into());}
    if serde_json::to_vec(weights).unwrap()!=serde_json::to_vec(&result.search.scoring_objectives).unwrap() {
        return Err("Policy review priorities differ from the completed Follow comparison".into());
    }
    if proposals.is_empty() {return Ok(None);}
    let started=std::time::Instant::now();let before=result.search.matches;
    let before_work=result.work.clone();
    let mut review=Report{incumbent:simulation_search::ranked(&result.search.evaluations).first()
        .map(|&i|result.search.evaluations[i].clone()),used_before:before,budget,proposed:proposals.len(),
        trials:vec![],extra_attempts:0,cost:Cost::default(),stop:"Compared relevant match policies".into()};
    evaluator.work=result.work.clone();
    let generation=result.search.generations.len();
    for strategy in proposals {
        if result.search.matches>=budget {review.stop="No unused Follow budget; incumbent retained".into();break;}
        let start=result.search.matches;
        let mut trial=Trial{strategy:strategy.clone(),evaluation_index:None,attempts:0,complete:false,
            selected:false,utility:None,reason:String::new()};
        match evaluator.evaluate_remaining(states,strategy,generation,rules,weights,&mut result.search.matches,budget) {
            Ok(e)=>{
                trial.complete=e.complete;trial.utility=e.worst_utility;
                trial.reason=outcome_reason(&e);
                if e.outcomes.is_empty() && e.invalid.is_none() {review.stop="Insufficient unused budget; continuation deferred".into();}
                let index=result.search.evaluations.len();result.search.evaluations.push(e);trial.evaluation_index=Some(index);
                while result.search.generations.len()<=generation {result.search.generations.push(vec![]);}
                result.search.generations[generation].push(index);
            },
            Err(error)=>trial.reason=format!("Evaluation unavailable; incumbent retained: {error}"),
        }
        trial.attempts=result.search.matches-start;review.trials.push(trial);
    }
    let order=simulation_search::ranked(&result.search.evaluations);result.search.selected=order.first().copied();
    result.search.pareto_front=order.iter().copied().filter(|&a|!order.iter().any(|&b|
        simulation_search::dominates(&result.search.evaluations[b],&result.search.evaluations[a],weights))).collect();
    result.search.reused_matches=result.search.evaluations.iter().flat_map(|e|&e.outcomes).filter(|o|o.reused_scenario.is_some()).count();
    for t in &mut review.trials {t.selected=t.evaluation_index.is_some() && t.evaluation_index==result.search.selected;}
    if let Some(coverage)=&mut result.formation {
        for trial in [coverage.directed_attack.as_mut().and_then(|r|r.trial.as_mut()),
            coverage.finishing_reserve.as_mut().and_then(|r|r.trial.as_mut())].into_iter().flatten() {
            trial.selected=result.search.selected==Some(trial.evaluation_index);
        }
        if let Some(counterplay)=&mut coverage.counterplay {
            let selected=result.search.selected.map(|i|simulation_search::key(&result.search.evaluations[i].strategy)).transpose()?;
            for t in &mut counterplay.trials {t.selected=t.complete && selected.as_ref()==Some(&simulation_search::key(&t.proposal.strategy)?);}
        }
    }
    review.extra_attempts=result.search.matches-before;
    if review.stop=="Compared relevant match policies" && !review.trials.is_empty()
        && review.trials.iter().all(|t|!t.complete) {
        review.stop="No completed policy alternative; incumbent retained".into();
    }
    result.search.elapsed_ms+=started.elapsed().as_millis() as u64;
    result.work=std::mem::take(&mut evaluator.work);
    review.cost=Cost{
        reported_forecasts:result.work.worked_reported_forecasts.saturating_sub(before_work.worked_reported_forecasts),
        inspection_forecasts:result.work.reservation_forecasts.saturating_sub(before_work.reservation_forecasts),
        completed_cache_hits:result.work.completed_cache_hits.saturating_sub(before_work.completed_cache_hits),
        elapsed_ms:started.elapsed().as_millis() as u64,
    };
    if let Some(manager)=&mut result.manager_changes {for t in &mut manager.trials {t.selected=t.evaluation_index.is_some() && t.evaluation_index==result.search.selected;}}
    if result.work.budget_deferrals>0 {result.search.stop="Insufficient reserved Follow budget".into();}
    Ok(Some(review))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->(State,ResultSet) {
        let state=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let mut search=crate::preparation_manager_changes::tests::search();
        search.evaluations[0].strategy.policy=crate::turn_search::Options{beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()};
        (state,ResultSet{search,work:Default::default(),formation:None,manager_changes:None})
    }
    #[test]
    fn unknown_review_preserves_the_specific_native_failure_reason() {
        let (_,result)=fixture();let mut e=result.search.evaluations[0].clone();e.complete=false;e.worst_utility=None;
        let message="Native AI chose a non-placement command during free_kick setup";
        e.outcomes[0].complete=false;
        e.outcomes[0].failure=Some(crate::simulation_failure::Failure::classify(message.into(),true,Some("free_kick")));
        let reason=outcome_reason(&e);assert!(reason.contains(message));assert!(reason.contains("unknown"));
    }
    #[test]
    fn agreement_spends_no_attempts_and_does_not_add_a_review() {
        let (state,mut result)=fixture();result.search.evaluations[0].outcomes[0].manager_change_opportunity=false;
        compare(&[state],&mut result,&Rules::default(),&Objectives::default(),30,&mut Evaluator::default()).unwrap();
        assert_eq!(result.search.matches,1);assert_eq!(result.search.evaluations.len(),1);assert!(result.manager_changes.is_none());
        assert_eq!(result.work.control_matches,0);
    }
    #[test]
    fn spent_budget_preserves_the_completed_incumbent_without_starting_a_control() {
        let (state,mut result)=fixture();let old=serde_json::to_vec(&result.search.evaluations[0]).unwrap();
        compare(&[state],&mut result,&Rules::default(),&Objectives::default(),1,&mut Evaluator::default()).unwrap();
        let review=result.manager_changes.as_ref().unwrap();
        assert_eq!(review.extra_attempts,0);assert_eq!(review.proposed,1);assert!(review.trials.is_empty());
        assert_eq!(review.cost.reported_forecasts,0);assert_eq!(review.cost.inspection_forecasts,0);
        assert_eq!(review.cost.completed_cache_hits,0);
        assert_eq!(serde_json::to_vec(review.incumbent.as_ref().unwrap()).unwrap(),old);
        assert_eq!(result.search.selected,Some(0));assert_eq!(result.search.evaluations.len(),1);
    }
    #[test]
    fn one_unused_unit_can_collect_an_unknown_control_but_never_spend_another_budget() {
        let (state,mut result)=fixture();let mut evaluator=Evaluator::default();
        let rules=Rules{max_decisions:1,..Default::default()};
        compare(std::slice::from_ref(&state),&mut result,&rules,&Objectives::default(),2,&mut evaluator).unwrap();
        let review=result.manager_changes.as_ref().unwrap();assert_eq!(review.extra_attempts,1);
        assert_eq!(review.trials.len(),1);let trial=&review.trials[0];
        assert_eq!(trial.attempts,1);assert!(!trial.complete && !trial.selected && trial.utility.is_none());
        assert_eq!(result.search.matches,2);assert_eq!(result.search.selected,Some(0));assert_eq!(result.work.control_matches,1);
        assert_eq!(review.cost.reported_forecasts,result.work.worked_reported_forecasts);
        assert_eq!(review.cost.inspection_forecasts,result.work.reservation_forecasts);
        assert!(compare(&[state],&mut result,&rules,&Objectives::default(),2,&mut evaluator).is_err());
    }
    #[test]
    fn inconsistent_budget_scenarios_or_priorities_are_rejected_before_work() {
        let (state,mut result)=fixture();let mut evaluator=Evaluator::default();
        assert!(compare(std::slice::from_ref(&state),&mut result,&Rules::default(),&Objectives::default(),0,&mut evaluator).is_err());
        assert!(compare(&[],&mut result,&Rules::default(),&Objectives::default(),2,&mut evaluator).is_err());
        assert!(compare(&[state],&mut result,&Rules::default(),&Objectives{energy:4.,..Default::default()},2,&mut evaluator).is_err());
        assert_eq!(result.work.control_matches,0);assert_eq!(result.search.matches,1);
    }
}
