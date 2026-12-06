//! Experimental bounded native response review. No sampled/proxy opponent.
use super::{Node,Priority,simulation_score,owner,stop};
use crate::{discipline::Captured,native_ai::Snapshot,simulation::Objectives};
use std::{rc::Rc,cell::RefCell,time::Instant};
use serde::Serialize;
const LEAVES:usize=32;
pub(super) struct Candidate {leaf:Rc<Node>,first:Rc<Node>}
#[derive(Default,Serialize)]
struct Stats {
    #[cfg(feature="possession-exit-review")] exit_reviews:usize,
    #[cfg(feature="possession-exit-review")] exit_unknown:usize,
    #[cfg(feature="possession-exit-review")] exit_changes:usize,
    decisions:usize,complete_incumbents:usize,completed_comparisons:usize,
    no_complete_incumbent:usize,no_alternative:usize,unknown_comparisons:usize,
    operation_limits:usize,native_errors:usize,native_operations:usize,
    exposure_skips:usize,non_scoring_replies:usize,dangerous_incumbents:usize,
    health_hazards:usize,health_target_alternatives:usize,
    changed_first_actions:usize,nanoseconds:u128,
}
thread_local! {static STATS:RefCell<Stats>=RefCell::new(Stats::default());}
#[cfg(any(test,feature="native-reply-review"))]
pub(super) fn reset(){STATS.with(|s|*s.borrow_mut()=Stats::default());}
#[cfg(any(test,feature="native-reply-review",feature="possession-exit-review"))]
pub(super) fn stats()->serde_json::Value {STATS.with(|s|serde_json::to_value(&*s.borrow()).unwrap())}
fn record(delta:Stats) {
    STATS.with(|s|{let s=&mut *s.borrow_mut();
        s.decisions+=delta.decisions;s.complete_incumbents+=delta.complete_incumbents;
        s.completed_comparisons+=delta.completed_comparisons;s.no_complete_incumbent+=delta.no_complete_incumbent;
        s.no_alternative+=delta.no_alternative;s.unknown_comparisons+=delta.unknown_comparisons;
        s.operation_limits+=delta.operation_limits;s.native_errors+=delta.native_errors;
        s.native_operations+=delta.native_operations;s.changed_first_actions+=delta.changed_first_actions;
        s.exposure_skips+=delta.exposure_skips;s.non_scoring_replies+=delta.non_scoring_replies;
        s.dangerous_incumbents+=delta.dangerous_incumbents;
        s.health_hazards+=delta.health_hazards;
        s.health_target_alternatives+=delta.health_target_alternatives;
        s.nanoseconds+=delta.nanoseconds;
    });
}
pub(super) fn remember(values:&mut Vec<Candidate>,leaf:&Rc<Node>,first:&Rc<Node>,human:u8) {
    if !leaf.complete || (!leaf.context.turn_state.as_ref().is_some_and(|t|t.terminated)
        && stop(&leaf.context,1-human).is_some()) {return;}
    if let Some(old)=values.iter_mut().find(|v|Rc::ptr_eq(&v.first,first)) {
        if leaf.score>old.leaf.score {old.leaf=Rc::clone(leaf);}
    }else{
        values.push(Candidate {leaf:Rc::clone(leaf),first:Rc::clone(first)});
        values.sort_by(|a,b|b.leaf.score.total_cmp(&a.leaf.score));values.truncate(LEAVES);
    }
}
#[derive(Debug)]
enum Unknown {Limit,Native}
/// Stop at the next human choice or half end. Every hypothetical RNG/state
/// update stays in owned copies. Exhaustion/errors remain unknown.
fn project(leaf:&Node,ai:&Snapshot,human:u8,limit:usize,attempts:&mut usize)->Result<(Node,Snapshot),Unknown> {
    let mut ai=ai.clone();
    for step in &leaf.steps {step.native_logic.apply(&mut ai);}
    let mut n=leaf.clone();
    for operation in 0..=limit {
        let active=n.context.restarts.iter().find_map(|r|r.phase.as_ref()).map_or_else(||n.context.active_team(),|p|p.active_team);
        if n.context.turn_state.as_ref().is_some_and(|t|t.terminated) || active==human {return Ok((n,ai));}
        if operation==limit {return Err(Unknown::Limit);}
        *attempts+=1;
        let mut next=crate::native_ai_forecast::decision(&n.scene,&n.snapshot,&n.context,&ai,1-human).map_err(|_|Unknown::Native)?;
        if next.steps.len()!=1 {return Err(Unknown::Native);}
        n.scene=next.scene;n.snapshot=next.draw_snapshot;n.context=next.contact_context;
        n.owner=owner(&n.scene,&n.context).map_err(|_|Unknown::Native)?;
        n.steps.push(next.steps.remove(0));ai=next.native_ai_snapshot;
    }
    unreachable!()
}
#[cfg(feature="possession-exit-review")]
pub(super) fn exit_eligible(root:&Node,human:u8)->bool {
    if root.context.ball_head || root.context.ball_hand || root.context.restarts.iter().any(|r|r.phase.is_some())
        || !(1. ..=2.).contains(&root.context.restarts[human as usize].turns_remaining) {return false;}
    let Some(carrier)=root.owner.and_then(|id|root.scene.players.iter().find(|p|p.id==id && p.team==human && !p.is_goalkeeper())) else{return false;};
    let goal=[if human==0 {11}else{0},3];
    let distance=(carrier.x-goal[0]).abs().max((carrier.y-goal[1]).abs());
    if !(1..=4).contains(&distance) {return false;}
    let control=crate::play_calculator::effective_attributes(carrier,&root.scene.weather)[3];
    root.scene.players.iter().any(|p|p.team!=human && !p.wall
        && (p.x-carrier.x).abs().max((p.y-carrier.y).abs())<=1
        && crate::play_calculator::effective_attributes(p,&root.scene.weather)[2]>=control)
}
#[cfg(feature="possession-exit-review")]
fn exit_projection(first:&Node,root:&Captured,ai:&Snapshot,human:u8,budget:usize,used:&mut usize)->Result<Node,Unknown> {
    let mut n=first.clone();
    let active=n.context.active_team();
    if active==human && !n.context.turn_state.as_ref().is_some_and(|t|t.terminated) {
        if *used>=budget || !crate::turns::can_end(&n.context,human) {return Err(Unknown::Limit);}
        let p=n.scene.players.iter().find(|p|p.team==human && p.is_goalkeeper()).ok_or(Unknown::Native)?;
        let mut end=n.scene.clone();end.actor=p.id;end.action="end_turn".into();end.target=[p.x,p.y];end.receiver=None;
        *used+=1;n=super::advance(&n,super::Decision::Play(end),human,root).map_err(|_|Unknown::Native)?;
    }
    project(&n,ai,human,budget.saturating_sub(*used).min(8),used).map(|(n,_)|n)
}
/// At most two already generated shots. A completed native reply must actually
/// beat the incumbent; static marking only allocates this bounded comparison.
#[cfg(feature="possession-exit-review")]
pub(super) fn choose_exit(root:&Node,incumbent:&Rc<Node>,shots:&[Rc<Node>],human:u8,priority:Priority,
    objectives:&Objectives,ai:&Snapshot,budget:usize)->(Rc<Node>,usize) {
    let mut used=0;
    if budget<6 || !exit_opportunity(root,incumbent,shots,human) {return (Rc::clone(incumbent),used);}
    STATS.with(|s|s.borrow_mut().exit_reviews+=1);
    let Ok(baseline)=exit_projection(incumbent,&root.context,ai,human,budget,&mut used) else{
        STATS.with(|s|s.borrow_mut().exit_unknown+=1);return (Rc::clone(incumbent),used);
    };
    if baseline.owner.and_then(|id|baseline.scene.players.iter().find(|p|p.id==id)).is_some_and(|p|p.team==human) {
        return (Rc::clone(incumbent),used);
    }
    let mut best=simulation_score(&baseline,&root.context,human,priority,objectives);let mut selected=Rc::clone(incumbent);
    for candidate in shots.iter().take(2) {
        if budget.saturating_sub(used)<4 {break;}
        let Ok(end)=exit_projection(candidate,&root.context,ai,human,budget,&mut used) else{STATS.with(|s|s.borrow_mut().exit_unknown+=1);continue;};
        if super::valuation::new_red_card(&end.context,&root.context,human) {continue;}
        let value=simulation_score(&end,&root.context,human,priority,objectives);
        if value>best {best=value;selected=Rc::clone(candidate);}
    }
    if !Rc::ptr_eq(&selected,incumbent) {STATS.with(|s|s.borrow_mut().exit_changes+=1);}
    (selected,used)
}
#[cfg(feature="possession-exit-review")]
pub(super) fn exit_opportunity(root:&Node,incumbent:&Rc<Node>,shots:&[Rc<Node>],human:u8)->bool {
    !shots.is_empty() && exit_eligible(root,human) && incumbent.steps.first().is_some_and(|step|
        matches!(step.action.as_str(),"move"|"end_turn"|"swap") && step.actor!=root.owner)
        && incumbent.context.ball_position==root.context.ball_position
}
pub(super) fn choose(values:&[Candidate],incumbent:&Rc<Node>,root:&Captured,human:u8,priority:Priority,
    objectives:&Objectives,ai:&Snapshot,health_review:bool)->(Rc<Node>,usize) {
    let health_review=health_review || cfg!(feature="native-reply-risk");
    let operations=if health_review {8}else{4};
    let started=Instant::now();let mut delta=Stats {decisions:1,..Default::default()};
    let result=(||{
        let Some(current)=values.iter().find(|v|Rc::ptr_eq(&v.first,incumbent)) else {
            delta.no_complete_incumbent=1;return Rc::clone(incumbent);
        };
        delta.complete_incumbents=1;
        // A proposal prior allocates computation; it never certifies safety.
        // Plans skipped here keep the original bounded-search choice.
        if !health_review && super::reply::exposure(&current.leaf,human)<=0. {
            delta.exposure_skips=1;return Rc::clone(incumbent);
        }
        let Some(mut other)=values.iter().filter(|v|!Rc::ptr_eq(&v.first,incumbent))
            .max_by(|a,b|a.leaf.score.total_cmp(&b.leaf.score)) else {
            delta.no_alternative=1;return Rc::clone(incumbent);
        };
        let mut projections=vec![];
        for index in 0..2 {
            let candidate=if index==0 {current}else{other};
            match project(&candidate.leaf,ai,human,operations,&mut delta.native_operations) {
                Ok((n,_))=>{
                    let health_hazard=health_review && health_hazard(&n.context,root,human,priority,objectives);
                    if projections.is_empty() && !health_hazard && super::scores(&n.context)[1-human as usize]
                        <=super::scores(&current.leaf.context)[1-human as usize] {
                        delta.non_scoring_replies=1;return Rc::clone(incumbent);
                    }
                    if projections.is_empty() && health_hazard {delta.health_hazards=1;}
                    if projections.is_empty() && health_hazard {
                        let victims:Vec<_>=n.steps.iter().skip(current.leaf.steps.len())
                            .flat_map(|s|&s.contacts).filter(|c|c.resolution.injured
                                && current.leaf.scene.players.iter().any(|p|p.id==c.victim && p.team==human))
                            .map(|c|c.victim).collect();
                        if !victims.is_empty() {
                            if let Some(away)=values.iter().filter(|v|!Rc::ptr_eq(&v.first,incumbent)
                                && v.leaf.owner.is_none_or(|id|!victims.contains(&id)))
                                .max_by(|a,b|a.leaf.score.total_cmp(&b.leaf.score)) {
                                if !Rc::ptr_eq(&away.first,&other.first) {delta.health_target_alternatives=1;}
                                other=away;
                            }
                        }
                    }
                    projections.push(n);
                },
                Err(reason)=>{
                    delta.unknown_comparisons=1;
                    match reason {Unknown::Limit=>delta.operation_limits=1,Unknown::Native=>delta.native_errors=1}
                    return Rc::clone(incumbent);
                }
            }
            if projections.len()==1 {delta.dangerous_incumbents=1;}
        }
        delta.completed_comparisons=1;
        let difference=|n:&Node|{let s=super::scores(&n.context);s[human as usize]-s[1-human as usize]};
        let better_goal_difference=difference(&projections[1])>difference(&projections[0]);
        if (delta.health_hazards>0 || better_goal_difference) && simulation_score(&projections[1],root,human,priority,objectives)
            >simulation_score(&projections[0],root,human,priority,objectives) {
            delta.changed_first_actions=1;Rc::clone(&other.first)
        }else{Rc::clone(incumbent)}
    })();
    let operations=delta.native_operations;delta.nanoseconds=started.elapsed().as_nanos();record(delta);
    (result,operations)
}

