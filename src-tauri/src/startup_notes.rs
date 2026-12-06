//! Predicate for the no-message teamRepairs2_msg path. Existing-player
//! replacements leave stat.trauma/card empty. resumeNewbieEndEvents(1,2)
//! calls addMessage only for nonempty accumulated trauma/card collections.
//! addMessage.testEndAsync can execute deferred scripts; never skip that path.
use crate::format::Result;
use serde::{Deserialize,Serialize};
#[derive(Clone,Debug,PartialEq,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Captured {
    pub is_single:bool,
    /// analysis.singleData.footballers.newbies.endUp.trauma/card lengths.
    pub pending_trauma:usize,pub pending_card:usize,
}
impl Captured {
    pub fn validate(&self)->Result<()> {
        if self.pending_trauma>4096 || self.pending_card>4096
            || !self.is_single && (self.pending_trauma!=0 || self.pending_card!=0) {
            return Err("Invalid captured startup repair notifications".into());
        }
        Ok(())
    }
    /// Valid only after a COMPLETE existing-player repair: no new entries
    /// were appended by a fixupFootballer callback.
    pub fn existing_repairs_without_messages(&self)->Result<bool> {
        self.validate()?;Ok(!self.is_single || self.pending_trauma==0 && self.pending_card==0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn either_pending_list_keeps_the_deferred_script_boundary() {
        for trauma in [0,1,2,4096] {for card in [0,1,2,4096] {
            let n=Captured{is_single:true,pending_trauma:trauma,pending_card:card};
            assert_eq!(n.existing_repairs_without_messages().unwrap(),trauma==0 && card==0);
        }}
        assert!(Captured{is_single:false,pending_trauma:0,pending_card:0}.existing_repairs_without_messages().unwrap());
        assert!(Captured{is_single:false,pending_trauma:1,pending_card:0}.validate().is_err());
        assert!(Captured{is_single:true,pending_trauma:4097,pending_card:0}.validate().is_err());
    }
}
