//! One mechanics-guided squad/policy trial; complete outcomes decide its value.
use crate::{format::Result,simulation::State,simulation_adversarial::{Strategy,LineupEdit},
    simulation_search::{self,Search},play_calculator::Footballer,turn_search::Priority};
use serde::Serialize;
#[derive(Clone,Serialize)]
pub struct Proposal {
    pub strategy:Strategy,pub outgoing:usize,pub incoming:usize,
    pub outgoing_name:String,pub incoming_name:String,
    pub old_heading_rank:u8,pub new_heading_rank:u8,
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{simulation::Objectives,simulation_search::{Evaluation,Options as SearchOptions}};
    fn fixture()->State {serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap()}
    fn search()->Search {
        let seed=Strategy{label:"Current squad".into(),policy:crate::turn_search::Options{beam_width:2,max_actions:3,
            replay_budget:72,results:1,priority:Priority::PositionalXp,..Default::default()},objectives:Default::default(),
            management:Default::default(),talks:None,lineup:None,edits:vec![]};
        let mut replacement=seed.clone();replacement.edits=vec![LineupEdit::Replace{outgoing:19,incoming:21}];
        let evaluations=[seed,replacement].into_iter().map(|strategy|Evaluation{strategy,generation:0,outcomes:vec![],
            complete:false,worst_utility:None,mean_utility:None,worst_benefits:None,invalid:None}).collect();
        Search{scenario_count:1,scoring_objectives:Objectives::default(),settings:SearchOptions::default(),evaluations,
            selected:None,pareto_front:vec![],generations:vec![vec![0],vec![1]],matches:0,duplicate_candidates:0,
            reused_matches:0,stop:"Fixture".into(),elapsed_ms:0}
    }
    #[test]
    fn native_projection_opens_a_route_without_inventing_match_performance() {
        let state=fixture();let search=search();let before=serde_json::to_value((&state,&search)).unwrap();
        let p=proposal(&state,&search).unwrap().unwrap();
        assert_eq!((p.outgoing,p.incoming,p.old_heading_rank,p.new_heading_rank),(19,21,0,1));
        assert_eq!(p.strategy.policy.priority,Priority::Balanced);
        assert_eq!(p.strategy.edits,search.evaluations[1].strategy.edits);
        assert_eq!(serde_json::to_value(&p.strategy.objectives).unwrap(),serde_json::to_value(&search.evaluations[0].strategy.objectives).unwrap());
        assert_eq!(serde_json::to_value((&state,&search)).unwrap(),before);
        assert!(!search.evaluations[1].complete,"An unknown old policy does not establish the new policy's result");
    }
    #[test]
    fn balanced_moves_already_test_the_original_replacement() {
        let mut s=search();for e in &mut s.evaluations {e.strategy.policy.priority=Priority::Balanced;}
        assert!(proposal(&fixture(),&s).unwrap().is_none());
    }
    #[test]
    fn changes_to_other_controls_and_illegal_candidates_are_not_combined() {
        let state=fixture();let original=search();
        let mut s=original.clone();s.evaluations[1].strategy.management=crate::simulation_manager::Policy::Preserve;
        assert!(proposal(&state,&s).unwrap().is_none());
        let mut s=original.clone();s.evaluations[1].strategy.objectives.positional_xp=50.;
        assert!(proposal(&state,&s).unwrap().is_none());
        let mut s=original.clone();s.evaluations[1].invalid=Some("Illegal".into());
        assert!(proposal(&state,&s).unwrap().is_none());
    }
    #[test]
    fn goalkeepers_and_unchanged_heading_capacity_do_not_allocate_a_trial() {
        let state=fixture();let mut s=search();
        s.evaluations[1].strategy.edits=vec![LineupEdit::Replace{outgoing:0,incoming:21}];
        assert!(proposal(&state,&s).unwrap().is_none());
        s.evaluations[1].strategy.edits=vec![LineupEdit::Replace{outgoing:19,incoming:19}];
        assert!(proposal(&state,&s).unwrap().is_none());
    }
    #[test]
    fn already_compared_joint_plan_is_not_repeated() {
        let state=fixture();let mut s=search();let p=proposal(&state,&s).unwrap().unwrap();
        let mut e=s.evaluations[1].clone();e.strategy=p.strategy;e.strategy.label="Different provenance".into();
        s.evaluations.push(e);assert!(proposal(&state,&s).unwrap().is_none());
    }
    #[test]
    fn unrelated_indices_and_multiple_scenarios_do_not_leak_a_proposal() {
        let state=fixture();let mut s=search();s.scenario_count=2;
        assert!(proposal(&state,&s).unwrap().is_none());
        s.scenario_count=1;s.generations=vec![vec![0,99]];
        assert!(proposal(&state,&s).unwrap().is_none());
    }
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
fn same_controls(a:&Strategy,b:&Strategy)->Result<bool> {
    Ok(serde_json::to_vec(&(&a.policy,&a.objectives,&a.management,&a.talks,&a.lineup)).map_err(|e|e.to_string())?
        ==serde_json::to_vec(&(&b.policy,&b.objectives,&b.management,&b.talks,&b.lineup)).map_err(|e|e.to_string())?)
}
/// Keep original generator order: its replacement proposals already prioritize
/// native role-score gains. A new forward heading option is an opportunity cue,
/// not a prediction of a headed goal or even a better complete match.
pub(crate) fn proposal(state:&State,search:&Search)->Result<Option<Proposal>> {
    if search.scenario_count!=1 {return Ok(None);}
    let Some(seed)=search.evaluations.first().map(|e|&e.strategy) else{return Ok(None)};
    if seed.policy.priority==Priority::Balanced || !seed.edits.is_empty() {return Ok(None);}
    for &index in search.generations.iter().flatten() {
        let Some(e)=search.evaluations.get(index) else{continue};
        if e.invalid.is_some() || !same_controls(seed,&e.strategy)? {continue;}
        let [LineupEdit::Replace{outgoing,incoming}]=e.strategy.edits.as_slice() else{continue};
        let original=match simulation_search::deploy(state,seed) {Ok(s)=>s,Err(_)=>return Ok(None)};
        let Some(old)=player(&original,*outgoing) else{return Ok(None)};
        if old.wall || old.is_goalkeeper() || !(if old.team==0 {old.x>=8}else{old.x<=3})
            || crate::crossing::head_level(old)!=0 {return Ok(None);}
        let mut strategy=e.strategy.clone();strategy.policy.priority=Priority::Balanced;
        strategy.label="Forward specialist / Balanced moves".into();
        let key=simulation_search::key(&strategy)?;
        if search.evaluations.iter().any(|e|simulation_search::key(&e.strategy).is_ok_and(|k|k==key)) {return Ok(None);}
        let projected=match simulation_search::deploy(state,&strategy) {Ok(s)=>s,Err(_)=>return Ok(None)};
        let Some(new)=player(&projected,*incoming) else{return Ok(None)};
        let rank=crate::crossing::head_level(new);
        if new.wall || new.is_goalkeeper() || rank==0 {return Ok(None);}
        return Ok(Some(Proposal{strategy,outgoing:*outgoing,incoming:*incoming,
            outgoing_name:old.name.clone(),incoming_name:new.name.clone(),old_heading_rank:0,new_heading_rank:rank}));
    }
    Ok(None)
}
pub(crate) fn evaluate(state:&State,search:&mut Search,rules:&crate::simulation::Rules,
    weights:&crate::simulation::Objectives,collect_health:bool)->Result<Option<Trial>> {
    let Some(proposal)=proposal(state,search)? else{return Ok(None)};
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
