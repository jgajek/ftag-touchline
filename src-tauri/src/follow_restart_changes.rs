//! One existing restart policy reconsidered after an actual Follow trajectory.
//! Observed opportunities allocate work; only complete matches select advice.
use super::{Evaluator,ResultSet,ManagerReview};
use crate::{format::Result,simulation::{State,Rules,Objectives},simulation_adversarial::Strategy};
fn proposals(result:&ResultSet)->Result<Vec<Strategy>> {
    // A conceded corner has direct result evidence. Otherwise use the existing
    // attacking free-kick opportunity, including its central-finisher guard.
    let candidate=crate::preparation_corner::proposal(&result.search)?;
    let candidate=match candidate {Some(s)=>Some(s),None=>crate::preparation_setpiece::proposal(&result.search)?};
    Ok(candidate.into_iter().collect())
}
pub fn compare(states:&[State],result:&mut ResultSet,rules:&Rules,weights:&Objectives,budget:usize,evaluator:&mut Evaluator)->Result<Option<ManagerReview>> {
    let candidates=proposals(result)?;
    super::manager_changes::compare_proposals(states,result,rules,weights,budget,evaluator,candidates)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->(State,ResultSet) {
        let s=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let mut search=crate::preparation_manager_changes::tests::search();
        search.evaluations[0].strategy.policy=crate::turn_search::Options{beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()};
        search.evaluations[0].outcomes[0].opponent_corner_goal=true;
        (s,ResultSet{search,work:Default::default(),formation:None,manager_changes:None})
    }
    #[test]
    fn observed_corner_allocates_one_policy_before_free_kick_without_changing_other_controls() {
        let (_,mut r)=fixture();r.search.evaluations[0].outcomes[0].setpiece_opportunity=true;
        let p=proposals(&r).unwrap();assert_eq!(p.len(),1);
        let mut expected=r.search.evaluations[0].strategy.clone();expected.policy.corner_route_review=true;expected.label=p[0].label.clone();
        assert_eq!(serde_json::to_vec(&p[0]).unwrap(),serde_json::to_vec(&expected).unwrap());
        r.search.evaluations[0].outcomes[0].opponent_corner_goal=false;
        let p=proposals(&r).unwrap();assert_eq!(p.len(),1);assert!(p[0].policy.setpiece_route_review);assert!(!p[0].policy.corner_route_review);
        r.search.evaluations[0].outcomes[0].setpiece_opportunity=false;assert!(proposals(&r).unwrap().is_empty());
    }
    #[test]
    fn spent_budget_and_unknown_trial_keep_completed_incumbent() {
        let (s,mut r)=fixture();let utility=r.search.evaluations[0].worst_utility;let mut evaluator=Evaluator::default();
        let report=compare(std::slice::from_ref(&s),&mut r,&Rules::default(),&Objectives::default(),1,&mut evaluator).unwrap().unwrap();
        assert_eq!(report.extra_attempts,0);assert!(report.trials.is_empty());assert_eq!(r.search.selected,Some(0));
        let report=compare(&[s],&mut r,&Rules{max_decisions:1,..Default::default()},&Objectives::default(),2,&mut evaluator).unwrap().unwrap();
        assert!(report.trials.iter().all(|t|!t.complete && !t.selected && t.utility.is_none()));
        assert_eq!(r.search.selected,Some(0));assert_eq!(r.search.evaluations[0].worst_utility,utility);assert!(r.search.matches<=2);
    }
    #[test]
    fn already_compared_policy_and_multiple_scenarios_do_not_allocate_again() {
        let (_,mut r)=fixture();let strategy=proposals(&r).unwrap().remove(0);let mut tried=r.search.evaluations[0].clone();tried.strategy=strategy;
        r.search.evaluations.push(tried);assert!(proposals(&r).unwrap().is_empty());
        r.search.evaluations.pop();r.search.scenario_count=2;assert!(proposals(&r).unwrap().is_empty());
    }
}
