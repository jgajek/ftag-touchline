//! One full-match tactic hypothesis for observed, result-critical exposure.
use super::{Evaluator,ResultSet,ManagerReview};
use crate::{format::Result,simulation::{State,Rules,Objectives},simulation_search,simulation_adversarial::Strategy};
fn proposals(states:&[State],result:&ResultSet)->Result<Vec<Strategy>> {
    if states.len()!=1 || result.search.scenario_count!=1 || result.search.scoring_objectives.winning<=0. {return Ok(vec![]);}
    let Some(&index)=simulation_search::ranked(&result.search.evaluations).first() else{return Ok(vec![]);};
    let e=&result.search.evaluations[index];
    if !e.complete || e.strategy.policy.possession_exit_review || e.outcomes.len()!=1 {return Ok(vec![]);}
    let o=&e.outcomes[0];
    if !o.complete || o.failure.is_some() || !o.possession_exit_opportunity || o.benefits[0]>=3. || o.metrics.goals_conceded<=0. {return Ok(vec![]);}
    let Some(points)=crate::preparation_advice::result_after_preventing_goal(&states[0],o) else{return Ok(vec![]);};
    if points<=o.benefits[0] {return Ok(vec![]);}
    let mut strategy=e.strategy.clone();strategy.policy.possession_exit_review=true;
    strategy.label.push_str(" / exposed-possession shot exits");
    let key=simulation_search::key(&strategy)?;
    if result.search.evaluations.iter().any(|e|simulation_search::key(&e.strategy).ok().as_ref()==Some(&key)) {return Ok(vec![]);}
    Ok(vec![strategy])
}
pub fn compare(states:&[State],result:&mut ResultSet,rules:&Rules,weights:&Objectives,budget:usize,evaluator:&mut Evaluator)->Result<Option<ManagerReview>> {
    let candidates=proposals(states,result)?;
    #[cfg(feature="possession-cache-isolation")]
    if !candidates.is_empty() && result.search.matches<budget {
        // Optional trials have their own single retained replay. Preserve the
        // ordinary four-entry working set and resume this trial on later modes.
        let mut cache=evaluator.tactical_cache.take().unwrap_or_else(||Box::new(Evaluator{single_entry:true,..Default::default()}));
        let outcome=super::manager_changes::compare_proposals(states,result,rules,weights,budget,&mut cache,candidates);
        evaluator.work=std::mem::take(&mut cache.work);
        // Descriptive completed-trajectory summaries keep their original public
        // lookup contract, even though the large replay lives in another slot.
        for (key,profile) in cache.observations.drain(..).rev() {evaluator.remember_observation(key,profile);}
        evaluator.tactical_cache=Some(cache);
        return outcome;
    }
    super::manager_changes::compare_proposals(states,result,rules,weights,budget,evaluator,candidates)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->(State,ResultSet) {
        let state=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let mut search=crate::preparation_manager_changes::tests::search();let e=&mut search.evaluations[0];
        e.strategy.policy=crate::turn_search::Options{beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()};
        e.outcomes[0].possession_exit_opportunity=true;e.outcomes[0].score=[0.,1.];e.outcomes[0].benefits[0]=0.;e.outcomes[0].metrics.goals_conceded=1.;
        (state,ResultSet{search,work:Default::default(),formation:None,manager_changes:None})
    }
    #[test]
    fn one_goal_exposure_allocates_one_distinct_policy_without_changing_preferences() {
        let (s,mut r)=fixture();let p=proposals(std::slice::from_ref(&s),&r).unwrap();assert_eq!(p.len(),1);
        assert!(p[0].policy.possession_exit_review);assert!(!r.search.evaluations[0].strategy.policy.possession_exit_review);
        assert_eq!(serde_json::to_value(p[0].objectives).unwrap(),serde_json::to_value(r.search.evaluations[0].strategy.objectives).unwrap());
        r.search.evaluations[0].outcomes[0].score=[0.,3.];assert!(proposals(&[s],&r).unwrap().is_empty());
    }
    #[test]
    fn unavailable_or_incomplete_trial_preserves_completed_parent_and_budget() {
        let (s,mut r)=fixture();let parent=r.search.evaluations[0].worst_utility;let mut evaluator=Evaluator::default();
        let report=compare(std::slice::from_ref(&s),&mut r,&Rules::default(),&Objectives::default(),1,&mut evaluator).unwrap().unwrap();
        assert_eq!(report.extra_attempts,0);assert!(report.trials.is_empty());assert_eq!(r.search.selected,Some(0));
        let report=compare(&[s],&mut r,&Rules{max_decisions:1,..Default::default()},&Objectives::default(),2,&mut evaluator).unwrap().unwrap();
        assert!(report.trials.iter().all(|t|!t.complete && !t.selected && t.utility.is_none()));
        assert_eq!(r.search.selected,Some(0));assert_eq!(r.search.evaluations[0].worst_utility,parent);assert!(r.search.matches<=2);
    }
    #[cfg(feature="possession-cache-isolation")]
    #[test]
    fn optional_trial_preserves_four_ordinary_replays_and_bounds_its_own_slot() {
        let (s,mut result)=fixture();let rules=Rules{max_decisions:1,..Default::default()};
        let mut evaluator=Evaluator::default();let mut used=0;
        for n in 0..4 {
            let mut strategy=result.search.evaluations[0].strategy.clone();strategy.policy.replay_budget+=n;
            evaluator.evaluate(std::slice::from_ref(&s),strategy,0,&rules,&Objectives::default(),&mut used,30).unwrap();
        }
        let before=evaluator.entries.iter().map(|e|e.key).collect::<Vec<_>>();assert_eq!(before.len(),4);
        let review=compare(std::slice::from_ref(&s),&mut result,&rules,&Objectives::default(),2,&mut evaluator).unwrap().unwrap();
        assert_eq!(review.extra_attempts,1);assert_eq!(result.search.selected,Some(0));
        assert_eq!(evaluator.entries.iter().map(|e|e.key).collect::<Vec<_>>(),before);
        let tactical=evaluator.tactical_cache.as_ref().unwrap();assert!(tactical.single_entry);
        assert_eq!(tactical.entries.len(),1);assert!(tactical.tactical_cache.is_none());
        assert!(review.trials.iter().all(|t|!t.complete && !t.selected && t.utility.is_none()));
    }
}
