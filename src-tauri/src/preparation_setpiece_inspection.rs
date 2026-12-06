//! Ephemeral proof that enabling set-piece review cannot change a match.
//! Missing, truncated, cached or unsupported evidence always falls back to a game.
use crate::{discipline::Captured,draw_forecast::Snapshot,play_calculator::Scene,
    simulation::{Objectives,Report},simulation_manager::Policy,turn_search::{Options,Step}};
use std::{cell::RefCell,collections::BTreeMap};

const LIMIT:usize=4;
#[derive(Clone)]
struct Checkpoint {
    scene:Scene,snapshot:Snapshot,context:Captured,options:Options,objectives:Objectives,
    allow_end_turn:bool,management:Policy,committed:Vec<u8>,
}
#[derive(Clone,Default)]
struct Evidence {checkpoints:Vec<Checkpoint>,truncated:bool}
#[derive(Default)]
struct Collection {current:Option<Evidence>,completed:BTreeMap<Vec<u8>,Evidence>}
thread_local! {static MEMORY:RefCell<Option<Collection>>=const {RefCell::new(None)};}
pub(crate) struct Scope(Option<Collection>);
impl Scope {
    pub fn enter()->Self {Self(MEMORY.with(|m|m.replace(Some(Collection::default()))))}
}
impl Drop for Scope {fn drop(&mut self){MEMORY.with(|m|{m.replace(self.0.take());});}}
pub(crate) fn begin(supported:bool) {
    MEMORY.with(|m|if let Some(c)=m.borrow_mut().as_mut(){c.current=supported.then(Evidence::default);});
}
fn committed(scene:&Scene,snapshot:&Snapshot,context:&Captured,step:&Step)->Option<Vec<u8>> {
    // Normal portable JSON omits execution caches and private event effects.
    // Include them explicitly: they can affect later decisions and save metrics.
    let caches:Vec<_>=context.players.iter().map(|(id,p)|(id,&p.ability_state,p.pressing_cache_known)).collect();
    serde_json::to_vec(&(scene,snapshot,context,step,step.native_logic,step.saved_shots,caches)).ok()
}
pub(crate) fn record(scene:&Scene,snapshot:&Snapshot,context:&Captured,options:&Options,
    objectives:&Objectives,allow_end_turn:bool,management:Policy,
    next_scene:&Scene,next_snapshot:&Snapshot,next_context:&Captured,step:&Step) {
    MEMORY.with(|m|{
        let mut m=m.borrow_mut();let Some(e)=m.as_mut().and_then(|c|c.current.as_mut()) else{return};
        if e.truncated{return;}
        if e.checkpoints.len()==LIMIT {e.truncated=true;e.checkpoints.clear();return;}
        let Some(committed)=committed(next_scene,next_snapshot,next_context,step) else{e.truncated=true;return};
        e.checkpoints.push(Checkpoint{scene:scene.clone(),snapshot:snapshot.clone(),context:context.clone(),
            options:options.clone(),objectives:*objectives,allow_end_turn,management,committed});
    });
}
pub(crate) fn finish(key:Vec<u8>,report:&Report) {
    MEMORY.with(|m|if let Some(c)=m.borrow_mut().as_mut(){
        if let Some(e)=c.current.take(){
            if report.complete && report.failure.is_none() && c.completed.len()<16 {c.completed.insert(key,e);}
        }
    });
}
/// Some(replays) proves all possible first divergences are absent. Work is
/// counted separately from policy replay costs used to rank match outcomes.
pub(crate) fn unchanged(key:&[u8])->Option<usize> {
    let evidence=MEMORY.with(|m|m.borrow().as_ref()?.completed.get(key).cloned())?;
    if evidence.truncated{return None;}
    let mut replays=0;
    for c in evidence.checkpoints {
        let mut options=c.options;options.setpiece_route_review=true;
        let (s,d,context,step,cost)=crate::turn_search::simulation_decision(&c.scene,&c.snapshot,&c.context,
            &options,&c.objectives,c.allow_end_turn,c.management).ok()?;
        replays+=cost;
        if committed(&s,&d,&context,&step)?!=c.committed{return None;}
    }
    Some(replays)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request()->(crate::simulation::State,crate::simulation::Rules) {
        let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/late-free-kick-review.json")).unwrap();
        (serde_json::from_value(v["state"].clone()).unwrap(),serde_json::from_value(v["rules"].clone()).unwrap())
    }
    fn publish() {
        MEMORY.with(|m|{let mut m=m.borrow_mut();let c=m.as_mut().unwrap();
            let e=c.current.take().unwrap();c.completed.insert(vec![1],e);});
    }
    #[test]
    fn changed_taker_requires_the_complete_match_and_preserves_inputs() {
        let _scope=Scope::enter();begin(true);let (s,r)=request();
        let before=serde_json::to_vec(&s).unwrap();
        crate::simulation::run(&s,&crate::simulation::Rules{max_decisions:1,..r}).unwrap();
        publish();assert!(unchanged(&[1]).is_none());
        assert_eq!(serde_json::to_vec(&s).unwrap(),before);
    }
    #[test]
    fn exact_committed_state_rng_event_and_logic_are_required() {
        let _scope=Scope::enter();let (s,r)=request();
        let mut options=r.policies[0].clone();options.setpiece_route_review=true;
        let (ns,nd,nc,step,_)=crate::turn_search::simulation_decision(&s.scene,&s.draw_snapshot,&s.contact_context,
            &options,&r.objectives[0],true,r.management[0]).unwrap();
        options.setpiece_route_review=false;
        begin(true);record(&s.scene,&s.draw_snapshot,&s.contact_context,&options,&r.objectives[0],true,r.management[0],
            &ns,&nd,&nc,&step);publish();
        assert!(unchanged(&[1]).is_some());
        MEMORY.with(|m|m.borrow_mut().as_mut().unwrap().completed.get_mut(&vec![1]).unwrap()
            .checkpoints[0].committed.push(0));
        assert!(unchanged(&[1]).is_none());
    }
    #[test]
    fn missing_truncated_and_unsupported_evidence_never_prove_equivalence() {
        let _scope=Scope::enter();assert!(unchanged(&[1]).is_none());
        begin(false);assert!(MEMORY.with(|m|m.borrow().as_ref().unwrap().current.is_none()));
        begin(true);MEMORY.with(|m|m.borrow_mut().as_mut().unwrap().current.as_mut().unwrap().truncated=true);
        publish();assert!(unchanged(&[1]).is_none());
        {let _nested=Scope::enter();assert!(unchanged(&[1]).is_none());}
        assert!(MEMORY.with(|m|m.borrow().as_ref().unwrap().completed.contains_key(&vec![1])));
    }
    #[test]
    fn capture_limit_discards_all_partial_evidence() {
        let _scope=Scope::enter();begin(true);let (s,r)=request();
        let (_,_,_,step,_)=crate::turn_search::simulation_decision(&s.scene,&s.draw_snapshot,&s.contact_context,
            &r.policies[0],&r.objectives[0],true,r.management[0]).unwrap();
        for _ in 0..=LIMIT {record(&s.scene,&s.draw_snapshot,&s.contact_context,&r.policies[0],&r.objectives[0],true,
            r.management[0],&s.scene,&s.draw_snapshot,&s.contact_context,&step);}
        publish();assert!(unchanged(&[1]).is_none());
        MEMORY.with(|m|assert!(m.borrow().as_ref().unwrap().completed[&vec![1]].checkpoints.is_empty()));
    }
    #[test]
    fn hidden_execution_caches_logic_and_save_counters_are_part_of_the_proof() {
        let (s,r)=request();
        let (ns,nd,nc,step,_)=crate::turn_search::simulation_decision(&s.scene,&s.draw_snapshot,&s.contact_context,
            &r.policies[0],&r.objectives[0],true,r.management[0]).unwrap();
        let before=committed(&ns,&nd,&nc,&step).unwrap();
        let mut changed=step.clone();changed.native_logic.state=!changed.native_logic.state;
        assert_ne!(committed(&ns,&nd,&nc,&changed).unwrap(),before);
        changed=step.clone();changed.saved_shots[0]+=1;
        assert_ne!(committed(&ns,&nd,&nc,&changed).unwrap(),before);
        let mut context=nc.clone();let player=context.players.values_mut().next().unwrap();
        player.pressing_cache_known=!player.pressing_cache_known;
        assert_ne!(committed(&ns,&nd,&context,&step).unwrap(),before);
        context=nc.clone();let player=context.players.values_mut().next().unwrap();
        player.ability_state=Some(crate::roster::Value::Number(123.));
        assert_ne!(committed(&ns,&nd,&context,&step).unwrap(),before);
    }
}
