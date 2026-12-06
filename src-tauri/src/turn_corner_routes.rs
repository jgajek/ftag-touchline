//! Compound aerial-lane assignments before pruning a preparatory placement.
//! Every human transition and actual native operation shares one 32-call bound.
use super::*;
use std::rc::Rc;
pub(super) fn eligible(c:&Captured,human:u8)->bool {
    c.restarts.iter().find_map(|r|r.phase.as_ref()).is_some_and(|p|
        p.kind=="corner" && p.active_team==human && p.kick_team!=human && (3..=5).contains(&p.move_count))
}
fn routes(root:&Node,human:u8)->Vec<Vec<crate::restart_decisions::Choice>> {
    use crate::restart_decisions::Choice;
    let front=if human==0 {1}else{10};let back=if human==0 {1}else{-1};
    let remaining=root.context.restarts.iter().find_map(|r|r.phase.as_ref()).map_or(0,|p|6-p.move_count) as usize;
    let mut own:Vec<_>=root.scene.players.iter().filter(|p|p.team==human && !p.wall && !p.is_goalkeeper()
        && root.context.players.get(&p.id).is_some_and(|m|!m.unavailable && m.role.as_deref()!=Some("gk"))
        && crate::crossing::head_level(p)>0).collect();
    own.sort_by(|a,b|crate::crossing::head_level(b).cmp(&crate::crossing::head_level(a)).then(a.id.cmp(&b.id)));
    own.truncate(2);
    let mut threats=std::collections::BTreeMap::<i32,u8>::new();
    for p in root.scene.players.iter().filter(|p|p.team!=human && !p.wall && (2..=4).contains(&p.y)
        && (p.x-front)*back>=0 && (p.x-front)*back<=2
        && (p.x==front || crate::crossing::head_level(p)>0)) {
        threats.entry(p.y).and_modify(|v|*v=(*v).max(crate::crossing::head_level(p)))
            .or_insert(crate::crossing::head_level(p));
    }
    let mut lanes:Vec<_>=threats.into_iter().collect();
    lanes.sort_by(|a,b|b.1.cmp(&a.1).then(a.0.cmp(&b.0)));lanes.truncate(own.len());own.truncate(lanes.len());
    if own.is_empty(){return vec![];}
    let mut assignments=vec![lanes.iter().map(|r|r.0).collect::<Vec<_>>()];
    if own.len()==2 {let mut reverse=assignments[0].clone();reverse.reverse();assignments.push(reverse);}
    let mut out=vec![];let mut seen=BTreeSet::new();
    for assignment in assignments {
        let blocker=own.iter().zip(&assignment).find_map(|(p,y)|root.scene.players.iter()
            .find(|q|point(q)==[front,*y] && q.id!=p.id).map(point));
        let mut parking=vec![[front,1],[front,5],[front+2*back,1],[front+2*back,5],[front+back,0],[front+back,6]];
        if let Some(at)=blocker {parking.sort_by_key(|p|((p[0]-at[0]).pow(2)+(p[1]-at[1]).pow(2),p[0],p[1]));}
        for park in parking {
            let mut positions:std::collections::BTreeMap<_,_>=root.scene.players.iter().map(|p|(p.id,point(p))).collect();
            let mut route=vec![];let mut valid=true;
            for (p,y) in own.iter().zip(&assignment) {
                let target=[front,*y];if positions[&p.id]==target {continue;}
                if let Some((&id,_))=positions.iter().find(|(_,at)|**at==target) {
                    if positions.values().any(|at|*at==park)
                        || root.scene.players.iter().find(|q|q.id==id).is_none_or(|q|q.team!=human || q.is_goalkeeper()) {
                        valid=false;break;
                    }
                    route.push(Choice::Place{player:id,position:park});positions.insert(id,park);
                }
                route.push(Choice::Place{player:p.id,position:target});positions.insert(p.id,target);
            }
            if valid && !route.is_empty() && route.len()<=remaining {
                let key=serde_json::to_vec(&route).unwrap();if seen.insert(key) {out.push(route);}
            }
        }
    }
    out
}
fn spend(used:&mut usize,budget:usize)->bool {
    if *used>=budget {false}else{*used+=1;true}
}
fn finish(n:&Node,root:&Node,human:u8,used:&mut usize,budget:usize)->Option<Node> {
    if eligible(&n.context,human) {
        if !spend(used,budget){return None;}
        advance(n,Decision::Restart(crate::restart_decisions::Choice::Skip),human,&root.context).ok()
    }else{Some(n.clone())}
}
/// None is unknown, including another attacking restart needing human input.
fn reply(n:&Node,root:&Node,human:u8,ai:&crate::native_ai::Snapshot,used:&mut usize,budget:usize)->Option<bool> {
    let native=1-human;let mut ai=ai.clone();for step in &n.steps {step.native_logic.apply(&mut ai);}
    let mut scene=n.scene.clone();let mut snapshot=n.snapshot.clone();let mut context=n.context.clone();
    loop {
        if scores(&context)[native as usize]>scores(&root.context)[native as usize] {return Some(true);}
        let phase=context.restarts.iter().find_map(|r|r.phase.as_ref());
        let ended=context.turn_state.as_ref().is_some_and(|t|t.terminated);
        if ended || phase.map_or(context.active_team(),|p|p.active_team)!=native {
            if !ended && phase.is_some_and(|p|p.kick_team==native) {return None;}
            return (!valuation::new_red_card(&context,&root.context,human)).then_some(false);
        }
        if !spend(used,budget){return None;}
        let next=crate::native_ai_forecast::decision(&scene,&snapshot,&context,&ai,native).ok()?;
        if next.steps.len()!=1 {return None;}
        scene=next.scene;snapshot=next.draw_snapshot;context=next.contact_context;ai=next.native_ai_snapshot;
    }
}
pub(super) fn review(root:&Node,ordinary:&Rc<Node>,human:u8,ai:&crate::native_ai::Snapshot,budget:usize)
    ->(Option<Rc<Node>>,usize) {
    if !eligible(&root.context,human){return (None,0);}
    let mut used=0;
    let baseline=finish(ordinary,root,human,&mut used,budget);
    if baseline.as_ref().and_then(|n|reply(n,root,human,ai,&mut used,budget))!=Some(true) {return (None,used);}
    for route in routes(root,human) {
        if budget.saturating_sub(used)<route.len()+1 {break;}
        let mut node=root.clone();let mut first=None;let mut valid=true;
        for choice in route {
            if !spend(&mut used,budget){valid=false;break;}
            match advance(&node,Decision::Restart(choice),human,&root.context) {
                Ok(next)=>{node=next;if first.is_none(){first=Some(Rc::new(node.clone()));}},
                Err(_)=>{valid=false;break;},
            }
        }
        if !valid {continue;}
        if let Some(completed)=finish(&node,root,human,&mut used,budget) {
            if reply(&completed,root,human,ai,&mut used,budget)==Some(false) {return (first,used);}
        }
    }
    (None,used)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->(Node,crate::native_ai::Snapshot,crate::simulation::Rules) {
        let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/corner-lane-defense.json")).unwrap();
        let state:crate::simulation::State=serde_json::from_value(v["state"].clone()).unwrap();
        let strategy:crate::simulation_adversarial::Strategy=serde_json::from_value(v["strategy"].clone()).unwrap();
        let mut rules=crate::simulation::Rules::default();strategy.configure_rules(&mut rules);
        (Node{owner:owner(&state.scene,&state.contact_context).unwrap(),scene:state.scene,snapshot:state.draw_snapshot,
            context:state.contact_context,steps:vec![],score:0.,stop:None,complete:false},state.native_ai_snapshot.unwrap(),rules)
    }
    fn bytes(n:&Node)->Vec<u8> {
        let caches:Vec<_>=n.context.players.iter().map(|(id,p)|(id,&p.ability_state,p.pressing_cache_known)).collect();
        serde_json::to_vec(&(&n.scene,&n.snapshot,&n.context,caches)).unwrap()
    }
    #[test]
    fn a_compound_setup_defeats_the_native_corner_without_mutation_and_with_one_total_bound() {
        let (root,ai,_)=fixture();let original=bytes(&root);let ai_before=serde_json::to_vec(&ai).unwrap();
        let ordinary=Rc::new(advance(&root,Decision::Restart(crate::restart_decisions::Choice::Skip),0,&root.context).unwrap());
        for budget in [0,1,4,5,6,12,32] {
            let (candidate,used)=review(&root,&ordinary,0,&ai,budget);assert!(used<=budget);
            if budget>=6 {
                let first=candidate.unwrap();assert_eq!(first.steps.len(),1);
                assert_eq!(first.steps[0].restart_choice,Some(crate::restart_decisions::Choice::Place{player:3,position:[1,1]}));
            }
            assert_eq!(bytes(&root),original);assert_eq!(serde_json::to_vec(&ai).unwrap(),ai_before);
        }
    }
    #[test]
    fn live_policy_recomputes_each_input_and_does_not_commit_its_forecast_future() {
        let (mut root,mut ai,mut rules)=fixture();rules.policies[0].corner_route_review=true;
        let expected=[(3,[1,1]),(2,[1,2])];
        for i in 0..3 {
            let (s,d,c,step,cost)=simulation_decision_with_ai(&root.scene,&root.snapshot,&root.context,
                &rules.policies[0],&rules.objectives[0],true,rules.management[0],&ai).unwrap();
            assert!(cost<=rules.policies[0].replay_budget+32);
            if i<2 {let (player,position)=expected[i];
                assert_eq!(step.restart_choice,Some(crate::restart_decisions::Choice::Place{player,position}));}
            // Re-evaluation may retain the ordinary Skip once the native shot
            // is safe; completing a previously forecast third move is not required.
            assert!(step.restart_choice.is_some());
            assert_eq!(serde_json::to_value(&d).unwrap(),serde_json::to_value(&root.snapshot).unwrap());
            assert_eq!(serde_json::to_value(&c.campaign_generator).unwrap(),serde_json::to_value(&root.context.campaign_generator).unwrap());
            step.native_logic.apply(&mut ai);root=Node{owner:owner(&s,&c).unwrap(),scene:s,snapshot:d,context:c,
                steps:vec![],score:0.,stop:None,complete:false};
        }
        let mut used=0;assert_eq!(reply(&root,&root,0,&ai,&mut used,32),Some(false));
    }
    #[test]
    fn unsupported_native_reply_and_non_defensive_phases_never_become_safe_predictions() {
        let (root,mut ai,_)=fixture();let ordinary=Rc::new(advance(&root,Decision::Restart(crate::restart_decisions::Choice::Skip),0,&root.context).unwrap());
        ai.generator.words.clear();assert!(review(&root,&ordinary,0,&ai,32).0.is_none());
        assert_eq!(review(&root,&ordinary,1,&ai,32).1,0);
        let mut normal=root.clone();normal.context.restarts.iter_mut().for_each(|r|r.phase=None);
        assert_eq!(review(&normal,&ordinary,0,&ai,32).1,0);
    }
}
