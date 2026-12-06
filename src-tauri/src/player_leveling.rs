//! init_footballer.giveExperience/levelUp and the native weighted attribute roll.
//! Level volumes and private-seed-166 attribute plans come from the installed
//! definitions; only committed bonus points consume the global generator.
use crate::{draw_forecast::Generator,format::Result,roster::Value};
use serde::Deserialize;
use std::sync::OnceLock;
#[derive(Deserialize)]
struct Rules {
    max_level:usize,max_attribute:f32,points_per_level:usize,trained_points:Vec<f32>,
    volumes:Vec<Option<f32>>,plans:Vec<(String,[f32;4])>,priorities:Vec<(String,[usize;4])>,
}
fn rules()->&'static Rules {
    static RULES:OnceLock<Rules>=OnceLock::new();
    RULES.get_or_init(||serde_json::from_str(include_str!("../data/player-progression.json")).expect("Audited player progression"))
}
fn optional(v:&Value,key:&str)->Result<f32> {
    match v.member(key) {None|Some(Value::Null)=>Ok(0.),Some(v)=>v.number()}
}
fn parameters(man:&Value)->Result<[f32;4]> {
    let Value::Vector(values)=man.required("param")? else {return Err("Invalid leveling attributes".into());};
    values.as_slice().try_into().map_err(|_|"Expected four leveling attributes".into())
}
fn variant(man:&Value)->Result<usize> {
    let variant=man.required("planVariant")?.number()?;
    if variant.fract()!=0. || !(0. ..rules().plans.len() as f32).contains(&variant) {
        return Err("Invalid native attribute plan".into());
    }
    Ok(variant as usize)
}
fn one_point(attributes:&mut [f32;4],variant:usize,rng:&mut Generator) {
    let mut weights=rules().plans[variant].1;
    for (w,a) in weights.iter_mut().zip(attributes.iter()) {if *a>=rules().max_attribute {*w=0.;}}
    let sum=weights.iter().fold(0_f32,|sum,v|sum+v);
    if sum>0. {let factor=1./sum;for v in &mut weights {*v*=factor;}}
    // normalizeArray then rollUponVector each sum the native f32 vector.
    let sum=weights.iter().fold(0_f32,|sum,v|sum+v);
    let selected=if sum<=0. {0} else {
        let roll=rng.float(1.,&mut vec![]);
        let factor=1./sum;
        let mut rising=0_f32;
        let mut result=3;
        for (i,v) in weights.iter().enumerate() {
            if (rising+v)*factor>roll {result=i;break;}
            rising+=v;
        }
        result
    };
    attributes[selected]+=1.;
}
fn update_skills(man:&mut Value)->Result<()> {
    let star=man.required("class_star")?.number()?;
    let mut count=usize::from(star>0.);
    if star>=2. && man.member("class2").is_none() {
        if let Some(tree)=man.member("tree") {if optional(tree,"talent")?>1. {count=2;}}
    }
    let Value::Object(skills)=man.member_mut("skill").ok_or("Missing native skills")? else {
        return Err("Invalid native skills during leveling".into());
    };
    while skills.len()<count {skills.push((String::new(),Value::Null));}
    for (_,skill) in skills.iter_mut().take(count) {
        // updateLevel stores share(1); native unary 257 preserves the number.
        if !skill.truthy() {*skill=Value::Number(1.);}
    }
    Ok(())
}

