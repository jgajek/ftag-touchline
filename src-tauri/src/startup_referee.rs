//! Exact global RNG step for field_action.setup_begin's referee appearance.
//! Native code requests generate_nation("england", "premier"), followed by
//! generate_look(nation), regardless of the clubs' countries or competition.
use crate::{draw_forecast::Generator,format::Result,roster::Value};
use serde::{Deserialize,Serialize};
use std::{collections::BTreeMap,sync::OnceLock};
#[derive(Deserialize)]
struct Definitions {england_nations:Vec<(f32,String)>,faces:BTreeMap<String,Vec<(String,f32)>>}
fn definitions()->&'static Definitions {
    static DATA:OnceLock<Definitions>=OnceLock::new();
    DATA.get_or_init(||serde_json::from_str(include_str!("../data/startup_referee.json")).unwrap())
}
#[derive(Clone,Default,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    /// Captured team_info.mod_list2 entries. Face-member presence affects
    /// nationality selection even when the member itself is empty or null.
    #[serde(default)] pub modifications:BTreeMap<String,Value>,
}
#[derive(Serialize)]
pub struct Replay {
    pub global:Generator,pub nation:String,pub region:String,pub look_number:u32,
    pub raw:Vec<u32>,pub nation_draws:usize,pub mod_face_draws:usize,pub default_face_draws:usize,
}
fn mod_face<'a>(input:&'a Input,nation:&str)->Option<&'a Value> {
    input.modifications.get(nation).filter(|v|v.truthy()).and_then(|v|v.member("face"))
}
fn weights(face:&Value)->Result<Vec<(String,f32)>> {
    match face {
        Value::Null=>Ok(vec![]),
        Value::Object(rows)|Value::Table(rows) if rows.len()<=4096=>rows.iter().map(|(k,v)| {
            let weight=v.number()?;
            if weight<0. {return Err("Negative native referee face weight".into());}
            Ok((k.clone(),weight))
        }).collect(),
        _=>Err("Invalid native referee face profile".into()),
    }
}
fn region(face:&[(String,f32)],global:&mut Generator,raw:&mut Vec<u32>)->Result<Option<String>> {
    let total=face.iter().fold(0f32,|sum,(_,weight)|sum+weight);
    if !total.is_finite() {return Err("Overflow in native referee face weights".into());}
    let mut roll=global.float(total,raw);
    for (name,weight) in face {
        if roll<=*weight {return Ok(Some(name.clone()));}
        roll-=weight;
    }
    Ok(None)
}
/// Return raw appearance components and the exact resulting global stream.
/// Rendering/version conversion of a face is outside this source callback.
pub fn replay(input:&Input,global:&Generator)->Result<Replay> {
    global.validate()?;let defs=definitions();let mut global=global.clone();let mut raw=vec![];
    let mut nation="england".to_string();let mut nation_draws=0;
    if mod_face(input,"england").is_none() {
        let total=defs.england_nations.iter().fold(0f32,|s,(w,_)|s+w);
        let roll=global.float(total,&mut raw);nation_draws=1;
        let mut sum=0f32;let mut chosen=None;
        for (weight,name) in &defs.england_nations {sum+=weight;if sum>=roll {chosen=Some(name);break;}}
        let chosen=chosen.ok_or("Native referee nationality did not select a row")?;
        if chosen!="*" {nation=chosen.clone();}
    }
    let mut selected=None;let mut mod_face_draws=0;let mut default_face_draws=0;
    if let Some(face)=mod_face(input,&nation) {
        selected=region(&weights(face)?,&mut global,&mut raw)?;mod_face_draws=1;
    }
    if selected.as_ref().is_none_or(|name|name.is_empty()) {
        let face=defs.faces.get(&nation).ok_or("Missing native referee face definition")?;
        selected=region(face,&mut global,&mut raw)?;default_face_draws=1;
    }
    let region=selected.filter(|name|!name.is_empty()).ok_or("Native referee face did not select a region")?;
    let look_number=1234+global.integer(1_000_000,&mut raw);
    Ok(Replay{global,nation,region,look_number,raw,nation_draws,mod_face_draws,default_face_draws})
}
#[cfg(test)]
mod tests {
    use super::*;
    fn face(value:Value)->Input {Input{modifications:BTreeMap::from([("england".into(),Value::Object(vec![("face".into(),value)]))])}}
    #[test]
    fn stock_referee_uses_three_global_words_without_mutating_the_input() {
        let g=Generator::from_native_seed(2);let r=replay(&Input::default(),&g).unwrap();
        assert_eq!(r.raw.len(),3);assert_eq!(r.global.index,3);assert_eq!(g.index,0);
        assert_eq!((r.nation_draws,r.mod_face_draws,r.default_face_draws),(1,0,1));
        assert!((1234..=1001233).contains(&r.look_number));
    }
    #[test]
    fn mod_face_presence_skips_nation_draw_and_zero_weights_still_draw() {
        let g=Generator::from_native_seed(2);
        let i=face(Value::Object(vec![("custom-face".into(),Value::Number(0.))]));
        let r=replay(&i,&g).unwrap();assert_eq!(r.nation,"england");assert_eq!(r.region,"custom-face");
        assert_eq!(r.raw.len(),2);assert_eq!((r.nation_draws,r.mod_face_draws,r.default_face_draws),(0,1,0));
    }
    #[test]
    fn empty_null_or_empty_named_mod_face_falls_back_after_its_draw() {
        let g=Generator::from_native_seed(2);
        for profile in [Value::Null,Value::Object(vec![]),Value::Object(vec![(String::new(),Value::Number(1.))])] {
            let r=replay(&face(profile),&g).unwrap();assert_eq!(r.nation,"england");
            assert_eq!(r.raw.len(),3);assert_eq!((r.nation_draws,r.mod_face_draws,r.default_face_draws),(0,1,1));
        }
    }
    #[test]
    fn unsupported_profiles_fail_without_advancing_the_caller() {
        let g=Generator::from_native_seed(2);assert!(replay(&face(Value::Number(1.)),&g).is_err());
        assert!(replay(&face(Value::Object(vec![("bad".into(),Value::Number(-1.))])),&g).is_err());assert_eq!(g.index,0);
    }
}
