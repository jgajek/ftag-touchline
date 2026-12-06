//! Conservative allocation evidence, including hypothetical nested review tails.
//! This never changes decisions, forecasts, random generators or scoring.
#[cfg(feature="possession-exit-review")]
mod enabled {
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

}
#[cfg(feature="possession-exit-review")]
pub(crate) use enabled::{Scope,record};
#[cfg(not(feature="possession-exit-review"))]
pub(crate) struct Scope;
#[cfg(not(feature="possession-exit-review"))]
impl Scope {pub(crate) fn enter()->Self {Self} pub(crate) fn seen(&self)->bool {false}}
#[cfg(not(feature="possession-exit-review"))]
pub(crate) fn record() {}