/// Transactional native experience grant. Returns levels gained; malformed
/// later levels roll back both the player and the global generator.
pub fn award(man:&mut Value,amount:f32,generator:&mut Generator)->Result<usize> {
    if !amount.is_finite() || amount<0. {return Err("Invalid native XP grant".into());}
    generator.validate()?;
    let mut next=man.clone();let mut rng=generator.clone();
    let mut experience=next.required("experience")?.number()?+amount;
    let level=next.required("level")?.number()?;
    if level.fract()!=0. || !(1. ..=rules().max_level as f32).contains(&level) || !experience.is_finite() {
        return Err("Invalid native experience state".into());
    }
    let initial=level as usize;let mut level=initial;
    while level<rules().max_level && experience>=rules().volumes[level].ok_or("Missing level volume")? {
        experience=(experience-rules().volumes[level].unwrap()).max(0.);
        level+=1;
        let variant=variant(&next)?;
        let mut attributes=parameters(&next)?;
        let train=next.required("train")?.number()?;
        if train.fract()!=0. || !(-1. ..=3.).contains(&train) {return Err("Invalid native training attribute".into());}
        let mut train=train as i32;
        if train>=0 && attributes[train as usize]>=rules().max_attribute {train=-1;}
        if train==-1 {
            let id=&rules().plans[variant].0;
            let priority=&rules().priorities.iter().find(|(name,_)|name==id)
                .ok_or("Missing native training priority")?.1;
            for &p in priority {if attributes[p]<rules().max_attribute {train=p as i32;break;}}
        }
        next.put("train",Value::Number(train as f64))?;
        let rank=next.member("tree").map(|tree|optional(tree,"param")).transpose()?.unwrap_or(0.);
        let trained=if rank==1. {rules().trained_points[1]} else if rank==2. {rules().trained_points[2]} else {1.};
        let mut points=rules().points_per_level;
        let mut trained=trained;
        while train>=0 && points>0 && trained>0. {
            if attributes[train as usize]==rules().max_attribute {break;}
            attributes[train as usize]+=1.;points-=1;trained-=1.;
        }
        for _ in 0..points {one_point(&mut attributes,variant,&mut rng);}
        next.put("param",Value::Vector(attributes.to_vec()))?;
        next.put("level",Value::Number(level as f64))?;
        update_skills(&mut next)?;
    }
    next.put("experience",Value::Number(experience as f64))?;
    *man=next;*generator=rng;
    Ok(level-initial)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recorded_npc_level_ups_match_native_attributes_and_six_global_draws() {
        let (played,observed)=crate::match_performance::tests::recorded_end();
        let side=played.contact_context.restarts.iter().position(|r|!r.roster.as_ref().unwrap().profile).unwrap();
        let roster=played.contact_context.restarts[side].roster.as_ref().unwrap();
        let native=observed.contact_context.restarts[side].roster.as_ref().unwrap();
        let mut rng=played.contact_context.campaign_generator.clone();
        let before=rng.index;
        // These grants are inferred from the recorded XP balances and level
        // volumes. This checks leveling, not the preceding match-XP formula.
        for (id,grant) in [(0,20.),(6,42.),(8,42.)] {
            let mut man=roster.players[id].clone();
            assert_eq!(award(&mut man,grant,&mut rng).unwrap(),1);
            for key in ["level","experience","param","train","skill"] {
                assert_eq!(man.member(key),native.players[id].member(key),"native player {id}, {key}");
            }
        }
        assert_eq!(rng.index-before,6);
        let mut expected=played.contact_context.campaign_generator.clone();
        for _ in 0..6 {expected.next();}
        assert_eq!(serde_json::to_value(rng).unwrap(),serde_json::to_value(expected).unwrap());
    }
    #[test]
    fn invalid_level_up_rolls_back_player_and_generator() {
        let (played,_)=crate::match_performance::tests::recorded_end();
        let roster=played.contact_context.restarts.iter().filter_map(|r|r.roster.as_ref()).find(|r|!r.profile).unwrap();
        let mut man=roster.players[0].clone();
        man.put("planVariant",Value::Number(-1.)).unwrap();
        let mut rng=played.contact_context.campaign_generator.clone();
        let before_man=man.clone();let before_rng=serde_json::to_value(&rng).unwrap();
        assert!(award(&mut man,20.,&mut rng).is_err());
        assert_eq!(man,before_man);
        assert_eq!(serde_json::to_value(rng).unwrap(),before_rng);
    }
}
