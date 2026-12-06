//! Bounded, request-local reuse of an opening before late human policy changes.
//! The completed-outcome cache and ranking retain their original logical costs.
use crate::{format::Result,simulation::{Rules,State,RolloutPrefix}};
use serde::Serialize;
use sha2::{Digest,Sha256};
use std::cell::RefCell;
type Key=[u8;32];
#[derive(Clone,Copy,Default,Serialize)]
pub struct Statistics {
    pub hits:usize,
    pub avoided_forecasts:usize,
    pub worked_forecasts:usize,
    pub reported_forecasts:usize,
    pub raw_matches:usize,
}
#[derive(Default)]
struct Cache {entry:Option<(Key,RolloutPrefix)>,statistics:Statistics}
thread_local! {
    static CURRENT:RefCell<Option<Cache>>=const {RefCell::new(None)};
    static LAST:RefCell<Statistics>=RefCell::new(Statistics::default());
}
pub(crate) struct Scope(Option<Cache>);
impl Scope {
    pub(crate) fn enter()->Self {Self(CURRENT.with(|c|c.replace(Some(Cache::default()))))}
}
impl Drop for Scope {
    fn drop(&mut self) {
        let completed=CURRENT.with(|c|c.replace(self.0.take()));
        if let Some(completed)=completed {LAST.with(|s|*s.borrow_mut()=completed.statistics);}
    }
}
/// Read-only research telemetry from the last completed preparation request.
pub fn statistics()->Statistics {LAST.with(|s|*s.borrow())}
pub(crate) fn key(initial:&State,rules:&Rules)->Result<Option<Key>> {
    if !crate::simulation_reuse::enabled() || !CURRENT.with(|c|c.borrow().is_some())
        || cfg!(feature="setpiece-no-change-inspection") || cfg!(feature="crossing-audit")
        || rules.opponent!=crate::simulation::Opponent::NativeAi || initial.cup.is_some()
        || initial.contact_context.game.duration!=0.
        || !initial.contact_context.turn_state.as_ref().is_some_and(|t|t.period==1 && !t.terminated) {
        return Ok(None);
    }
    let mut effective=rules.clone();
    // Options::effective is evaluated once at each real decision root. The
    // ordinary beam/reply/restart searches do not recursively reapply these
    // rules to hypothetical future clocks. Never discard an earlier rule.
    if effective.policies[0].conditional_search.is_some_and(|r|r.after_minute>=60) {
        effective.policies[0].conditional_search=None;
    }
    if effective.policies[0].score_tactics.is_some_and(|r|r.after_minute>=60) {
        effective.policies[0].score_tactics=None;
    }
    let initial=crate::match_checkpoint::state_digest(initial)?;
    let bytes=serde_json::to_vec(&("preparation-pre60-v1",initial,effective)).map_err(|e|e.to_string())?;
    Ok(Some(Sha256::digest(bytes).into()))
}
pub(crate) fn get(key:&Key,rules:&Rules)->Option<RolloutPrefix> {
    // Ordinary candidates can provide an opening; only a late-rule trial
    // consumes it. Do not silently optimize unrelated simulation callers.
    if !rules.policies[0].conditional_search.is_some_and(|r|r.after_minute>=60)
        && !rules.policies[0].score_tactics.is_some_and(|r|r.after_minute>=60) {return None;}
    CURRENT.with(|c|{
        let mut c=c.borrow_mut();let c=c.as_mut()?;
        let (stored,prefix)=c.entry.as_ref()?;
        if stored!=key {return None;}
        let prefix=prefix.clone();c.statistics.hits+=1;
        c.statistics.avoided_forecasts+=prefix.replays;
        Some(prefix)
    })
}
pub(crate) fn insert(key:Key,prefix:RolloutPrefix) {
    CURRENT.with(|c|if let Some(c)=c.borrow_mut().as_mut(){c.entry=Some((key,prefix));});
}
pub(crate) fn finished(reported:usize,avoided:usize) {
    CURRENT.with(|c|if let Some(c)=c.borrow_mut().as_mut(){
        c.statistics.raw_matches+=1;c.statistics.reported_forecasts+=reported;
        c.statistics.worked_forecasts+=reported-avoided;
    });
}

