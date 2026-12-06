//! Source guard for SetNetworkHandler before setup_rgen. NetDirectMode's
//! base clear is plain state writes. The known peer's inactive reset branch
//! also avoids script/Steam callbacks. Other peer paths and last-reference
//! script teardown remain outside the certified RNG-free route.
use crate::format::Result;
use serde::{Deserialize,Serialize};
/// Only the native peer vtable at RVA 580b48 has this captured layout.
/// Unknown vtables remain None even when peers_present is true.
#[derive(Clone,Debug,PartialEq,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Peer {
    pub flags:u32,pub task_count:usize,pub entry_count:usize,
    pub lobby_present:bool,pub script_handles:[bool;2],
}
impl Peer {
    pub fn inactive_reset(&self)->bool {
        self.flags==0 && self.task_count==0 && self.entry_count==0
            && !self.lobby_present && self.script_handles==[false,false]
    }
}
#[derive(Clone,Debug,PartialEq,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Captured {
    pub direct_mode_vtable:bool,pub peers_present:[bool;2],
    pub old_handler_references:Option<i32>,
    #[serde(default)] pub peers:[Option<Peer>;2],
}
impl Captured {
    pub fn validate(&self)->Result<()> {
        if self.old_handler_references.is_some_and(|n|n<=0 || n>1_000_000_000) {
            return Err("Invalid captured network-handler reference count".into());
        }
        for side in 0..2 {
            if let Some(peer)=&self.peers[side] {
                if !self.peers_present[side] || peer.task_count>4096 || peer.entry_count>4096 {
                    return Err("Invalid captured startup network peer".into());
                }
            }
        }
        Ok(())
    }
    pub fn registration_without_teardown(&self)->Result<bool> {
        self.validate()?;
        Ok(self.direct_mode_vtable && (0..2).all(|side|!self.peers_present[side]
                || self.peers[side].as_ref().is_some_and(Peer::inactive_reset))
            && self.old_handler_references.is_none_or(|n|n>1))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_base_clear_without_peer_or_script_teardown_is_certified() {
        for direct_mode_vtable in [false,true] {for peers_present in [[false,false],[true,false],[false,true],[true,true]] {
            for refs in [None,Some(1),Some(2),Some(100)] {
                let state=Captured{direct_mode_vtable,peers_present,old_handler_references:refs,peers:[None,None]};
                assert_eq!(state.registration_without_teardown().unwrap(),direct_mode_vtable && peers_present==[false,false] && refs!=Some(1));
            }
        }}
        for n in [-1,0,1_000_000_001] {assert!(Captured{direct_mode_vtable:true,peers_present:[false,false],old_handler_references:Some(n),peers:[None,None]}.validate().is_err());}
    }
    #[test]
    fn known_inactive_peers_pass_but_each_callback_source_keeps_the_boundary() {
        let idle=Peer{flags:0,task_count:0,entry_count:0,lobby_present:false,script_handles:[false,false]};
        for side in 0..2 {
            let mut base=Captured{direct_mode_vtable:true,peers_present:[false,false],old_handler_references:None,peers:[None,None]};
            base.peers_present[side]=true;base.peers[side]=Some(idle.clone());assert!(base.registration_without_teardown().unwrap());
            for mutation in 0..6 {
                let mut changed=base.clone();let p=changed.peers[side].as_mut().unwrap();
                match mutation {0=>p.flags=1,1=>p.task_count=1,2=>p.entry_count=1,3=>p.lobby_present=true,
                    4=>p.script_handles[0]=true,_=>p.script_handles[1]=true}
                assert!(!changed.registration_without_teardown().unwrap());
            }
            base.peers_present[side]=false;assert!(base.validate().is_err());
        }
        let both=Captured{direct_mode_vtable:true,peers_present:[true,true],old_handler_references:Some(2),peers:[Some(idle.clone()),Some(idle)]};
        assert!(both.registration_without_teardown().unwrap());
        let legacy:Captured=serde_json::from_str(r#"{"direct_mode_vtable":true,"peers_present":[true,false],"old_handler_references":null}"#).unwrap();
        assert!(!legacy.registration_without_teardown().unwrap());
    }
}
