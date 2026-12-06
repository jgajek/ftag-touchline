//! Bounded manager-policy comparisons after an observed search disagreement.
//! Keep every incumbent; cover distinct rest schedules before repeating one.
use crate::{format::Result,simulation_adversarial::Strategy,
    simulation_search::{self,Search},turn_search::ImmediateChanges};
use serde::Serialize;
use std::collections::BTreeSet;
#[path="preparation_policy_discipline.rs"]
mod policy_discipline;
#[cfg(test)]
use crate::simulation::{State,Rules,Objectives};
pub const MAX_TRIALS:usize=3;
pub type Trial=crate::preparation_setpiece::Trial;
#[derive(Clone,Serialize)]
pub struct Report {pub trials:Vec<Trial>,pub extra_matches:usize}
pub(crate) fn proposals(search:&Search)->Result<Vec<Strategy>> {
    if search.scenario_count!=1 {return Ok(vec![]);}
    let mut seen=search.evaluations.iter().map(|e|simulation_search::key(&e.strategy)).collect::<Result<BTreeSet<_>>>()?;
    let mut schedules=BTreeSet::new();let mut schedule_kinds=BTreeSet::new();let mut primary=vec![];let mut secondary=vec![];
    for index in simulation_search::ranked(&search.evaluations) {
        let e=&search.evaluations[index];
        if !e.complete || e.invalid.is_some() || e.outcomes.len()!=1 {continue;}
        let o=&e.outcomes[0];
        if !o.complete || o.failure.is_some() {continue;}
        let mut candidates=vec![];
        if o.reserve_choice_opportunity {
            if let Some(management)=e.strategy.management.alternate_reserve_choice() {
                let mut strategy=e.strategy.clone();strategy.management=management;
                strategy.label.push_str(" / reserve quality comparison");candidates.push((0u8,strategy));
            }
        }
        if o.manager_change_opportunity {
            let mut strategy=e.strategy.clone();
            strategy.policy.immediate_changes=match strategy.policy.immediate_changes {
                ImmediateChanges::Continuation=>ImmediateChanges::SetupValue,
                ImmediateChanges::SetupValue=>ImmediateChanges::Continuation,
            };
            strategy.label.push_str(" / substitution comparison");candidates.push((1u8,strategy));
        }
        let mut schedule=serde_json::to_value(e.strategy.management).map_err(|e|e.to_string())?;
        schedule.as_object_mut().unwrap().remove("reserve_choice");
        let schedule=serde_json::to_vec(&schedule).map_err(|e|e.to_string())?;
        for (kind,strategy) in candidates {
            let key=simulation_search::key(&strategy)?;
            if seen.contains(&key) || !schedule_kinds.insert((schedule.clone(),kind)) {continue;}
            seen.insert(key);
            if schedules.insert(schedule.clone()) {primary.push(strategy);}else{secondary.push(strategy);}
        }
    }
    let mut proposals:Vec<_>=primary.into_iter().chain(secondary).collect();
    if let Some(alternative)=policy_discipline::proposal(search)? {
        let key=simulation_search::key(&alternative)?;
        proposals.retain(|p|simulation_search::key(p).ok().as_ref()!=Some(&key));
        proposals.insert(0,alternative);
    }
    proposals.truncate(MAX_TRIALS);
    Ok(proposals)
}
#[cfg(test)]
pub(crate) fn evaluate(state:&State,search:&mut Search,rules:&Rules,weights:&Objectives,collect_health:bool)->Result<Option<Report>> {
    let proposals=proposals(search)?;if proposals.is_empty(){return Ok(None);}
    let before=search.matches;let mut trials=vec![];
    for strategy in proposals {
        let start=search.matches;
        let mut trial=Trial{strategy:strategy.clone(),attempted:false,complete:false,selected:false,
            extra_matches:0,utility:None,reason:String::new()};
        match simulation_search::evaluate_collecting(std::slice::from_ref(state),strategy,10,rules,weights,
            &mut search.matches,start+1,collect_health) {
            Ok(e)=>{
                trial.complete=e.complete;trial.utility=e.worst_utility;
                trial.reason=if let Some(error)=&e.invalid {format!("Illegal candidate: {error}")}
                    else if !e.complete {"Incomplete native match remains unknown".into()}
                    else {"Completed substitution-policy utility comparison".into()};
                search.evaluations.push(e);
            },
            Err(error)=>trial.reason=format!("Evaluation failed; incumbent retained: {error}"),
        }
        trial.extra_matches=search.matches-start;trial.attempted=trial.extra_matches>0;trials.push(trial);
    }
    if let Some(&selected)=simulation_search::ranked(&search.evaluations).first() {
        let key=simulation_search::key(&search.evaluations[selected].strategy)?;
        for trial in &mut trials {trial.selected=simulation_search::key(&trial.strategy)?==key;}
    }
    Ok(Some(Report{trials,extra_matches:search.matches-before}))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[test]
    fn one_legacy_schedule_does_not_fill_unused_slots_with_more_action_variants() {
        let mut s=search();let original=s.evaluations[0].clone();
        for n in 1..8 {let mut e=original.clone();e.strategy.policy.replay_budget+=n;s.evaluations.push(e);}
        assert_eq!(proposals(&s).unwrap().len(),1);
    }
    #[test]
    fn reserve_and_immediate_comparisons_are_distinct_but_each_schedule_kind_is_shortlisted_once() {
        let mut s=search();s.evaluations[0].outcomes[0].reserve_choice_opportunity=true;
        s.evaluations[0].strategy.management=crate::simulation_manager::Policy::Rest{earliest_minute:46,below_energy:80,minimum_gain:10,reserve_choice:Default::default()};
        let original=s.evaluations[0].clone();
        for n in 1..8 {let mut e=original.clone();e.strategy.policy.replay_budget+=n;s.evaluations.push(e);}
        let p=proposals(&s).unwrap();assert_eq!(p.len(),2);
        assert_eq!(p[0].management.reserve_choice(),crate::simulation_manager::ReserveChoice::Quality);
        assert!(p[1].policy.immediate_changes==ImmediateChanges::SetupValue);
    }
    #[test]
    fn quality_disagreement_proposes_only_the_serialized_reserve_preference() {
        let mut s=search();let e=&mut s.evaluations[0];
        e.outcomes[0].manager_change_opportunity=false;e.outcomes[0].reserve_choice_opportunity=true;
        e.strategy.management=crate::simulation_manager::Policy::Rest{earliest_minute:46,below_energy:80,minimum_gain:10,reserve_choice:Default::default()};
        let mut expected=e.strategy.clone();expected.management=expected.management.alternate_reserve_choice().unwrap();
        let p=proposals(&s).unwrap();assert_eq!(p.len(),1);expected.label=p[0].label.clone();
        assert_eq!(serde_json::to_value(&p[0]).unwrap(),serde_json::to_value(expected).unwrap());
        let mut tested=s.evaluations[0].clone();tested.strategy=p[0].clone();s.evaluations.push(tested);
        assert!(proposals(&s).unwrap().is_empty());
    }
    pub(crate) fn search()->Search {
        let metrics=crate::simulation_metrics::TeamMetrics::default();let weights=Objectives::default();
        let utility=metrics.utility(&weights,3.);
        let strategy=Strategy{label:"Original".into(),policy:Default::default(),objectives:Default::default(),
            management:Default::default(),talks:None,lineup:None,edits:vec![]};
        let outcome=simulation_search::Outcome{reserve_choice_opportunity:false,possession_exit_opportunity:false,manager_change_opportunity:true,late_chase_opportunity:false,
            late_lead_opportunity:false,late_rest_opportunity:false,rest_opportunity:false,
            opponent_corner_goal:false,setpiece_opportunity:false,injury_formation:None,reused_scenario:None,
            scenario:0,complete:true,stop:"Full time".into(),failure:None,score:[1.,0.],cup_result:None,
            utility,benefits:metrics.benefits(3.),metrics,decisions:40,replays:100,elapsed_ms:0};
        let e=simulation_search::Evaluation{strategy,generation:0,complete:true,worst_utility:Some(utility),
            mean_utility:Some(utility),worst_benefits:Some(outcome.benefits),invalid:None,outcomes:vec![outcome]};
        Search{scenario_count:1,scoring_objectives:weights,settings:Default::default(),evaluations:vec![e],selected:Some(0),
            pareto_front:vec![0],generations:vec![vec![0]],matches:1,duplicate_candidates:0,reused_matches:0,stop:"Fixture".into(),elapsed_ms:0}
    }
    #[test]
    fn disagreement_is_required_and_only_the_policy_changes() {
        let mut s=search();let p=proposals(&s).unwrap();assert_eq!(p.len(),1);
        let mut expected=s.evaluations[0].strategy.clone();
        expected.policy.immediate_changes=ImmediateChanges::SetupValue;expected.label=p[0].label.clone();
        assert_eq!(serde_json::to_value(&p[0]).unwrap(),serde_json::to_value(expected).unwrap());
        s.evaluations[0].outcomes[0].manager_change_opportunity=false;assert!(proposals(&s).unwrap().is_empty());
        s=search();s.evaluations[0].complete=false;assert!(proposals(&s).unwrap().is_empty());
        s=search();s.scenario_count=2;assert!(proposals(&s).unwrap().is_empty());
        s=search();let mut existing=s.evaluations[0].clone();existing.strategy=p[0].clone();existing.complete=false;
        s.evaluations.push(existing);assert!(proposals(&s).unwrap().is_empty());
    }
    #[test]
    fn bounded_review_covers_distinct_rest_schedules_before_repeating_one() {
        let mut s=search();let first=s.evaluations[0].clone();
        for n in 0..8 {let mut e=first.clone();e.strategy.label=format!("Duplicate schedule {n}");e.strategy.policy.replay_budget+=n;s.evaluations.push(e);}
        for minute in [46,60,80] {let mut e=first.clone();e.strategy.management=crate::simulation_manager::Policy::Rest{earliest_minute:minute,below_energy:65,minimum_gain:10,reserve_choice:Default::default()};s.evaluations.push(e);}
        let p=proposals(&s).unwrap();assert_eq!(p.len(),MAX_TRIALS);
        assert_eq!(p.iter().map(|p|serde_json::to_string(&p.management).unwrap()).collect::<BTreeSet<_>>().len(),MAX_TRIALS);
    }
    #[test]
    fn incomplete_comparison_stays_unknown_and_cannot_displace_a_complete_incumbent() {
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let mut s=search();s.evaluations[0].strategy.policy=crate::turn_search::Options{beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()};
        let report=evaluate(&state,&mut s,&Rules{max_decisions:1,..Default::default()},&Default::default(),false).unwrap().unwrap();
        assert_eq!(report.extra_matches,1);assert_eq!(report.trials.len(),1);
        let trial=&report.trials[0];assert!(trial.attempted && !trial.complete && !trial.selected && trial.utility.is_none());
        assert_eq!(simulation_search::ranked(&s.evaluations)[0],0);
    }
}
