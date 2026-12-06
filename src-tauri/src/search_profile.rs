//! Opt-in diagnostic timings. Compiled out of normal advisor builds.
use std::{cell::RefCell,collections::BTreeMap,time::Instant};
use serde::Serialize;
#[derive(Default,Serialize)]
pub struct Sample {calls:u64,nanoseconds:u128}
thread_local! {static SAMPLES:RefCell<BTreeMap<&'static str,Sample>>=RefCell::new(BTreeMap::new());}
pub struct Scope {label:&'static str,start:Instant}
pub fn scope(label:&'static str)->Scope {Scope {label,start:Instant::now()}}
impl Scope {
    fn record(&self) {
        let elapsed=self.start.elapsed().as_nanos();
        SAMPLES.with(|samples|{let mut samples=samples.borrow_mut();let s=samples.entry(self.label).or_default();s.calls+=1;s.nanoseconds+=elapsed;});
    }
    pub fn next(&mut self,label:&'static str){self.record();self.label=label;self.start=Instant::now();}
}
impl Drop for Scope {
    fn drop(&mut self) {
        self.record();
    }
}
pub fn reset(){SAMPLES.with(|s|s.borrow_mut().clear());}
/// Phase totals are inclusive: simulation_human includes the search phases.
pub fn snapshot()->serde_json::Value {SAMPLES.with(|s|serde_json::to_value(&*s.borrow()).unwrap())}
