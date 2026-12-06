//! Bounded process-local reuse of completed evaluations for an exact kickoff.
use super::{Advice,State,simulation,simulation_search};
use crate::format::Result;
use std::collections::{BTreeSet,VecDeque};
use sha2::{Digest,Sha256};
pub(super) type Base=(simulation_search::Search,usize,Option<crate::preparation_specialist::Trial>,Option<crate::preparation_assignment::Trial>,Option<crate::preparation_setpiece::Trial>,Option<crate::preparation_corner::Trial>,Option<crate::preparation_rest::Trial>);
#[derive(Default)]
pub(super) struct Memory {
    pub advice:VecDeque<([u8;32],u64,Advice)>,
    pub revision:u64,
    bases:VecDeque<([u8;32],Base)>,
    pools:VecDeque<([u8;32],Vec<simulation_search::Evaluation>)>,
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::turn_search::Priority;
    fn evaluation(priority:Priority,xp:f64)->simulation_search::Evaluation {
        let weights=super::super::scoring_objectives(Priority::Balanced);
        let mut e=super::super::tests::review_evaluation(3.,[1.,0.],0.,100,&weights);
        e.strategy.policy.priority=priority;
        let o=&mut e.outcomes[0];o.metrics.positional_xp=xp;
        o.benefits=o.metrics.benefits(3.);o.utility=o.metrics.utility(&weights,3.);
        e.worst_utility=Some(o.utility);e.mean_utility=Some(o.utility);e.worst_benefits=Some(o.benefits);e
    }
    #[test]
    fn reuse_rescores_raw_metrics_and_preserves_original_evaluation() {
        let mut memory=Memory::default();let balanced=simulation::Objectives::default();
        let mut original=vec![evaluation(Priority::Balanced,188.)];
        let before=serde_json::to_value(&original).unwrap();
        assert_eq!(memory.retain([1;32],&mut original,&balanced).unwrap(),0);
        let mut current=vec![evaluation(Priority::PositionalXp,145.)];
        let xp=super::super::scoring_objectives(Priority::PositionalXp);
        let value=current[0].outcomes[0].metrics.utility(&xp,3.);
        current[0].outcomes[0].utility=value;current[0].worst_utility=Some(value);current[0].mean_utility=Some(value);
        assert_eq!(memory.retain([1;32],&mut current,&xp).unwrap(),1);
        assert_eq!(simulation_search::ranked(&current)[0],1);
        assert_eq!(current[1].outcomes[0].utility,current[1].outcomes[0].metrics.utility(&xp,3.));
        assert_eq!(current[1].outcomes[0].replays,100);
        assert_eq!(serde_json::to_value(&original).unwrap(),before);
        assert_eq!(current[1].strategy.policy.priority,Priority::Balanced);
    }
    #[test]
    fn failures_partial_and_nonfinite_results_never_enter_the_pool() {
        let mut memory=Memory::default();let weights=simulation::Objectives::default();
        let mut invalid=evaluation(Priority::Balanced,188.);invalid.invalid=Some("Illegal".into());
        let mut partial=invalid.clone();partial.invalid=None;partial.complete=false;
        let mut failed=evaluation(Priority::Energy,0.);
        failed.outcomes[0].failure=Some(crate::simulation_failure::Failure::classify("unknown".into(),true,None));
        let mut nonfinite=evaluation(Priority::Win,0.);nonfinite.outcomes[0].utility=f64::NAN;
        let mut values=vec![invalid,partial,failed,nonfinite];
        memory.retain([1;32],&mut values,&weights).unwrap();
        let mut next=vec![evaluation(Priority::PositionalXp,145.)];
        assert_eq!(memory.retain([1;32],&mut next,&weights).unwrap(),0);
        assert_eq!(memory.pools[0].1.len(),1);
    }
    #[test]
    fn labels_do_not_duplicate_candidates_but_tactical_objectives_do() {
        let mut memory=Memory::default();let w=simulation::Objectives::default();
        let mut values=vec![evaluation(Priority::Balanced,188.)];memory.retain([1;32],&mut values,&w).unwrap();
        let revision=memory.revision;values[0].strategy.label="Different provenance".into();
        assert_eq!(memory.retain([1;32],&mut values,&w).unwrap(),0);assert_eq!(memory.revision,revision);
        values[0].strategy.objectives.energy=12.;
        assert_eq!(memory.retain([1;32],&mut values,&w).unwrap(),1);
    }
    #[test]
    fn full_state_key_changes_with_rng_opponent_geometry_manager_and_cup() {
        let fixture:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/late-first-decision.json")).unwrap();
        let state:State=serde_json::from_value(fixture["state"].clone()).unwrap();
        let key=state_key(&state).unwrap();let mut variants=vec![];
        let mut s=state.clone();s.draw_snapshot.generator.words[0]^=1;variants.push(s);
        let mut s=state.clone();s.contact_context.campaign_generator.index+=1;variants.push(s);
        let mut s=state.clone();s.scene.players[0].x+=1;variants.push(s);
        let mut s=state.clone();s.contact_context.players.values_mut().next().unwrap().energy-=1.;variants.push(s);
        let mut s=state.clone();s.sides.reverse();variants.push(s);
        let mut s=state.clone();s.zero_time_passes+=1;variants.push(s);
        let mut s=state.clone();assert!(s.manager_motivation.take().is_some());variants.push(s);
        let mut s=state.clone();assert!(s.cup.take().is_some());variants.push(s);
        let mut s=state.clone();assert!(s.native_ai_snapshot.take().is_some());variants.push(s);
        for changed in variants {assert_ne!(state_key(&changed).unwrap(),key);}
        assert_eq!(state_key(&state.clone()).unwrap(),key);
    }
    #[test]
    fn different_states_do_not_share_candidates_and_memory_is_bounded() {
        let mut memory=Memory::default();let w=simulation::Objectives::default();
        for key in 0..3 {
            let mut values=vec![evaluation(Priority::Balanced,188.)];
            assert_eq!(memory.retain([key;32],&mut values,&w).unwrap(),0);
        }
        assert_eq!(memory.pools.len(),2);
        let mut many:Vec<_>=(1..=50).map(|budget|{let mut e=evaluation(Priority::Balanced,188.);e.strategy.policy.replay_budget=budget;e}).collect();
        memory.retain([4;32],&mut many,&w).unwrap();assert_eq!(memory.pools[0].1.len(),32);
    }
}
pub(super) fn state_key(state:&State)->Result<[u8;32]> {
    // Preparation owns fixed match rules. Completed outcomes can be rescored;
    // tactical objectives and choices remain part of each retained Strategy.
    Ok(Sha256::digest(serde_json::to_vec(state).map_err(|e|e.to_string())?).into())
}
fn reusable(e:&simulation_search::Evaluation)->bool {
    e.complete && e.invalid.is_none() && e.outcomes.len()==1
        && e.outcomes[0].complete && e.outcomes[0].failure.is_none()
        && e.outcomes[0].benefits.iter().all(|v|v.is_finite())
        && e.outcomes[0].utility.is_finite()
}
impl Memory {
    pub fn base(&mut self,key:&[u8;32])->Option<Base> {
        let at=self.bases.iter().position(|(k,_)|k==key)?;
        let entry=self.bases.remove(at).unwrap();let value=entry.1.clone();self.bases.push_front(entry);Some(value)
    }
    pub fn store_base(&mut self,key:[u8;32],value:Base) {
        self.bases.retain(|(k,_)|*k!=key);self.bases.push_front((key,value));self.bases.truncate(4);
    }
    pub fn retain(&mut self,key:[u8;32],evaluations:&mut Vec<simulation_search::Evaluation>,weights:&simulation::Objectives)->Result<usize> {
        let mut pool=self.pools.iter().position(|(k,_)|*k==key)
            .and_then(|at|self.pools.remove(at)).map(|(_,pool)|pool).unwrap_or_default();
        let mut known:BTreeSet<_>=pool.iter().map(|e|simulation_search::key(&e.strategy)).collect::<Result<_>>()?;
        for e in evaluations.iter().filter(|e|reusable(e)) {
            if known.insert(simulation_search::key(&e.strategy)?) {
                pool.push(e.clone());self.revision+=1;
            }
        }
        // Keep a bounded recent portfolio, never full simulated State futures.
        if pool.len()>32 {pool.drain(..pool.len()-32);}
        let mut current:BTreeSet<_>=evaluations.iter().map(|e|simulation_search::key(&e.strategy)).collect::<Result<_>>()?;
        let before=evaluations.len();
        for e in &pool {
            if !current.insert(simulation_search::key(&e.strategy)?) {continue;}
            let mut retained=e.clone();let outcome=&mut retained.outcomes[0];
            outcome.utility=outcome.metrics.utility(weights,outcome.benefits[0]);
            // Original replay work remains available for stable tie-breaking.
            outcome.elapsed_ms=0;
            retained.worst_utility=Some(outcome.utility);retained.mean_utility=Some(outcome.utility);
            retained.worst_benefits=Some(outcome.benefits);
            evaluations.push(retained);
        }
        self.pools.push_front((key,pool));self.pools.truncate(2);
        Ok(evaluations.len()-before)
    }
}
