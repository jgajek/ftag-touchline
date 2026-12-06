//! Small completed-outcome cache, enabled only during preparation advice.
use crate::{format::Result,simulation::{Rules,Opponent},simulation_search::Outcome};
use std::{cell::Cell,collections::VecDeque,sync::{Mutex,OnceLock}};
use sha2::{Digest,Sha256};
type Key=[u8;32];
thread_local! {
    static ACTIVE:Cell<bool>=const {Cell::new(false)};
    static HITS:Cell<usize>=const {Cell::new(0)};
}
pub(crate) struct Scope {active:bool,hits:usize}
impl Scope {
    pub fn enter()->Self {Self{active:ACTIVE.replace(true),hits:HITS.replace(0)}}
    pub fn hits(&self)->usize {hits()}
}
impl Drop for Scope {
    fn drop(&mut self) {ACTIVE.set(self.active);HITS.set(self.hits);}
}
pub(crate) fn enabled()->bool {ACTIVE.get()}
pub(crate) fn hits()->usize {HITS.get()}
pub(crate) fn key(state_digest:&[u8],rules:&Rules,collect_health:bool)->Result<Key> {
    let mut effective=rules.clone();
    if effective.opponent==Opponent::NativeAi {
        // These two fields are validated before lookup but never drive native
        // opponent decisions. Human tactics and all actual rules stay keyed.
        let defaults=Rules::default();
        effective.policies[1]=defaults.policies[1].clone();
        effective.objectives[1]=defaults.objectives[1];
    }
    Ok(Sha256::digest(serde_json::to_vec(&("preparation-energy-v1",state_digest,effective,collect_health)).map_err(|e|e.to_string())?).into())
}
#[derive(Default)]
struct Cache {entries:VecDeque<(Key,Outcome)>}
impl Cache {
    fn get(&mut self,key:&Key)->Option<Outcome> {
        let at=self.entries.iter().position(|(k,_)|k==key)?;
        let entry=self.entries.remove(at).unwrap();let result=entry.1.clone();self.entries.push_front(entry);Some(result)
    }
    fn insert(&mut self,key:Key,outcome:&Outcome) {
        if !outcome.complete || outcome.failure.is_some() || !outcome.utility.is_finite()
            || !outcome.benefits.iter().all(|v|v.is_finite()) {return;}
        self.entries.retain(|(k,_)|*k!=key);
        self.entries.push_front((key,outcome.clone()));self.entries.truncate(128);
    }
}
fn cache()->&'static Mutex<Cache> {
    static CACHE:OnceLock<Mutex<Cache>>=OnceLock::new();CACHE.get_or_init(||Mutex::new(Cache::default()))
}
pub(crate) fn get(key:&Key,weights:&crate::simulation::Objectives,scenario:usize)->Result<Option<Outcome>> {
    let out=cache().lock().map_err(|e|e.to_string())?.get(key).map(|mut o|{
        o.utility=o.metrics.utility(weights,o.benefits[0]);o.scenario=scenario;
        o.reused_scenario=None;o.elapsed_ms=0;
        // Historical replay cost keeps choice tie-breaks independent of cache
        // warmth. Actual avoided simulations are counted separately.
        HITS.set(HITS.get()+1);o
    });Ok(out)
}
pub(crate) fn insert(key:Key,outcome:&Outcome)->Result<()> {
    cache().lock().map_err(|e|e.to_string())?.insert(key,outcome);Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn outcome()->Outcome {
        let metrics=crate::simulation_metrics::TeamMetrics{positional_xp:188.,..Default::default()};
        Outcome{reserve_choice_opportunity:false,possession_exit_opportunity:false,manager_change_opportunity:false,late_chase_opportunity:false,late_lead_opportunity:false,late_rest_opportunity:false,rest_opportunity:false,opponent_corner_goal:false,setpiece_opportunity:false,injury_formation:None,reused_scenario:None,scenario:0,complete:true,stop:"Full time".into(),
            failure:None,score:[0.,0.],cup_result:None,utility:metrics.utility(&Default::default(),3.),
            benefits:metrics.benefits(3.),metrics,decisions:70,replays:5000,elapsed_ms:100}
    }
    #[test]
    fn key_covers_state_actual_rules_and_requested_evidence() {
        let r=Rules::default();let base=key(&[1;32],&r,false).unwrap();
        assert_ne!(base,key(&[2;32],&r,false).unwrap());
        assert_ne!(base,key(&[1;32],&r,true).unwrap());
        let mut variants=vec![];
        let mut v=r.clone();v.max_decisions-=1;variants.push(v);
        let mut v=r.clone();v.half_duration-=1.;variants.push(v);
        let mut v=r.clone();v.halftime_energy-=1.;variants.push(v);
        let mut v=r.clone();v.policies[0].priority=crate::turn_search::Priority::Win;variants.push(v);
        let mut v=r.clone();v.policies[0].setpiece_route_review=true;variants.push(v);
        let mut v=r.clone();v.policies[0].corner_route_review=true;variants.push(v);
        let mut v=r.clone();v.objectives[0].positional_xp=50.;variants.push(v);
        let mut v=r.clone();v.management[0]=crate::simulation_manager::Policy::Preserve;variants.push(v);
        let mut v=r.clone();v.halftime_motivation=Some(crate::manager_motivation::Kind::Yell);variants.push(v);
        for changed in variants {assert_ne!(base,key(&[1;32],&changed,false).unwrap());}
    }
    #[test]
    fn only_native_opponent_unused_preferences_are_neutralized() {
        let r=Rules::default();let base=key(&[1;32],&r,false).unwrap();
        let mut other=r.clone();other.policies[1].priority=crate::turn_search::Priority::Energy;
        other.objectives[1].energy=12.;assert_eq!(base,key(&[1;32],&other,false).unwrap());
        let mut diagnostic=r;diagnostic.opponent=Opponent::DiagnosticPlanner;other.opponent=Opponent::DiagnosticPlanner;
        assert_ne!(key(&[1;32],&diagnostic,false).unwrap(),key(&[1;32],&other,false).unwrap());
    }
    #[test]
    fn failed_incomplete_and_nonfinite_outcomes_are_not_cached() {
        let mut cache=Cache::default();let mut o=outcome();o.complete=false;cache.insert([1;32],&o);
        o.complete=true;o.failure=Some(crate::simulation_failure::Failure::classify("Unknown".into(),true,None));cache.insert([2;32],&o);
        o.failure=None;o.utility=f64::NAN;cache.insert([3;32],&o);
        o.utility=0.;o.benefits[1]=f64::INFINITY;cache.insert([4;32],&o);
        assert!(cache.entries.is_empty());
    }
    #[test]
    fn bounded_lru_promotes_hits_and_keeps_clones_isolated() {
        let mut cache=Cache::default();let o=outcome();
        for i in 0..128 {cache.insert([i;32],&o);}
        let mut hit=cache.get(&[0;32]).unwrap();hit.metrics.positional_xp=0.;
        cache.insert([128;32],&o);assert_eq!(cache.entries.len(),128);
        assert!(cache.get(&[1;32]).is_none());assert_eq!(cache.get(&[0;32]).unwrap().metrics.positional_xp,188.);
        cache.insert([0;32],&o);assert_eq!(cache.entries.len(),128);
    }
    #[test]
    fn scoped_reuse_rescores_without_changing_tactics_cost_or_parent_counters() {
        assert!(!enabled());let outer=Scope::enter();assert!(enabled());
        let key=[254;32];let original=outcome();insert(key,&original).unwrap();
        let w=crate::simulation::Objectives{positional_xp:50.,..Default::default()};
        let found=get(&key,&w,3).unwrap().unwrap();assert_eq!(outer.hits(),1);
        assert_eq!(found.utility,original.metrics.utility(&w,3.));
        assert_eq!(found.replays,original.replays);assert_eq!(found.scenario,3);assert_eq!(found.elapsed_ms,0);
        {let inner=Scope::enter();assert_eq!(inner.hits(),0);get(&key,&w,0).unwrap();assert_eq!(inner.hits(),1);}
        assert_eq!(outer.hits(),1);drop(outer);assert!(!enabled());assert_eq!(hits(),0);
        assert_eq!(original.metrics.positional_xp,188.);
    }
}
