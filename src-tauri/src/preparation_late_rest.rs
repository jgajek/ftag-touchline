//! One later-rest trial after a legal late bench-relief opportunity.
use crate::{format::Result,simulation::{Objectives,Rules,State},simulation_adversarial::Strategy,
    simulation_search::{self,Search}};
pub type Trial=crate::preparation_setpiece::Trial;
pub(crate) fn proposal(search:&Search)->Result<Option<Strategy>> {
    if search.scenario_count!=1{return Ok(None);}
    let Some(&index)=simulation_search::ranked(&search.evaluations).first() else{return Ok(None)};
    let e=&search.evaluations[index];if e.invalid.is_some() || e.outcomes.len()!=1{return Ok(None);}
    let o=&e.outcomes[0];if !o.complete || o.failure.is_some() || !o.late_rest_opportunity{return Ok(None);}
    let Some(manager)=e.strategy.management.late_rest_overlay() else{return Ok(None)};
    let mut strategy=e.strategy.clone();strategy.management=manager;strategy.label.push_str(" / later timed rest");
    let key=simulation_search::key(&strategy)?;
    if search.evaluations.iter().any(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)){return Ok(None);}
    Ok(Some(strategy))
}
pub(crate) fn evaluate(state:&State,search:&mut Search,rules:&Rules,weights:&Objectives,collect_health:bool)->Result<Option<Trial>> {
    let Some(strategy)=proposal(search)? else{return Ok(None)};
    let before=search.matches;let mut trial=Trial{strategy:strategy.clone(),attempted:false,complete:false,selected:false,
        extra_matches:0,utility:None,reason:String::new()};
    match simulation_search::evaluate_collecting(std::slice::from_ref(state),strategy,9,rules,weights,
        &mut search.matches,before+1,collect_health) {
        Ok(e)=>{
            trial.complete=e.complete;trial.utility=e.worst_utility;
            trial.reason=if let Some(error)=&e.invalid {format!("Illegal candidate: {error}")}
                else if !e.complete {"Incomplete native match remains unknown".into()}
                else {"Completed combined utility comparison".into()};
            let index=search.evaluations.len();search.evaluations.push(e);
            trial.selected=simulation_search::ranked(&search.evaluations).first()==Some(&index);
        },
        Err(error)=>trial.reason=format!("Evaluation failed; incumbent retained: {error}"),
    }
    trial.extra_matches=search.matches-before;trial.attempted=trial.extra_matches>0;Ok(Some(trial))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn search()->Search {
        let metrics=crate::simulation_metrics::TeamMetrics::default();let utility=metrics.utility(&Objectives::default(),3.);
        let strategy=Strategy{label:"Original".into(),policy:Default::default(),objectives:Default::default(),
            management:Default::default(),talks:None,lineup:None,edits:vec![]};
        let e=simulation_search::Evaluation{strategy,generation:0,complete:true,worst_utility:Some(utility),
            mean_utility:Some(utility),worst_benefits:Some(metrics.benefits(3.)),invalid:None,
            outcomes:vec![simulation_search::Outcome{reserve_choice_opportunity:false,possession_exit_opportunity:false,manager_change_opportunity:false,late_chase_opportunity:false,late_lead_opportunity:false,late_rest_opportunity:true,rest_opportunity:true,opponent_corner_goal:false,setpiece_opportunity:false,
                injury_formation:None,reused_scenario:None,scenario:0,complete:true,stop:"Full time".into(),failure:None,
                score:[1.,0.],cup_result:None,utility,benefits:metrics.benefits(3.),metrics,decisions:40,replays:100,elapsed_ms:0}]};
        Search{scenario_count:1,scoring_objectives:Default::default(),settings:Default::default(),evaluations:vec![e],selected:Some(0),
            pareto_front:vec![0],generations:vec![vec![0]],matches:1,duplicate_candidates:0,reused_matches:0,stop:"Fixture".into(),elapsed_ms:0}
    }
    #[test]
    fn proposal_preserves_all_controls_and_the_incumbents_substitution_style() {
        let mut s=search();let p=proposal(&s).unwrap().unwrap();let mut expected=s.evaluations[0].strategy.clone();
        expected.management=expected.management.late_rest_overlay().unwrap();expected.label=p.label.clone();
        assert_eq!(serde_json::to_value(p).unwrap(),serde_json::to_value(expected).unwrap());
        s.evaluations[0].strategy.management=crate::simulation_manager::Policy::Preserve;
        assert!(matches!(proposal(&s).unwrap().unwrap().management,crate::simulation_manager::Policy::Rest{..}));
        s.evaluations[0].outcomes[0].late_rest_opportunity=false;assert!(proposal(&s).unwrap().is_none());
        s=search();s.evaluations[0].complete=false;assert!(proposal(&s).unwrap().is_none());
        s=search();s.scenario_count=2;assert!(proposal(&s).unwrap().is_none());
        s=search();let p=proposal(&s).unwrap().unwrap();let mut e=s.evaluations[0].clone();e.strategy=p;e.complete=false;
        s.evaluations.push(e);assert!(proposal(&s).unwrap().is_none());
    }
    #[test]
    fn partial_real_match_stays_unknown_and_cannot_replace_the_incumbent() {
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let mut s=search();s.evaluations[0].strategy.policy=crate::turn_search::Options{
            beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()};
        let trial=evaluate(&state,&mut s,&Rules{max_decisions:1,..Default::default()},&Objectives::default(),false).unwrap().unwrap();
        assert!(trial.attempted && !trial.complete && !trial.selected && trial.utility.is_none());
        assert_eq!(trial.extra_matches,1);assert_eq!(simulation_search::ranked(&s.evaluations)[0],0);
    }
    #[test]
    fn simulation_collects_only_the_private_opportunity_bit() {
        let mut state=crate::simulation::tests::fixture();let (scene,context,draws)=crate::simulation_manager::tests::fixture();
        state.scene=scene;state.contact_context=context;state.draw_snapshot=draws;
        let mut rules=Rules{max_decisions:1,..Default::default()};rules.management[0]=crate::simulation_manager::Policy::Preserve;
        rules.policies[0]=crate::turn_search::Options{beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()};
        let report=crate::simulation::run(&state,&rules).unwrap();assert!(report.late_rest_opportunity);
        assert!(serde_json::to_value(report).unwrap().get("late_rest_opportunity").is_none());
    }
}
