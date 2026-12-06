//! Script UI banner preparation's RNG-consuming sequence initialization.
//! Rendering, SDK callbacks and elapsed-time animation updates are separate.
use crate::{draw_forecast::Generator,format::Result};
use serde::{Deserialize,Serialize};
#[derive(Clone,Default,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    #[serde(default)] pub download_mod:bool,
    #[serde(default)] pub language:String,
    pub war_banners:Option<bool>,
}
#[derive(Serialize)]
pub struct Replay {
    pub global:Generator,pub raw:Vec<u32>,pub banner_index_a:Vec<u8>,pub banner_index_b:Vec<u8>,
    pub war_banner_index_a:Vec<i8>,pub war_banner_index_b:Vec<i8>,pub w0:u32,pub war_mode:bool,
}
/// ui.tactic.banner.prepare_stadium constructs two six-element sequences,
/// two seven-element sequences, then intRnd(2). All 27 draws occur before
/// language/settings can disable war banners or animation can be disabled.
pub fn replay(input:&Input,global:&Generator)->Result<Replay> {
    global.validate()?;let mut global=global.clone();let mut raw=vec![];
    let list=if input.download_mod {[0,1,2,3,4,6]}else{[0,1,2,3,4,5]};
    let banner_index_a=global.random_sequence(&list,&mut raw);
    let banner_index_b=global.random_sequence(&list,&mut raw);
    let mut war_banner_index_a=global.random_sequence(&[0i8,1,2,3,4,5,6],&mut raw);
    let mut war_banner_index_b=global.random_sequence(&[0i8,1,2,3,4,5,6],&mut raw);
    let w0=global.integer(2,&mut raw);
    for i in 0..7 {
        if i%2==w0 as usize {war_banner_index_a[i]=-1;}else{war_banner_index_b[i]=-1;}
    }
    let war_mode=input.language=="ru" && input.war_banners!=Some(false);
    Ok(Replay{global,raw,banner_index_a,banner_index_b,war_banner_index_a,war_banner_index_b,w0,war_mode})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_banners_still_consume_all_twenty_seven_draws() {
        let g=Generator::from_native_seed(2);let enabled=replay(&Input{language:"ru".into(),..Default::default()},&g).unwrap();
        let disabled=replay(&Input{language:"ru".into(),war_banners:Some(false),..Default::default()},&g).unwrap();
        assert!(enabled.war_mode);assert!(!disabled.war_mode);assert_eq!(enabled.raw.len(),27);
        assert_eq!(enabled.global,disabled.global);assert_eq!(enabled.raw,disabled.raw);assert_eq!(g.index,0);
    }
    #[test]
    fn download_mod_changes_sequence_contents_without_changing_roll_count() {
        let g=Generator::from_native_seed(2);let a=replay(&Input::default(),&g).unwrap();
        let b=replay(&Input{download_mod:true,..Default::default()},&g).unwrap();
        assert_eq!(a.global,b.global);assert_eq!(a.raw,b.raw);assert!(a.banner_index_a.contains(&5));
        assert!(!b.banner_index_a.contains(&5));assert!(b.banner_index_a.contains(&6));
        for i in 0..7 {assert_eq!(b.war_banner_index_a[i]==-1,i%2==b.w0 as usize);assert_eq!(b.war_banner_index_b[i]==-1,i%2!=b.w0 as usize);}
    }
    #[test]
    fn rounded_equal_random_keys_keep_original_order_across_twists() {
        let g=Generator{seed:1,index:0,cursor:620,words:vec![0;624]};let r=replay(&Input::default(),&g).unwrap();
        assert_eq!(r.banner_index_a,[0,1,2,3,4,5]);assert_eq!(r.banner_index_b,[0,1,2,3,4,5]);
        assert_eq!(r.w0,0);assert_eq!(r.global.index,27);assert_eq!(r.global.cursor,23);assert!(r.raw.iter().all(|w|*w==0));
    }
}
