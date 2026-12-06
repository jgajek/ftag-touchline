//! One conditional incumbent formation trial; native class bonuses are cues.
use crate::{format::Result,play_calculator::Footballer,simulation::{Objectives,Rules,State},
    simulation_adversarial::{LineupEdit,Strategy},simulation_search::{self,Search}};
use serde::Serialize;

#[derive(Clone,Serialize)]
pub struct Proposal {
    pub strategy:Strategy,pub first:usize,pub second:usize,pub names:[String;2],
    pub ranks_before:[u8;2],pub ranks_after:[u8;2],pub distance:i32,
}
#[derive(Clone,Serialize)]
pub struct Trial {
    pub proposal:Proposal,pub attempted:bool,pub complete:bool,pub selected:bool,
    pub extra_matches:usize,pub utility:Option<f64>,pub reason:String,
}
fn player(state:&State,manage_id:usize)->Option<&Footballer> {
    let side=state.sides.iter().position(|&club|club==0)?;
    let man=state.contact_context.restarts[side].roster.as_ref()?.active.iter()
        .find(|m|m.manage_id as usize==manage_id)?;
    state.scene.players.iter().find(|p|p.id==man.field_id)
}
/// Allocate only for a completed incumbent with at least 100 requested injury
/// utility at stake. This is a work-allocation heuristic, not a health forecast.
fn applicable(search:&Search,weights:&Objectives)->Option<usize> {
    if search.scenario_count!=1 {return None;}
    let index=*simulation_search::ranked(&search.evaluations).first()?;
    let e=&search.evaluations[index];
    if !e.complete || e.invalid.is_some() || e.outcomes.len()!=1 {return None;}
    let o=&e.outcomes[0];
    if !o.complete || o.failure.is_some() || o.metrics.added_injury_days*40.*weights.injuries<100. {return None;}
    Some(index)
}
pub(crate) fn proposal(state:&State,search:&Search,weights:&Objectives)->Result<Option<Proposal>> {
    let Some(index)=applicable(search,weights) else{return Ok(None)};
    let seed=&search.evaluations[index].strategy;
    let base=match simulation_search::deploy(state,seed) {Ok(s)=>s,Err(_)=>return Ok(None)};
    let side=simulation_search::human_side(&base)?;
    let roster=base.contact_context.restarts[side].roster.as_ref().ok_or("Missing assignment squad")?;
    let mut choices=vec![];
    for first in &roster.active {
        let first=first.manage_id as usize;
        let Some(old)=player(&base,first) else{continue};
        if old.class!="CF" || old.wall {continue;}
        for second in &roster.active {
            let second=second.manage_id as usize;
            if first==second {continue;}
            let Some(partner)=player(&base,second) else{continue};
            let distance=(old.x-partner.x).abs()+(old.y-partner.y).abs();
            if partner.wall || partner.is_goalkeeper() || distance>2
                || (if partner.team==0 {partner.x<6}else{partner.x>5}) {continue;}
            let mut strategy=seed.clone();
            strategy.label.push_str(" / CF zone assignment");
            strategy.edits.push(LineupEdit::Swap{first,second});
            let key=simulation_search::key(&strategy)?;
            if search.evaluations.iter().any(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)) {continue;}
            let projected=match simulation_search::deploy(state,&strategy) {Ok(s)=>s,Err(_)=>continue};
            let (Some(new),Some(new_partner))=(player(&projected,first),player(&projected,second)) else{continue};
            let ranks_before=[crate::crossing::head_level(old),crate::crossing::head_level(partner)];
            let ranks_after=[crate::crossing::head_level(new),crate::crossing::head_level(new_partner)];
            if ranks_after[0]<=ranks_before[0] || ranks_after[1]<ranks_before[1] {continue;}
            choices.push(Proposal{strategy,first,second,names:[old.name.clone(),partner.name.clone()],
                ranks_before,ranks_after,distance});
        }
    }
    choices.sort_by_key(|p|(std::cmp::Reverse(p.ranks_after[0]),p.distance,p.first,p.second));
    Ok(choices.into_iter().next())
}
pub(crate) fn evaluate(state:&State,search:&mut Search,rules:&Rules,weights:&Objectives,
    collect_health:bool)->Result<Option<Trial>> {
    let Some(proposal)=proposal(state,search,weights)? else{return Ok(None)};
    let before=search.matches;let budget=before+1;
    let mut trial=Trial{proposal:proposal.clone(),attempted:false,complete:false,selected:false,
        extra_matches:0,utility:None,reason:String::new()};
    match simulation_search::evaluate_collecting(std::slice::from_ref(state),proposal.strategy,2,rules,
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
    fn fixture()->State {serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap()}
    fn search()->Search {
        let weights=Objectives::default();
        let metrics=crate::simulation_metrics::TeamMetrics{added_injury_days:18.,..Default::default()};
        let utility=metrics.utility(&weights,3.);let benefits=metrics.benefits(3.);
        let strategy=Strategy{label:"Incumbent".into(),policy:Default::default(),objectives:Default::default(),
            management:Default::default(),talks:None,lineup:None,edits:vec![LineupEdit::Replace{outgoing:9,incoming:21}]};
        let e=simulation_search::Evaluation{strategy,generation:0,complete:true,worst_utility:Some(utility),
            mean_utility:Some(utility),worst_benefits:Some(benefits),invalid:None,
            outcomes:vec![simulation_search::Outcome{reserve_choice_opportunity:false,possession_exit_opportunity:false,manager_change_opportunity:false,late_chase_opportunity:false,late_lead_opportunity:false,late_rest_opportunity:false,rest_opportunity:false,opponent_corner_goal:false,setpiece_opportunity:false,injury_formation:None,reused_scenario:None,scenario:0,complete:true,
                stop:"Full-time".into(),failure:None,score:[1.,0.],cup_result:None,utility,benefits,metrics,
                decisions:1,replays:100,elapsed_ms:0}]};
        Search{scenario_count:1,scoring_objectives:weights,settings:Default::default(),evaluations:vec![e],
            selected:Some(0),pareto_front:vec![0],generations:vec![vec![0]],matches:1,duplicate_candidates:0,
            reused_matches:0,stop:"Fixture".into(),elapsed_ms:0}
    }
    #[test]
    fn assignment_preserves_controls_existing_edits_and_native_occupied_cells() {
        let state=fixture();let s=search();let before=serde_json::to_value((&state,&s)).unwrap();
        let p=proposal(&state,&s,&Objectives::default()).unwrap().unwrap();
        assert_eq!(p.first,21);assert!(p.ranks_after[0]>p.ranks_before[0]);
        assert!(p.ranks_after[1]>=p.ranks_before[1]);
        let seed=&s.evaluations[0].strategy;
        assert_eq!(&p.strategy.edits[..seed.edits.len()],&seed.edits);
        assert_eq!(serde_json::to_value((&p.strategy.policy,&p.strategy.objectives,p.strategy.management,p.strategy.talks,&p.strategy.lineup)).unwrap(),
            serde_json::to_value((&seed.policy,&seed.objectives,seed.management,seed.talks,&seed.lineup)).unwrap());
        let positions=|s:&State|{let side=simulation_search::human_side(s).unwrap();let mut cells:Vec<_>=s.scene.players.iter()
            .filter(|p|p.team as usize==side).map(|p|(p.x,p.y)).collect();cells.sort();cells};
        assert_eq!(positions(&simulation_search::deploy(&state,seed).unwrap()),positions(&simulation_search::deploy(&state,&p.strategy).unwrap()));
        assert_eq!(serde_json::to_value((&state,&s)).unwrap(),before);
    }
    #[test]
    fn healthy_ignored_injury_and_unknown_incumbents_allocate_nothing() {
        let state=fixture();let mut s=search();let weights=Objectives::default();
        s.evaluations[0].outcomes[0].metrics.added_injury_days=0.;
        assert!(proposal(&state,&s,&weights).unwrap().is_none());
        s=search();let mut ignored=weights;ignored.injuries=0.;assert!(proposal(&state,&s,&ignored).unwrap().is_none());
        s.evaluations[0].complete=false;assert!(proposal(&state,&s,&weights).unwrap().is_none());
        s=search();s.scenario_count=2;assert!(proposal(&state,&s,&weights).unwrap().is_none());
    }
    #[test]
    fn already_evaluated_assignment_does_not_repeat_an_unknown_match() {
        let state=fixture();let mut s=search();let weights=Objectives::default();
        let p=proposal(&state,&s,&weights).unwrap().unwrap();
        let mut e=s.evaluations[0].clone();e.strategy=p.strategy;e.strategy.label="Other provenance".into();
        e.complete=false;e.worst_utility=None;e.mean_utility=None;s.evaluations.push(e);
        let other=proposal(&state,&s,&weights).unwrap();
        assert!(other.is_none_or(|p|simulation_search::key(&p.strategy).unwrap()!=simulation_search::key(&s.evaluations[1].strategy).unwrap()));
    }
}
