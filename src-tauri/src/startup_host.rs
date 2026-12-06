//! Main-loop host-command gate, not a model of commands' arbitrary callbacks.
//! Native polls status 3 for completion and 4 for discard; every other value
//! remains queued. Even a finished command stays unsafe until its callback is
//! processed and it leaves the main-thread queue.
use crate::format::Result;
use serde::{Deserialize,Serialize};
#[derive(Clone,Debug,PartialEq,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Captured {pub storage:Vec<u32>,pub other:Vec<u32>}
#[derive(Clone,Copy,Debug,PartialEq,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Poll {Wait,Complete,Discard}
pub fn poll(status:u32)->Poll {match status {3=>Poll::Complete,4=>Poll::Discard,_=>Poll::Wait}}
/// sub_140190610's flag transition only. A ready call frame resumes later;
/// this helper never executes its next instruction or consumes random words.
pub fn resume_flags(flags:u32)->Option<u32> {
    if flags&1!=0 || flags&4==0 {None}else{Some(flags&!4)}
}
impl Captured {
    pub fn validate(&self)->Result<()> {
        if self.storage.len()>4096 || self.other.len()>4096 {return Err("Startup host-command queues exceed capture bounds".into());}
        Ok(())
    }
    pub fn require_idle(&self)->Result<()> {
        self.validate()?;
        if !self.storage.is_empty() || !self.other.is_empty() {
            return Err("Host callbacks are still pending; refresh planning after they finish before predicting startup".into());
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finished_and_discarded_commands_still_require_main_thread_cleanup() {
        assert!(Captured{storage:vec![],other:vec![]}.require_idle().is_ok());
        for status in [0,1,2,3,4,5,u32::MAX] {
            assert_eq!(poll(status),if status==3 {Poll::Complete}else if status==4 {Poll::Discard}else{Poll::Wait});
            for storage in [true,false] {
                let state=Captured{storage:if storage {vec![status]}else{vec![]},other:if storage {vec![]}else{vec![status]}};
                assert!(state.require_idle().is_err());
            }
        }
    }
    #[test]
    fn completion_clears_only_pending_bit_and_never_revives_finished_threads() {
        for flags in (0..512).chain([u32::MAX,u32::MAX-1]) {
            match resume_flags(flags) {
                Some(after)=>{assert_eq!(flags&1,0);assert_ne!(flags&4,0);assert_eq!(after,flags^4);}
                None=>assert!(flags&1!=0 || flags&4==0),
            }
        }
        assert!(Captured{storage:vec![3;4097],other:vec![]}.validate().is_err());
    }
}
