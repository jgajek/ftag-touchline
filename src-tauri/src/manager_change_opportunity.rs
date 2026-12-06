//! Conservative allocation evidence, including hypothetical nested review tails.
//! This never changes decisions, forecasts, random generators or scoring.
use std::{cell::RefCell,marker::PhantomData,rc::Rc};
thread_local! {static SCOPES:RefCell<Vec<bool>>=const{RefCell::new(Vec::new())};}
pub(crate) struct Scope {depth:usize,_thread:PhantomData<Rc<()>>}
impl Scope {
    pub(crate) fn enter()->Self {
        let depth=SCOPES.with(|s|{let mut s=s.borrow_mut();let depth=s.len();s.push(false);depth});
        Self{depth,_thread:PhantomData}
    }
    pub(crate) fn seen(&self)->bool {SCOPES.with(|s|s.borrow()[self.depth])}
}
impl Drop for Scope {
    fn drop(&mut self) {SCOPES.with(|s|{let mut s=s.borrow_mut();debug_assert_eq!(s.len(),self.depth+1);s.truncate(self.depth);});}
}
/// Mark every enclosing evaluation. A hypothetical tail can change which
/// intervention is selected even if the actual local first choices agree.
pub(crate) fn record() {SCOPES.with(|s|s.borrow_mut().fill(true));}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simulation_retains_disagreement_privately_without_changing_the_move_budget() {
        let s:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/simulated-immediate-substitution-chain.json")).unwrap();
        let mut rules=crate::simulation::Rules{max_decisions:1,..Default::default()};
        rules.policies[0]=crate::turn_search::Options{beam_width:2,max_actions:3,replay_budget:72,results:1,..Default::default()};
        let report=crate::simulation::run(&s,&rules).unwrap();
        assert!(report.manager_change_opportunity);assert!(report.replays<=72);
        assert!(serde_json::to_value(report).unwrap().get("manager_change_opportunity").is_none());
    }
    #[test]
    fn nested_evidence_reaches_the_parent_and_does_not_leak_to_the_next_match() {
        let outer=Scope::enter();assert!(!outer.seen());
        {let inner=Scope::enter();record();assert!(inner.seen());}
        assert!(outer.seen());drop(outer);
        let next=Scope::enter();assert!(!next.seen());
    }
    #[test]
    fn evidence_is_thread_local_and_unwinds_on_errors() {
        let parent=Scope::enter();
        std::thread::spawn(||{let scope=Scope::enter();record();assert!(scope.seen());}).join().unwrap();
        assert!(!parent.seen());
        let result=(||->Result<(),()>{let _child=Scope::enter();record();Err(())})();
        assert!(result.is_err() && parent.seen());drop(parent);
        assert!(!Scope::enter().seen());
    }
}
