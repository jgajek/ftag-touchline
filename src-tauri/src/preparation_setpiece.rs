//! One complete-match policy comparison after an observed free-kick opportunity.
use crate::{format::Result,simulation::{Objectives,Rules,State},simulation_adversarial::Strategy,
    simulation_search::{self,Search}};
use serde::Serialize;

#[derive(Clone,Serialize)]
pub struct Trial {
    pub strategy:Strategy,pub attempted:bool,pub complete:bool,pub selected:bool,
    pub extra_matches:usize,pub utility:Option<f64>,pub reason:String,
}
pub(crate) fn proposal(search:&Search)->Result<Option<Strategy>> {
    if search.scenario_count!=1 {return Ok(None);}
    let Some(&index)=simulation_search::ranked(&search.evaluations).first() else{return Ok(None)};
    let incumbent=&search.evaluations[index];
    if incumbent.invalid.is_some() || incumbent.outcomes.len()!=1 || incumbent.strategy.policy.setpiece_route_review {return Ok(None);}
    let o=&incumbent.outcomes[0];
    if !o.complete || o.failure.is_some() || !o.setpiece_opportunity {return Ok(None);}
    let mut strategy=incumbent.strategy.clone();strategy.policy.setpiece_route_review=true;
    strategy.label.push_str(" / set-piece planning");
    let key=simulation_search::key(&strategy)?;
    if search.evaluations.iter().any(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)) {return Ok(None);}
    Ok(Some(strategy))
}
pub(crate) fn evaluate(state:&State,search:&mut Search,rules:&Rules,weights:&Objectives,
    collect_health:bool)->Result<Option<Trial>> {
    let Some(strategy)=proposal(search)? else{return Ok(None)};
    #[cfg(feature="setpiece-no-change-inspection")]
    {
        let index=simulation_search::ranked(&search.evaluations)[0];
        let key=simulation_search::key(&search.evaluations[index].strategy)?;
        if let Some(replays)=crate::preparation_setpiece_inspection::unchanged(&key) {
            return Ok(Some(Trial{strategy,attempted:false,complete:true,selected:false,extra_matches:0,
                utility:search.evaluations[index].worst_utility,
                reason:format!("Identical committed free-kick decisions; incumbent retained ({replays} inspection replays)")}));
        }
    }
    let before=search.matches;let budget=before+1;
    let mut trial=Trial{strategy:strategy.clone(),attempted:false,complete:false,selected:false,
        extra_matches:0,utility:None,reason:String::new()};
    match simulation_search::evaluate_collecting(std::slice::from_ref(state),strategy,3,rules,
        weights,&mut search.matches,budget,collect_health) {
        Ok(evaluation)=>{
            trial.complete=evaluation.complete;trial.utility=evaluation.worst_utility;
            trial.reason=if let Some(error)=&evaluation.invalid {format!("Illegal candidate: {error}")}
                else if !evaluation.complete {"Incomplete native match remains unknown".into()}
                else {"Completed combined utility comparison".into()};
            let index=search.evaluations.len();search.evaluations.push(evaluation);
            trial.selected=simulation_search::ranked(&search.evaluations).first()==Some(&index);
        },
        Err(error)=>trial.reason=format!("Evaluation failed; incumbent retained: {error}"),
    }
    trial.extra_matches=search.matches-before;trial.attempted=trial.extra_matches>0;
    Ok(Some(trial))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn search()->Search {
        let weights=Objectives::default();let metrics=crate::simulation_metrics::TeamMetrics::default();
        let utility=metrics.utility(&weights,3.);let benefits=metrics.benefits(3.);
        let strategy=Strategy{label:"Incumbent".into(),policy:Default::default(),objectives:Default::default(),
            management:crate::simulation_manager::Policy::Preserve,talks:None,lineup:None,
            edits:vec![crate::simulation_adversarial::LineupEdit::Swap{first:1,second:2}]};
        let evaluation=simulation_search::Evaluation{strategy,generation:0,complete:true,worst_utility:Some(utility),
            mean_utility:Some(utility),worst_benefits:Some(benefits),invalid:None,
            outcomes:vec![simulation_search::Outcome{reserve_choice_opportunity:false,possession_exit_opportunity:false,manager_change_opportunity:false,late_chase_opportunity:false,late_lead_opportunity:false,late_rest_opportunity:false,rest_opportunity:false,opponent_corner_goal:false,setpiece_opportunity:true,injury_formation:None,reused_scenario:None,
                scenario:0,complete:true,stop:"Full time".into(),failure:None,score:[0.,0.],cup_result:None,
                utility,benefits,metrics,decisions:1,replays:100,elapsed_ms:0}]};
        Search{scenario_count:1,scoring_objectives:weights,settings:Default::default(),evaluations:vec![evaluation],
            selected:Some(0),pareto_front:vec![0],generations:vec![vec![0]],matches:1,duplicate_candidates:0,
            reused_matches:0,stop:"Fixture".into(),elapsed_ms:0}
    }
    #[test]
    fn proposal_changes_only_the_serialized_option_and_label() {
        let s=search();let before=serde_json::to_value(&s).unwrap();
        let mut expected=s.evaluations[0].strategy.clone();expected.policy.setpiece_route_review=true;
        let p=proposal(&s).unwrap().unwrap();expected.label=p.label.clone();
        assert_ne!(simulation_search::key(&p).unwrap(),simulation_search::key(&s.evaluations[0].strategy).unwrap());
        assert_eq!(serde_json::to_value(p).unwrap(),serde_json::to_value(expected).unwrap());
        assert_eq!(serde_json::to_value(&s).unwrap(),before);
    }
    #[test]
    fn missing_opportunity_partial_and_already_reviewed_plans_do_not_allocate() {
        let mut s=search();s.evaluations[0].outcomes[0].setpiece_opportunity=false;
        assert!(proposal(&s).unwrap().is_none());
        s=search();s.evaluations[0].complete=false;assert!(proposal(&s).unwrap().is_none());
        s=search();s.evaluations[0].strategy.policy.setpiece_route_review=true;assert!(proposal(&s).unwrap().is_none());
        s=search();s.scenario_count=2;assert!(proposal(&s).unwrap().is_none());
    }
    #[test]
    fn a_previously_unknown_policy_is_not_repeated() {
        let mut s=search();let p=proposal(&s).unwrap().unwrap();let mut e=s.evaluations[0].clone();
        e.strategy=p;e.strategy.label="Other provenance".into();e.complete=false;e.worst_utility=None;e.mean_utility=None;
        s.evaluations.push(e);assert!(proposal(&s).unwrap().is_none());
    }
    #[test]
    fn a_worse_complete_policy_cannot_replace_the_original_match() {
        let mut s=search();let mut e=s.evaluations[0].clone();e.strategy=proposal(&s).unwrap().unwrap();
        e.worst_utility=Some(-10.);e.mean_utility=Some(-10.);s.evaluations.push(e);
        assert_eq!(simulation_search::ranked(&s.evaluations)[0],0);
        s.evaluations[1].complete=false;s.evaluations[1].worst_utility=None;
        assert_eq!(simulation_search::ranked(&s.evaluations)[0],0);
    }
    #[test]
    fn default_policy_serialization_remains_compatible_and_opt_in_round_trips() {
        let options=crate::turn_search::Options::default();let mut value=serde_json::to_value(&options).unwrap();
        assert!(value.get("setpiece_route_review").is_none());
        value["setpiece_route_review"]=serde_json::json!(true);
        let decoded:crate::turn_search::Options=serde_json::from_value(value).unwrap();
        assert!(decoded.setpiece_route_review);
        assert!(!options.setpiece_route_review);
    }
    #[test]
    fn an_unfinished_new_policy_keeps_the_complete_incumbent() {
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let mut s=search();s.evaluations[0].strategy.edits.clear();
        s.evaluations[0].strategy.policy=crate::turn_search::Options{beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()};
        let before=serde_json::to_value(&state).unwrap();
        let trial=evaluate(&state,&mut s,&Rules{max_decisions:1,..Default::default()},&Objectives::default(),false).unwrap().unwrap();
        assert!(trial.attempted && !trial.complete && !trial.selected);
        assert_eq!(trial.extra_matches,1);assert!(trial.utility.is_none());
        assert!(trial.reason.contains("Incomplete"));
        assert_eq!(simulation_search::ranked(&s.evaluations)[0],0);
        assert_eq!(serde_json::to_value(&state).unwrap(),before);
    }
}
