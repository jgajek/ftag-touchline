//! Native checkSlice (1401B8020 -> 14018E2A0) scheduling transition.
//! The builtin itself consumes no RNG. Yielding may allow other work to run;
//! callers must stop there rather than assume the global stream is unchanged.
use crate::format::Result;
use serde::{Deserialize,Serialize};
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub disabled:bool,pub accumulated:i32,pub nesting:i32,
    pub deadline:f32,
    /// Exact native timer result at this callback, not elapsed wall time since
    /// the planning capture. Needed only when the instruction threshold trips.
    pub elapsed:Option<f64>,
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {pub instructions:i32,pub budget:Option<Budget>}
#[derive(Clone,Copy,Debug,PartialEq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Outcome {Continue,TimerRequired,YieldRequired}
#[derive(Clone,Debug,PartialEq,Serialize)]
pub struct Replay {pub after:Input,pub outcome:Outcome}
pub fn replay(input:&Input)->Result<Replay> {
    let mut after=input.clone();
    let Some(budget)=after.budget.as_mut() else{return Ok(Replay{after,outcome:Outcome::Continue});};
    if budget.disabled {return Ok(Replay{after,outcome:Outcome::Continue});}
    if !budget.deadline.is_finite() || budget.elapsed.is_some_and(|v|!v.is_finite()) {
        return Err("Non-finite native slice timer state is unsupported".into());
    }
    // Native add is a 32-bit machine operation; preserve signed overflow.
    budget.accumulated=budget.accumulated.wrapping_add(after.instructions);after.instructions=0;
    if budget.nesting!=0 {return Ok(Replay{after,outcome:Outcome::YieldRequired});}
    if budget.accumulated<=1024 {return Ok(Replay{after,outcome:Outcome::Continue});}
    budget.accumulated=0;
    let Some(elapsed)=budget.elapsed else{return Ok(Replay{after,outcome:Outcome::TimerRequired});};
    let outcome=if elapsed>=budget.deadline as f64 {budget.nesting=budget.nesting.wrapping_add(1);Outcome::YieldRequired}
        else{Outcome::Continue};
    Ok(Replay{after,outcome})
}
#[cfg(test)]
mod tests {
    use super::*;
    fn state(accumulated:i32,instructions:i32,nesting:i32,elapsed:Option<f64>)->Input {
        Input{instructions,budget:Some(Budget{disabled:false,accumulated,nesting,deadline:0.5,elapsed})}
    }
    #[test]
    fn absent_and_disabled_budget_leave_instruction_counters_untouched() {
        let absent=Input{instructions:2048,budget:None};assert_eq!(replay(&absent).unwrap().after,absent);
        let mut disabled=state(999,2048,1,None);disabled.budget.as_mut().unwrap().disabled=true;
        let out=replay(&disabled).unwrap();assert_eq!(out.outcome,Outcome::Continue);assert_eq!(out.after,disabled);
    }
    #[test]
    fn strict_threshold_and_timer_comparison_preserve_native_counters() {
        let below=state(1023,1,0,None);let out=replay(&below).unwrap();assert_eq!(out.outcome,Outcome::Continue);
        assert_eq!(out.after.budget.unwrap().accumulated,1024);
        let unknown=state(1024,1,0,None);let out=replay(&unknown).unwrap();assert_eq!(out.outcome,Outcome::TimerRequired);
        assert_eq!(out.after.instructions,0);assert_eq!(out.after.budget.unwrap().accumulated,0);
        for (elapsed,expected) in [(0.499999,Outcome::Continue),(0.5,Outcome::YieldRequired),(1.,Outcome::YieldRequired)] {
            let input=state(1024,1,0,Some(elapsed));let original=input.clone();let out=replay(&input).unwrap();
            assert_eq!(input,original);assert_eq!(out.outcome,expected);assert_eq!(out.after.instructions,0);
            let budget=out.after.budget.unwrap();assert_eq!(budget.accumulated,0);assert_eq!(budget.nesting,i32::from(expected==Outcome::YieldRequired));
        }
    }
    #[test]
    fn nesting_yields_without_reading_timer_and_addition_wraps_as_i32() {
        for nesting in [-1,1,2] {
            let out=replay(&state(1000,100,nesting,None)).unwrap();assert_eq!(out.outcome,Outcome::YieldRequired);
            let b=out.after.budget.unwrap();assert_eq!(b.accumulated,1100);assert_eq!(b.nesting,nesting);
        }
        let out=replay(&state(i32::MAX,1,0,None)).unwrap();assert_eq!(out.outcome,Outcome::Continue);
        assert_eq!(out.after.budget.unwrap().accumulated,i32::MIN);
    }
}
