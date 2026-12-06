//! Explicit, one-match coordinated squad/formation comparison.
use crate::{format::Result,simulation::{Objectives,Rules,State},simulation_adversarial::{LineupEdit,Strategy},
    simulation_search::{self,Search}};
use serde::Serialize;
pub type Trial=crate::preparation_setpiece::Trial;
#[derive(Clone,Serialize)]
pub struct Review {pub trial:Option<Trial>,pub reason:String}

pub(crate) fn proposal(state:&State,search:&Search)->Result<Option<Strategy>> {
    if search.scenario_count!=1 {return Ok(None);}
    let Some(&index)=simulation_search::ranked(&search.evaluations).first() else{return Ok(None)};
    let e=&search.evaluations[index];
    if !e.complete || e.invalid.is_some() || e.outcomes.len()!=1 || !e.outcomes[0].complete
        || e.outcomes[0].failure.is_some() {return Ok(None);}
    let mut candidate=e.strategy.clone();candidate.lineup=None;
    candidate.edits=vec![LineupEdit::Setup{use_top:false,defense_preset:4}];
    candidate.label.push_str(" / coordinated squad review");
    let key=simulation_search::key(&candidate)?;
    if search.evaluations.iter().any(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)) {return Ok(None);}
    let incumbent=simulation_search::deploy(state,&e.strategy)?;
    let rebuilt=simulation_search::deploy(state,&candidate)?;
    if simulation_search::current_lineup(&incumbent)?==simulation_search::current_lineup(&rebuilt)? {return Ok(None);}
    Ok(Some(candidate))
}
pub(crate) fn evaluate(state:&State,search:&mut Search,rules:&Rules,weights:&Objectives)->Review {
    let strategy=match proposal(state,search) {
        Ok(Some(strategy))=>strategy,
        Ok(None)=>return Review{trial:None,reason:"No distinct legal rebuild to compare".into()},
        Err(error)=>return Review{trial:None,reason:format!("Rebuild unavailable; existing plan retained: {error}")},
    };
    let before=search.matches;
    let mut trial=Trial{strategy:strategy.clone(),attempted:false,complete:false,selected:false,
        extra_matches:0,utility:None,reason:String::new()};
    match simulation_search::evaluate_collecting(std::slice::from_ref(state),strategy,6,rules,weights,
        &mut search.matches,before+1,false) {
        Ok(e)=>{
            trial.complete=e.complete;trial.utility=e.worst_utility;
            trial.reason=if let Some(error)=&e.invalid {format!("Illegal candidate: {error}")}
                else if !e.complete {"Incomplete native match remains unknown".into()}
                else {"Completed combined utility comparison".into()};
            let index=search.evaluations.len();search.evaluations.push(e);
            trial.selected=simulation_search::ranked(&search.evaluations).first()==Some(&index);
        },
        Err(error)=>trial.reason=format!("Evaluation failed; existing plan retained: {error}"),
    }
    trial.extra_matches=search.matches-before;trial.attempted=trial.extra_matches>0;
    Review{trial:Some(trial),reason:"Compared a coordinated squad and formation without changing the match policy".into()}
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->State {serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap()}
    fn search()->Search {
        let metrics=crate::simulation_metrics::TeamMetrics::default();let utility=metrics.utility(&Objectives::default(),0.);
        let strategy=Strategy{label:"Original".into(),policy:Default::default(),objectives:Default::default(),
            management:crate::simulation_manager::Policy::Preserve,talks:None,lineup:None,edits:vec![]};
        let e=simulation_search::Evaluation{strategy,generation:0,complete:true,worst_utility:Some(utility),
            mean_utility:Some(utility),worst_benefits:Some(metrics.benefits(0.)),invalid:None,
            outcomes:vec![simulation_search::Outcome{reserve_choice_opportunity:false,possession_exit_opportunity:false,manager_change_opportunity:false,late_chase_opportunity:false,late_lead_opportunity:false,late_rest_opportunity:false,rest_opportunity:false,opponent_corner_goal:false,setpiece_opportunity:false,
                injury_formation:None,reused_scenario:None,scenario:0,complete:true,stop:"Full time".into(),failure:None,
                score:[0.,1.],cup_result:None,utility,benefits:metrics.benefits(0.),metrics,decisions:40,replays:100,elapsed_ms:0}]};
        Search{scenario_count:1,scoring_objectives:Default::default(),settings:Default::default(),evaluations:vec![e],selected:Some(0),
            pareto_front:vec![0],generations:vec![vec![0]],matches:1,duplicate_candidates:0,reused_matches:0,stop:"Fixture".into(),elapsed_ms:0}
    }
    #[test]
    fn proposal_changes_only_preparation_and_never_mutates_inputs() {
        let state=fixture();let s=search();let before=serde_json::to_vec(&(&state,&s)).unwrap();
        let p=proposal(&state,&s).unwrap().unwrap();let mut expected=s.evaluations[0].strategy.clone();
        expected.label=p.label.clone();expected.lineup=None;
        expected.edits=vec![LineupEdit::Setup{use_top:false,defense_preset:4}];
        assert_eq!(simulation_search::key(&p).unwrap(),simulation_search::key(&expected).unwrap());
        assert_eq!(serde_json::to_vec(&(&state,&s)).unwrap(),before);
    }
    #[test]
    fn duplicate_unknown_and_multiple_scenario_candidates_do_not_spend_a_match() {
        let state=fixture();let mut s=search();let p=proposal(&state,&s).unwrap().unwrap();
        let mut prior=s.evaluations[0].clone();prior.strategy=p;prior.complete=false;s.evaluations.push(prior);
        assert!(proposal(&state,&s).unwrap().is_none());
        s=search();s.scenario_count=2;assert!(proposal(&state,&s).unwrap().is_none());
        s=search();s.evaluations[0].complete=false;assert!(proposal(&state,&s).unwrap().is_none());
        s=search();s.evaluations[0].invalid=Some("Illegal".into());assert!(proposal(&state,&s).unwrap().is_none());
        let before=s.matches;let review=evaluate(&state,&mut s,&Rules::default(),&Objectives::default());
        assert!(review.trial.is_none());assert_eq!(s.matches,before);
    }
    #[test]
    fn incomplete_full_match_stays_unknown_and_cannot_replace_the_incumbent() {
        let state=fixture();let mut s=search();
        s.evaluations[0].strategy.policy=crate::turn_search::Options{beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()};
        let review=evaluate(&state,&mut s,&Rules{max_decisions:1,..Default::default()},&Objectives::default());
        let trial=review.trial.unwrap();assert!(trial.attempted && !trial.complete && !trial.selected);
        assert_eq!(trial.extra_matches,1);assert!(trial.utility.is_none());
        assert_eq!(simulation_search::ranked(&s.evaluations)[0],0);
    }
}
