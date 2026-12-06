//! Exact delivery/finish probes retaining distinct free-kick taker prefixes.
//! Explicit policy supplement: at most 32 native replays; ordinary beam is intact.
use super::*;
use std::rc::Rc;

pub(super) fn eligible(root:&Node,human:u8)->bool {
    if let Some(p)=root.context.restarts.iter().find_map(|r|r.phase.as_ref()) {
        p.kind=="free_kick" && p.active_team==human && p.kick_team==human && (4..=6).contains(&p.move_count)
    }else{
        root.context.restarts[human as usize].free_kick && root.context.restarts[human as usize].turns_remaining>=2.
            && root.owner.is_some_and(|id|root.scene.players.iter().any(|p|p.id==id && p.team==human))
    }
}
pub(super) fn retain(root:&Node,child:&Node)->bool {
    let Some(p)=root.context.restarts.iter().find_map(|r|r.phase.as_ref()) else{return false};
    match child.steps.first().and_then(|s|s.restart_choice.as_ref()) {
        Some(crate::restart_decisions::Choice::Place{..})=>(4..=5).contains(&p.move_count),
        Some(crate::restart_decisions::Choice::Skip)=>p.move_count>=5,
        _=>false,
    }
}
fn play(node:&Node,actor:u32,action:&str,target:[i32;2])->Decision {
    let mut scene=node.scene.clone();scene.actor=actor;scene.ball=node.owner.unwrap_or(actor);
    scene.action=action.into();scene.target=target;scene.receiver=None;Decision::Play(scene)
}
fn finisher(node:&Node,human:u8,actor:Option<u32>)->Option<&crate::play_calculator::Footballer> {
    node.scene.players.iter().filter(|p|p.team==human && Some(p.id)!=actor && !p.wall && !p.is_goalkeeper()
        && (2..=4).contains(&p.y) && if human==0 {p.x>=8}else{p.x<=3})
        .min_by(|a,b| {
            let key=|p:&crate::play_calculator::Footballer|(if human==0 {11-p.x}else{p.x},(p.y-3).abs());
            key(a).cmp(&key(b)).then_with(||crate::play_calculator::effective_attributes(b,&node.scene.weather)[0]
                .total_cmp(&crate::play_calculator::effective_attributes(a,&node.scene.weather)[0])).then(a.id.cmp(&b.id))
        })
}
/// Cheap allocation cue only. Later native placements and forecasts still
/// determine legality and whether a new complete-match policy is worthwhile.
pub(super) fn opportunity(root:&Node,human:u8)->bool {
    let choosing_taker=root.context.restarts.iter().any(|r|r.phase.as_ref().is_some_and(|p|p.move_count==4));
    finisher(root,human,if choosing_taker {None}else{root.owner}).is_some()
}
pub(super) fn review(root:&Node,prefixes:&[Rc<Node>],placement:Option<&crate::restart_decisions::Choice>,human:u8,budget:usize)->(Vec<(Rc<Node>,Node)>,usize) {
    if !eligible(root,human) {return (vec![],0);}
    let mut used=0;let mut routes=vec![];
    let mut starts:Vec<_>=if root.context.restarts.iter().all(|r|r.phase.is_none()) {
        vec![(Rc::new(root.clone()),false)]
    }else{prefixes.iter().cloned().map(|p|(p,true)).collect()};
    // Taker alternatives retain native order. At subsequent placement steps,
    // examine the ordinary beam's strongest actual placement prefixes first.
    if root.context.restarts.iter().any(|r|r.phase.as_ref().is_some_and(|p|p.move_count==5)) {
        starts.sort_by(|a,b|b.0.score.total_cmp(&a.0.score));
    }
    for (prefix,has_first) in starts {
        let needs_skip=prefix.context.restarts.iter().any(|r|r.phase.is_some());
        let placement=placement.filter(|choice|prefix.context.restarts.iter().any(|r|r.phase.as_ref().is_some_and(|p|p.move_count==5))
            && crate::restart_decisions::choices(&prefix.scene,&prefix.context).is_ok_and(|choices|choices.contains(choice)));
        if budget.saturating_sub(used)<2+usize::from(needs_skip)+usize::from(placement.is_some()) {break;}
        let placed=if let Some(choice)=placement {
            used+=1;
            match advance(&prefix,Decision::Restart(choice.clone()),human,&root.context) {Ok(n)=>n,Err(_)=>continue}
        }else{(*prefix).clone()};
        let prepared=if needs_skip {
            used+=1;
            match advance(&placed,Decision::Restart(crate::restart_decisions::Choice::Skip),human,&root.context) {
                Ok(n)=>n,Err(_)=>continue,
            }
        }else{placed};
        if prepared.stop.is_some() || prepared.context.restarts.iter().any(|r|r.phase.is_some()) {continue;}
        let Some(actor)=prepared.owner else{continue};
        let receiver=finisher(&prepared,human,Some(actor));
        let Some(receiver)=receiver else{continue};let target=point(receiver);let receiver=receiver.id;
        used+=1;
        let Ok(passed)=advance(&prepared,play(&prepared,actor,"pass",target),human,&root.context) else{continue};
        if passed.stop.is_some() || passed.owner!=Some(receiver) {continue;}
        let first=if has_first {Rc::clone(&prefix)}else{Rc::new(passed.clone())};
        used+=1;
        let Ok(finished)=advance(&passed,play(&passed,receiver,"precision",[if human==0 {11}else{0},3]),human,&root.context) else{continue};
        if scores(&finished.context)[human as usize]>scores(&root.context)[human as usize]
            && !valuation::new_red_card(&finished.context,&root.context,human) {routes.push((first,finished));}
    }
    (routes,used)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->(Node,Options,crate::simulation_manager::Policy) {
        let value:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/late-free-kick-review.json")).unwrap();
        let state:crate::simulation::State=serde_json::from_value(value["state"].clone()).unwrap();
        let rules:crate::simulation::Rules=serde_json::from_value(value["rules"].clone()).unwrap();
        let root=Node{owner:owner(&state.scene,&state.contact_context).unwrap(),scene:state.scene,snapshot:state.draw_snapshot,
            context:state.contact_context,steps:vec![],score:0.,stop:None,complete:false};
        let mut options=rules.policies[0].clone();options.setpiece_route_review=true;
        (root,options,rules.management[0])
    }
    #[test]
    fn native_routes_preserve_prefix_identity_and_all_inputs_with_a_fixed_supplement() {
        let (root,_,_)=fixture();let human=1;
        let before=serde_json::to_value((&root.scene,&root.snapshot,&root.context)).unwrap();
        let prefixes:Vec<_>=crate::restart_decisions::choices(&root.scene,&root.context).unwrap().into_iter()
            .map(|c|Rc::new(advance(&root,Decision::Restart(c),human,&root.context).unwrap())).collect();
        let placement=crate::restart_decisions::Choice::Place{player:102,position:[1,5]};
        for budget in [0,1,2,3,6,32] {
            let (routes,used)=review(&root,&prefixes,Some(&placement),human,budget);
            assert!(used<=budget);
            if budget<3 {assert!(routes.is_empty() && used==0);}
            if budget==32 {assert!(!routes.is_empty(),"The captured free kick contains a native pass/precision goal");}
            for (first,end) in routes {
                assert_eq!(first.steps.len(),1);assert_eq!(first.steps[0].action,"restart_taker");
                assert!(prefixes.iter().any(|p|Rc::ptr_eq(p,&first)),"Reuse the original first replay, not a fabricated callback");
                assert_eq!(first.snapshot.generator.index,root.snapshot.generator.index);
                assert_eq!(end.steps.last().unwrap().action,"precision");
                assert!(scores(&end.context)[human as usize]>scores(&root.context)[human as usize]);
            }
            assert_eq!(serde_json::to_value((&root.scene,&root.snapshot,&root.context)).unwrap(),before);
        }
    }
    #[test]
    fn ordinary_play_and_opponent_setup_receive_no_supplement() {
        let (mut root,_,_)=fixture();
        assert!(!eligible(&root,0));assert_eq!(review(&root,&[],None,0,32).1,0);
        root.context.restarts[1].phase=None;root.context.restarts[1].free_kick=false;
        assert!(!eligible(&root,1));assert_eq!(review(&root,&[],None,1,32).1,0);
    }
    #[test]
    fn match_policy_returns_only_one_legal_native_operation_with_bounded_replays() {
        let (root,options,manager)=fixture();
        let (scene,snapshot,context,step,replays)=simulation_decision(&root.scene,&root.snapshot,&root.context,&options,
            &Default::default(),true,manager).unwrap();
        assert!(replays<=options.replay_budget+32);
        assert_eq!(step.action,"restart_taker");
        assert_eq!(context.game.duration,root.context.game.duration);
        assert_eq!(serde_json::to_value(snapshot).unwrap(),serde_json::to_value(&root.snapshot).unwrap());
        let manual=crate::restart_decisions::preview(&root.scene,&root.context,step.restart_choice.as_ref().unwrap()).unwrap();
        assert_eq!(serde_json::to_value(scene).unwrap(),serde_json::to_value(manual.scene).unwrap());
        assert_eq!(serde_json::to_value(context).unwrap(),serde_json::to_value(manual.contact_context).unwrap());
    }
    #[test]
    fn a_known_direct_goal_keeps_its_taker_without_spending_a_supplement() {
        let value:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/early-free-kick-goal.json")).unwrap();
        let state:crate::simulation::State=serde_json::from_value(value["state"].clone()).unwrap();
        let mut rules:crate::simulation::Rules=serde_json::from_value(value["rules"].clone()).unwrap();
        rules.policies[0].setpiece_route_review=true;
        let expected:Option<crate::restart_decisions::Choice>=serde_json::from_value(value["expected_first"]["restart_choice"].clone()).unwrap();
        let (_,_,_,step,replays)=simulation_decision(&state.scene,&state.draw_snapshot,&state.contact_context,
            &rules.policies[0],&rules.objectives[0],true,rules.management[0]).unwrap();
        assert_eq!(step.restart_choice,expected);
        assert!(replays<=rules.policies[0].replay_budget,"Do not allocate another goal route when the ordinary search already has one");
    }
    #[test]
    fn ordinary_policy_records_opportunity_without_applying_the_experiment() {
        let value:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/late-free-kick-review.json")).unwrap();
        let state:crate::simulation::State=serde_json::from_value(value["state"].clone()).unwrap();
        let mut rules:crate::simulation::Rules=serde_json::from_value(value["rules"].clone()).unwrap();rules.max_decisions=1;
        assert!(!rules.policies[0].setpiece_route_review);
        let report=crate::simulation::run(&state,&rules).unwrap();
        assert!(report.setpiece_opportunity);
        assert_eq!(report.events[0].step.actor,Some(107));
        assert!(serde_json::to_value(report).unwrap().get("setpiece_opportunity").is_none());
        let value:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/early-free-kick-goal.json")).unwrap();
        let state:crate::simulation::State=serde_json::from_value(value["state"].clone()).unwrap();
        let mut rules:crate::simulation::Rules=serde_json::from_value(value["rules"].clone()).unwrap();rules.max_decisions=1;
        assert!(!crate::simulation::run(&state,&rules).unwrap().setpiece_opportunity);
    }
    #[test]
    fn an_unresolved_setup_without_a_central_finisher_does_not_allocate_a_match() {
        let (mut root,_,_)=fixture();assert!(opportunity(&root,1));
        for p in root.scene.players.iter_mut().filter(|p|p.team==1 && p.x<=3 && (2..=4).contains(&p.y)) {p.x=5;}
        assert!(!opportunity(&root,1));
    }
}
