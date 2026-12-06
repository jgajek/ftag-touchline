//! Compare at most one complete conditional-search plan after an observed trigger.
use crate::{format::Result,conditional_search::{ConditionalSearch,Condition},simulation::{Objectives,Rules,State},
    simulation_adversarial::Strategy,simulation_search::{self,Search}};
pub type Trial=crate::preparation_setpiece::Trial;
pub type Review=crate::preparation_tactics::Review;
pub(crate) fn proposals(search:&Search)->Result<Vec<Strategy>> {
    if search.scenario_count!=1 {return Ok(vec![]);}
    let Some(&index)=simulation_search::ranked(&search.evaluations).first() else{return Ok(vec![])};
    let e=&search.evaluations[index];let p=&e.strategy.policy;
    if !e.complete || e.invalid.is_some() || e.outcomes.len()!=1 || !e.outcomes[0].complete
        || e.outcomes[0].failure.is_some() || !e.outcomes[0].late_chase_opportunity || p.conditional_search.is_some()
        || (p.beam_width,p.max_actions,p.replay_budget)==(3,5,128) {return Ok(vec![]);}
    let mut strategy=e.strategy.clone();
    strategy.policy.conditional_search=Some(ConditionalSearch{after_minute:60,when:Condition::NotAhead,beam_width:3,max_actions:5,replay_budget:128});
    strategy.label.push_str(" / Wider search when not ahead after 60");
    let key=simulation_search::key(&strategy)?;
    if search.evaluations.iter().any(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)) {return Ok(vec![]);}
    Ok(vec![strategy])
}
pub(crate) fn evaluate(state:&State,search:&mut Search,rules:&Rules,weights:&Objectives,collect_health:bool)->Result<Option<Review>> {
    let proposals=proposals(search)?;if proposals.is_empty(){return Ok(None);}
    let start=search.matches;let mut trials=vec![];
    for strategy in proposals {
        let before=search.matches;let mut trial=Trial{strategy:strategy.clone(),attempted:false,complete:false,
            selected:false,extra_matches:0,utility:None,reason:String::new()};
        match simulation_search::evaluate_collecting(std::slice::from_ref(state),strategy,8,rules,weights,
            &mut search.matches,before+1,collect_health) {
            Ok(e)=>{
                trial.complete=e.complete;trial.utility=e.worst_utility;
                trial.reason=if let Some(error)=&e.invalid {format!("Illegal candidate: {error}")}
                    else if !e.complete {"Incomplete native match remains unknown".into()}
                    else {"Completed combined utility comparison".into()};
                search.evaluations.push(e);
            },
            Err(error)=>trial.reason=format!("Evaluation failed; incumbent retained: {error}"),
        }
        trial.extra_matches=search.matches-before;trial.attempted=trial.extra_matches>0;trials.push(trial);
    }
    let winner=simulation_search::ranked(&search.evaluations).first().map(|&i|simulation_search::key(&search.evaluations[i].strategy)).transpose()?;
    for trial in &mut trials {trial.selected=winner.as_ref()==Some(&simulation_search::key(&trial.strategy)?);}
    Ok(Some(Review{trials,extra_matches:search.matches-start}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn search()->Search {
        let metrics=crate::simulation_metrics::TeamMetrics::default();let utility=metrics.utility(&Objectives::default(),3.);
        let strategy=Strategy{label:"Incumbent".into(),policy:Default::default(),objectives:Default::default(),
            management:Default::default(),talks:None,lineup:None,edits:vec![]};
        let e=simulation_search::Evaluation{strategy,generation:0,complete:true,worst_utility:Some(utility),
            mean_utility:Some(utility),worst_benefits:Some(metrics.benefits(3.)),invalid:None,
            outcomes:vec![simulation_search::Outcome{reserve_choice_opportunity:false,possession_exit_opportunity:false,manager_change_opportunity:false,late_chase_opportunity:true,late_lead_opportunity:true,late_rest_opportunity:false,rest_opportunity:false,opponent_corner_goal:false,setpiece_opportunity:false,
                injury_formation:None,reused_scenario:None,scenario:0,complete:true,stop:"Full time".into(),failure:None,
                score:[1.,0.],cup_result:None,utility,benefits:metrics.benefits(3.),metrics,decisions:40,replays:100,elapsed_ms:0}]};
        Search{scenario_count:1,scoring_objectives:Default::default(),settings:Default::default(),evaluations:vec![e],selected:Some(0),
            pareto_front:vec![0],generations:vec![vec![0]],matches:1,duplicate_candidates:0,reused_matches:0,stop:"Fixture".into(),elapsed_ms:0}
    }
    #[test]
    fn observed_complete_trigger_allocates_one_plan_and_preserves_other_controls() {
        let mut s=search();s.evaluations[0].strategy.policy.score_tactics=Some(crate::score_tactics::ScoreTactics{after_minute:60,minimum_lead:1,priority:crate::turn_search::Priority::Energy});
        let before=serde_json::to_vec(&s).unwrap();let p=proposals(&s).unwrap();assert_eq!(p.len(),1);
        let mut original=s.evaluations[0].strategy.clone();original.label=p[0].label.clone();original.policy.conditional_search=p[0].policy.conditional_search;
        assert_eq!(serde_json::to_vec(&original).unwrap(),serde_json::to_vec(&p[0]).unwrap());assert_eq!(serde_json::to_vec(&s).unwrap(),before);
        s.evaluations[0].outcomes[0].late_chase_opportunity=false;assert!(proposals(&s).unwrap().is_empty());
        s=search();s.evaluations[0].complete=false;assert!(proposals(&s).unwrap().is_empty());
        s=search();s.scenario_count=2;assert!(proposals(&s).unwrap().is_empty());
        s=search();s.evaluations[0].strategy=p[0].clone();assert!(proposals(&s).unwrap().is_empty());
        s=search();let mut e=s.evaluations[0].clone();e.strategy=proposals(&s).unwrap().remove(0);e.complete=false;s.evaluations.push(e);assert!(proposals(&s).unwrap().is_empty());
    }
    #[test]
    fn partial_native_match_stays_unknown_and_preserves_incumbent() {
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let mut s=search();let review=evaluate(&state,&mut s,&Rules{max_decisions:1,..Default::default()},&Objectives::default(),false).unwrap().unwrap();
        assert_eq!(review.extra_matches,1);assert_eq!(review.trials.len(),1);
        assert!(review.trials.iter().all(|t|t.attempted && !t.complete && !t.selected && t.utility.is_none()));
        assert_eq!(simulation_search::ranked(&s.evaluations)[0],0);
    }
}
