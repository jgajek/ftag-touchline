//! Native junior lotteries and constructor stages. Not a full player constructor.
//! Caller supplies the active balance tables; no guessed campaign defaults.
use crate::{draw_forecast::Generator,format::Result};
use serde::{Deserialize,Serialize};

#[derive(Clone,Deserialize,Serialize)]
pub struct WeightedClass {pub id:String,pub weight:f32}
#[derive(Clone,Deserialize,Serialize)]
pub struct ClassRules {pub goalkeeper_chance:f32,pub npc:Vec<WeightedClass>,pub class_names:Vec<String>}
#[derive(Clone,Deserialize,Serialize)]
pub struct WeightedAge {pub age:f32,pub weight:f32}
#[derive(Clone,Copy,Deserialize,Serialize)]
pub struct Fixup {pub level:f32,pub age:f32}
#[derive(Serialize)]
pub struct ClassDraw {pub class:i32,pub raw:Vec<u32>}
#[derive(Serialize)]
pub struct BirthDraw {pub drawn_level:f32,pub drawn_age:f32,pub level:f32,pub age:f32,pub raw:Vec<u32>}
#[derive(Clone,Deserialize,Serialize)]
pub struct GeniusRow {pub level:f32,pub rate:Vec<f32>}
#[derive(Serialize)]
pub struct GeniusDraw {pub genius:f32,pub raw:Vec<u32>}
#[derive(Clone,Deserialize,Serialize)]
pub struct AgeLevelLimit {pub age:f32,pub level:f32}
#[derive(Clone,Deserialize,Serialize)]
pub struct AgeClassRules {
    pub player:[f32;2],pub easy:[f32;2],pub hard:[f32;2],
    pub npc:[f32;2],pub young_npc:[f32;2],
    pub young_limits:Vec<AgeLevelLimit>,pub class_weight_up:f32,
}
#[derive(Clone,Deserialize,Serialize)]
pub struct AgeClassInput {
    pub age:Option<f32>,pub level:f32,pub class:f32,
    pub human:bool,pub easy:bool,pub difficult:bool,pub young:bool,
    pub class_weights:[f32;4],
}
#[derive(Serialize)]
pub struct AgeClassDraw {
    pub age:f32,pub level:f32,pub class:f32,pub class_weights:[f32;4],pub raw:Vec<u32>,
}

/// initAgeClass, including the persistent four-class anti-repeat weights.
/// Supplied nonzero age bypasses BOTH the age draw and the young-NPC level cap.
/// A zero age follows the same fallback path as an omitted argument.
pub fn draw_age_class(input:&AgeClassInput,rules:&AgeClassRules,generator:&mut Generator)->Result<AgeClassDraw> {
    generator.validate()?;
    if !input.level.is_finite() || !input.class.is_finite() || input.age.is_some_and(|v|!v.is_finite()) {
        return Err("Invalid constructor age/class input".into());
    }
    let mut next=generator.clone();let mut raw=vec![];let mut level=input.level;
    let age=if let Some(age)=input.age.filter(|v|*v!=0.) {age} else {
        let range=if input.human {
            if input.easy {rules.easy}else if input.difficult {rules.hard}else{rules.player}
        }else if input.young {rules.young_npc}else{rules.npc};
        let width=int_range(range[0],range[1],true)?;
        let age=range[0]+next.integer(width,&mut raw) as f32;
        if input.young && !input.human {
            if rules.young_limits.len()>4096{return Err("Too many young-player limits".into());}
            for entry in &rules.young_limits {
                if !entry.age.is_finite(){return Err("Invalid young-player age limit".into());}
                if age==entry.age {
                    if !entry.level.is_finite(){return Err("Invalid young-player level limit".into());}
                    level=level.min(entry.level);break;
                }
            }
        }
        age
    };
    let mut class=input.class;let mut weights=input.class_weights;
    if class==-1. {
        let total=sum(weights.iter().copied())?;
        if !rules.class_weight_up.is_finite() || rules.class_weight_up<0. {
            return Err("Invalid constructor class-weight growth".into());
        }
        let mut selected=0;
        if total>0. {
            let roll=next.float(1.,&mut raw);let factor=1./total;let mut rising=0.;selected=3;
            for (i,weight) in weights.iter().enumerate() {
                if (rising+weight)*factor>roll {selected=i;break;}
                rising+=weight;
            }
        }
        class=selected as f32;
        for (i,weight) in weights.iter_mut().enumerate() {
            *weight=if i==selected {1.}else{(*weight*rules.class_weight_up).min(64.)};
        }
    }
    *generator=next;Ok(AgeClassDraw{age,level,class,class_weights:weights,raw})
}