/// Offline fidelity proof: compare a fresh full target with actual cached
/// execution after its parent. Includes all non-serialized allocation flags
/// and private event/state fields; never feeds a score back to the advisor.
pub fn audit_pair(initial:&State,parent:&Rules,target:&Rules)->Result<serde_json::Value> {
    fn digest(report:&crate::simulation::Report)->Result<String> {
        let flags=[report.setpiece_opportunity,report.opponent_corner_goal,report.rest_opportunity,
            report.late_rest_opportunity,report.late_lead_opportunity,report.late_chase_opportunity,
            report.reserve_choice_opportunity,report.manager_change_opportunity,report.possession_exit_opportunity];
        let private=report.events.iter().map(|e|(&e.step.native_logic,e.step.saved_shots)).collect::<Vec<_>>();
        let bytes=serde_json::to_vec(&(report,crate::match_checkpoint::state_digest(&report.state)?,private,flags)).map_err(|e|e.to_string())?;
        Ok(format!("{:x}",Sha256::digest(bytes)))
    }
    // The control must run outside an advice/reuse scope.
    if crate::simulation_reuse::enabled() {return Err("Prefix audit requires an isolated caller".into());}
    let frozen=crate::match_checkpoint::state_digest(initial)?;
    let full=crate::simulation::run(initial,target)?;
    let _outcomes=crate::simulation_reuse::Scope::enter();let scope=Scope::enter();
    let source=crate::simulation::run(initial,parent)?;
    let resumed=crate::simulation::run(initial,target)?;
    let a=digest(&full)?;let b=digest(&resumed)?;
    let counters=CURRENT.with(|c|c.borrow().as_ref().unwrap().statistics);
    let result=serde_json::json!({"complete":full.complete && source.complete && resumed.complete,
        "full_digest":a,"resumed_digest":b,"all_report_private_flags_exact":a==b,
        "full_score":full.score,"resumed_score":resumed.score,"statistics":counters,
        "initial_unchanged":frozen==crate::match_checkpoint::state_digest(initial)?});
    drop(scope);Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{conditional_search::{ConditionalSearch,Condition},score_tactics::ScoreTactics,turn_search::Priority};
    #[test]
    fn only_future_human_rules_share_an_opening_with_exact_private_inputs() {
        let _outcomes=crate::simulation_reuse::Scope::enter();let _prefixes=Scope::enter();
        let initial:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let rules=Rules::default();
        let base=key(&initial,&rules).unwrap().unwrap();
        let mut late=rules.clone();late.policies[0].conditional_search=Some(ConditionalSearch{
            after_minute:60,when:Condition::NotAhead,beam_width:3,max_actions:5,replay_budget:128});
        late.policies[0].score_tactics=Some(ScoreTactics{after_minute:70,minimum_lead:1,priority:Priority::Energy});
        assert_eq!(Some(base),key(&initial,&late).unwrap());
        late.policies[0].conditional_search.as_mut().unwrap().after_minute=59;
        assert_ne!(Some(base),key(&initial,&late).unwrap());
        for variant in 0..6 {
            let mut r=rules.clone();let mut s=initial.clone();
            match variant {
                0=>r.max_decisions-=1,
                1=>r.management[0]=crate::simulation_manager::Policy::Preserve,
                2=>r.objectives[0].energy+=1.,
                3=>r.policies[0].replay_budget+=1,
                4=>{s.draw_snapshot.generator.next();},
                _=>{s.contact_context.campaign_generator.next();},
            }
            assert_ne!(Some(base),key(&s,&r).unwrap());
        }
        let mut mid=initial.clone();mid.contact_context.game.duration=1.;assert!(key(&mid,&rules).unwrap().is_none());
        let mut proxy=rules;proxy.opponent=crate::simulation::Opponent::DiagnosticPlanner;
        assert!(key(&initial,&proxy).unwrap().is_none());
    }
}