fn health_hazard(c:&Captured,root:&Captured,human:u8,priority:Priority,objectives:&Objectives)->bool {
    (objectives.injuries>0. && super::valuation::new_injury(c,root,human))
        || (priority!=Priority::Win && objectives.cards>0. && super::valuation::new_red_card(c,root,human))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn possession_exit_option_defaults_off_and_cannot_replace_native_opponent() {
        let original=serde_json::json!({"beam_width":2,"max_actions":3,"replay_budget":72,"results":1,"priority":"balanced"});
        let mut options:super::super::Options=serde_json::from_value(original.clone()).unwrap();
        assert!(!options.possession_exit_review);assert_eq!(serde_json::to_value(&options).unwrap(),original);
        options.possession_exit_review=true;
        assert_eq!(serde_json::to_value(&options).unwrap()["possession_exit_review"],true);
        let state:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let mut rules=crate::simulation::Rules::default();rules.policies[0]=options;
        if cfg!(feature="possession-exit-review") {crate::simulation::validate(&state,&rules).unwrap();}
        else {assert!(crate::simulation::validate(&state,&rules).err().unwrap().contains("unavailable"));}
        rules.policies[1].possession_exit_review=true;assert!(crate::simulation::validate(&state,&rules).is_err());
        rules.policies[1].possession_exit_review=false;rules.opponent=crate::simulation::Opponent::DiagnosticPlanner;
        assert!(crate::simulation::validate(&state,&rules).is_err());
    }
    #[cfg(feature="possession-exit-review")]
    #[test]
    fn exposed_carrier_gate_is_mirrored_and_respects_foot_possession_and_budget() {
        for human in [0u8,1] {
            let (mut root,ai)=fixture();root.context.ball_head=false;root.context.ball_hand=false;
            for r in &mut root.context.restarts {r.phase=None;}
            root.context.restarts[human as usize].turns_remaining=2.;
            let own=root.scene.players.iter().position(|p|p.team==human && !p.is_goalkeeper()).unwrap();
            let other=root.scene.players.iter().position(|p|p.team!=human && !p.is_goalkeeper()).unwrap();
            let x=if human==0 {8}else{3};
            root.scene.players[own].x=x;root.scene.players[own].y=3;root.scene.players[own].attributes[3]=1.;
            root.scene.players[other].x=x;root.scene.players[other].y=4;root.scene.players[other].attributes[2]=99.;
            root.owner=Some(root.scene.players[own].id);assert!(exit_eligible(&root,human));
            let first=Rc::new(root.clone());let (selected,used)=choose_exit(&root,&first,&[Rc::clone(&first)],human,Priority::Balanced,&Objectives::default(),&ai,0);
            assert!(Rc::ptr_eq(&selected,&first));assert_eq!(used,0);
            root.context.ball_head=true;assert!(!exit_eligible(&root,human));root.context.ball_head=false;
            root.context.ball_hand=true;assert!(!exit_eligible(&root,human));root.context.ball_hand=false;
            root.context.restarts[human as usize].turns_remaining=3.;assert!(!exit_eligible(&root,human));
            root.context.restarts[human as usize].turns_remaining=2.;root.scene.players[own].x=5;
            assert!(!exit_eligible(&root,human));
        }
    }
    #[test]
    fn runtime_review_is_opt_in_and_preserves_legacy_policy_serialization() {
        let original=serde_json::json!({"beam_width":2,"max_actions":3,"replay_budget":72,"results":1,"priority":"balanced"});
        let mut options:super::super::Options=serde_json::from_value(original.clone()).unwrap();
        assert!(!options.native_reply_review);
        assert!(!options.native_health_review);
        assert_eq!(serde_json::to_value(&options).unwrap(),original);
        options.native_reply_review=true;
        assert_eq!(serde_json::to_value(&options).unwrap()["native_reply_review"],true);
        assert!(serde_json::to_value(&options).unwrap().get("native_health_review").is_none());
        options.native_health_review=true;
        assert_eq!(serde_json::to_value(&options).unwrap()["native_health_review"],true);
        let state:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let mut rules=crate::simulation::Rules::default();rules.policies[0]=options;
        crate::simulation::validate(&state,&rules).unwrap();
        rules.policies[0].native_reply_review=false;
        assert!(crate::simulation::validate(&state,&rules).unwrap_err().contains("requires native response review"));
        rules.policies[0].native_reply_review=true;
        rules.policies[1].native_reply_review=true;
        assert!(crate::simulation::validate(&state,&rules).unwrap_err().contains("opponent tactics"));
        rules.policies[1].native_reply_review=false;rules.opponent=crate::simulation::Opponent::DiagnosticPlanner;
        assert!(crate::simulation::validate(&state,&rules).unwrap_err().contains("requires the native AI"));
    }
    fn fixture()->(Node,Snapshot) {
        let i=crate::native_ai_forecast::tests::projected();
        let owner=owner(&i.scene,&i.contact_context).unwrap();
        (Node {scene:i.scene,snapshot:i.draw_snapshot,context:i.contact_context,owner,steps:vec![],
            score:0.,stop:Some("Opponent turn"),complete:true},i.native_ai_snapshot)
    }
    #[test]
    fn health_trigger_respects_human_side_objectives_and_win_priority() {
        let (n,_)=fixture();let root=n.context;
        for human in [0u8,1] {
            let mut injured=root.clone();
            let id=injured.restarts[human as usize].roster.as_ref().unwrap().active[0].field_id;
            let player=injured.players.get_mut(&id).unwrap();
            player.injured=true;player.recovery_days=200.;
            let mut weights=Objectives::default();
            assert!(health_hazard(&injured,&root,human,Priority::Balanced,&weights));
            assert!(!health_hazard(&injured,&root,1-human,Priority::Balanced,&weights));
            assert!(health_hazard(&injured,&root,human,Priority::Win,&weights));
            weights.injuries=0.;
            assert!(!health_hazard(&injured,&root,human,Priority::Balanced,&weights));
            injured.game.teams[human as usize].red_cards+=1;
            assert!(health_hazard(&injured,&root,human,Priority::Balanced,&weights));
            weights.cards=0.;
            assert!(!health_hazard(&injured,&root,human,Priority::Balanced,&weights));
        }
    }
    #[test]
    fn projection_matches_native_operations_and_preserves_all_input_rng() {
        let (n,ai)=fixture();let original=serde_json::to_value((&n.scene,&n.snapshot,&n.context,&ai)).unwrap();
        let expected=crate::native_ai_forecast::forecast(&n.scene,&n.snapshot,&n.context,&ai,0).unwrap();
        let mut attempts=0;let (actual,actual_ai)=project(&n,&ai,1,128,&mut attempts).unwrap();
        assert_eq!(attempts,expected.steps.len());
        assert_eq!(serde_json::to_value((&actual.scene,&actual.snapshot,&actual.context,&actual_ai)).unwrap(),
            serde_json::to_value((&expected.scene,&expected.draw_snapshot,&expected.contact_context,&expected.native_ai_snapshot)).unwrap());
        assert_eq!(serde_json::to_value((&n.scene,&n.snapshot,&n.context,&ai)).unwrap(),original);
        let mut attempts=0;assert!(matches!(project(&n,&ai,1,0,&mut attempts),Err(Unknown::Limit)));assert_eq!(attempts,0);
    }
    #[test]
    fn incomplete_native_projection_keeps_the_incumbent_instead_of_assuming_safety() {
        reset();let (n,mut ai)=fixture();let root=n.context.clone();
        let first=Rc::new(n.clone());let other=Rc::new(n.clone());let mut values=vec![];
        remember(&mut values,&first,&first,1);remember(&mut values,&other,&other,1);
        ai.warnings.push("Synthetic incomplete capture".into());
        let (selected,operations)=choose(&values,&first,&root,1,Priority::Balanced,&Objectives::default(),&ai,false);
        assert!(Rc::ptr_eq(&selected,&first));assert_eq!(operations,1);
        assert_eq!(stats()["unknown_comparisons"],1);assert_eq!(stats()["changed_first_actions"],0);
    }
}