/// campaign/transfer_config.request_junior_gk uses the derived school index,
/// not the trainer tier. Any advanced goalkeeper in team.list prevents the
/// request, regardless of energy, placement, injuries or suspension.
pub fn request_goalkeeper(school:f32,players:&[crate::roster::Value])->Result<bool> {
    if !school.is_finite(){return Err("Invalid junior school index".into());}
    if school<2. {return Ok(false);}
    for man in players {
        let class=man.required("class")?.number()?;
        let star=man.required("class_star")?.number()?;
        if class==0. && star>0. {return Ok(false);}
    }
    Ok(true)
}

/// Native ordinal skips leap day (59), including in non-leap campaign years.
pub fn draw_birthday(generator:&mut Generator)->Result<(u32,Vec<u32>)> {
    generator.validate()?;
    let mut next=generator.clone();let mut raw=vec![];
    let day=next.integer(365,&mut raw);
    let birthday=if day>=59 {day+1}else{day};
    *generator=next;Ok((birthday,raw))
}

/// generate_genius scans rows in supplied native order, stopping at the first
/// level above the player. It consumes one draw for a selected row even if its
/// rates are empty, and none when no row is selected. School overrides later
/// in construction must not erase this draw.
pub fn draw_initial_genius(level:f32,initial:f32,rows:&[GeniusRow],generator:&mut Generator)->Result<GeniusDraw> {
    generator.validate()?;
    if !level.is_finite() || !initial.is_finite() || rows.len()>4096 {
        return Err("Invalid initial giftedness configuration".into());
    }
    let mut selected=None;
    for row in rows {
        if !row.level.is_finite(){return Err("Invalid giftedness level".into());}
        if level<row.level {break;}
        selected=Some(row);
    }
    let Some(row)=selected else{return Ok(GeniusDraw{genius:initial,raw:vec![]});};
    if row.rate.len()>4096 {return Err("Too many giftedness rates".into());}
    sum(row.rate.iter().copied())?;
    let mut next=generator.clone();let mut raw=vec![];
    let mut remaining=next.float(100.,&mut raw);let mut genius=0.;
    for (i,weight) in row.rate.iter().enumerate() {
        remaining-=weight;genius=i as f32;
        if remaining<=0. {break;}
    }
    *generator=next;Ok(GeniusDraw{genius,raw})
}
fn sum(weights:impl Iterator<Item=f32>)->Result<f32> {
    let mut total=0_f32;
    for weight in weights {
        if !weight.is_finite() || weight<0. {return Err("Invalid junior lottery weight".into());}
        total+=weight;
        if !total.is_finite(){return Err("Junior lottery weight overflow".into());}
    }
    Ok(total)
}
fn int_range(a:f32,b:f32,inclusive:bool)->Result<u32> {
    let span=if inclusive {(b-a)+1.}else{b-a};
    if !a.is_finite() || !b.is_finite() || !span.is_finite() || span<0. || span>=2147483648. {
        return Err("Invalid junior integer range".into());
    }
    // Native IntRnd converts the f32 bound to signed integer before scaling.
    Ok(span as u32)
}
fn npc_class(rules:&ClassRules,roll:f32)->i32 {
    let mut rising=0_f32;
    for entry in &rules.npc {
        rising+=entry.weight;
        if roll<rising {return rules.class_names.iter().position(|id|id==&entry.id).map_or(-1,|i|i as i32);}
    }
    // FloatRnd can return the exact total; source initializes class to zero.
    0
}
pub fn draw_class(rules:&ClassRules,human:bool,generator:&mut Generator)->Result<ClassDraw> {
    generator.validate()?;
    if !rules.goalkeeper_chance.is_finite() || rules.npc.len()>4096 || rules.class_names.len()>4096 {
        return Err("Invalid junior class configuration".into());
    }
    let total=if human {0.}else{sum(rules.npc.iter().map(|e|e.weight))?};
    let mut next=generator.clone();let mut raw=vec![];
    let class=if human {
        if (next.integer(100,&mut raw) as f32)<rules.goalkeeper_chance {0}
        else {next.integer(3,&mut raw) as i32+1}
    }else {npc_class(rules,next.float(total,&mut raw))};
    *generator=next;Ok(ClassDraw{class,raw})
}
/// Fixup's earlier inclusive age lottery. Even [34,34] consumes one word.
pub fn draw_fixup_age(range:[f32;2],generator:&mut Generator)->Result<(f32,Vec<u32>)> {
    generator.validate()?;let width=int_range(range[0],range[1],true)?;
    let mut next=generator.clone();let mut raw=vec![];
    let age=range[0]+next.integer(width,&mut raw) as f32;
    *generator=next;Ok((age,raw))
}
/// juniorFootballer draws both values BEFORE applying fixup overrides. This
/// returns an intermediate only; initialization/skills/name/roster work remains.
pub fn draw_birth(level_range:[f32;2],ages:&[WeightedAge],fixup:Option<Fixup>,generator:&mut Generator)->Result<BirthDraw> {
    generator.validate()?;let width=int_range(level_range[0],level_range[1],false)?;
    if ages.len()>4096 || ages.iter().any(|e|!e.age.is_finite()) || fixup.is_some_and(|v|!v.level.is_finite() || !v.age.is_finite()) {
        return Err("Invalid junior birth configuration".into());
    }
    let total=sum(ages.iter().map(|e|e.weight))?;
    let mut next=generator.clone();let mut raw=vec![];
    let drawn_level=level_range[0]+next.integer(width,&mut raw) as f32;
    let roll=next.float(total,&mut raw);let mut rising=0_f32;let mut drawn_age=0.;
    for entry in ages {rising+=entry.weight;if roll<rising {drawn_age=entry.age;break;}}
    let (level,age)=fixup.map_or((drawn_level,drawn_age),|v|(v.level,v.age));
    *generator=next;Ok(BirthDraw{drawn_level,drawn_age,level,age,raw})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rules()->ClassRules {ClassRules{goalkeeper_chance:10.,npc:[("gk",10.),("df",45.),("mf",20.),("fw",25.)].into_iter()
        .map(|(id,weight)|WeightedClass{id:id.into(),weight}).collect(),class_names:["gk","df","mf","fw"].into_iter().map(str::to_string).collect()}}
    #[test]
    fn strict_npc_boundaries_and_exact_total_keep_native_fallback() {
        let r=rules();for (roll,class) in [(0.,0),(10.,1),(55.,2),(75.,3),(100.,0)] {assert_eq!(npc_class(&r,roll),class);}
        let mut unknown=r.clone();unknown.npc[1].id="missing".into();assert_eq!(npc_class(&unknown,10.),-1);
    }
    #[test]
    fn fixup_does_not_remove_zero_range_or_overwritten_birth_draws() {
        let mut rng=Generator::from_native_seed(7);let mut expected=rng.clone();
        let (age,raw)=draw_fixup_age([34.,34.],&mut rng).unwrap();assert_eq!(age,34.);assert_eq!(raw.len(),1);
        let birth=draw_birth([1.,1.],&[WeightedAge{age:16.,weight:1.}],Some(Fixup{level:1.,age}),&mut rng).unwrap();
        assert_eq!(birth.raw.len(),2);assert_eq!(birth.drawn_level,1.);assert_eq!(birth.drawn_age,16.);assert_eq!(birth.age,34.);
        for _ in 0..3 {expected.next();}assert_eq!(rng,expected);
    }
    #[test]
    fn invalid_configuration_is_transactional() {
        let mut rng=Generator::from_native_seed(9);let before=rng.clone();let mut r=rules();r.npc[2].weight=f32::NAN;
        assert!(draw_class(&r,false,&mut rng).is_err());assert_eq!(rng,before);
        assert!(draw_birth([5.,1.],&[],None,&mut rng).is_err());assert_eq!(rng,before);
    }
    #[test]
    fn later_class_failure_rolls_back_the_earlier_age_draw() {
        let input=AgeClassInput{age:None,level:100.,class:-1.,human:false,easy:false,difficult:false,young:true,class_weights:[1.,1.,1.,1.]};
        let rules=AgeClassRules{player:[18.,22.],easy:[16.,18.],hard:[30.,32.],npc:[23.,33.],young_npc:[16.,22.],young_limits:vec![],class_weight_up:f32::NAN};
        let mut rng=Generator::from_native_seed(7);let before=rng.clone();
        assert!(draw_age_class(&input,&rules,&mut rng).is_err());assert_eq!(rng,before);
    }
}
