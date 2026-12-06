//! Native field_action.apply_motivation_effects at a prepared match boundary.
//! This primitive neither chooses a talk nor charges manager resources.
use crate::{discipline::Captured,field_player,format::Result,manager_motivation::Kind,
    match_attributes::Patch,play_calculator::Scene,roster::{Capture,Value}};
use serde::{Deserialize,Serialize};
use std::{collections::BTreeMap,sync::OnceLock};

#[derive(Clone,Copy,Debug,Deserialize,Serialize)]
pub struct Motivation {pub id:Kind,/// Native zero-based level.
    pub level:u8}
#[derive(Deserialize)]
struct Effect {upgrade:Vec<f32>}
#[derive(Deserialize)]
struct Inspiration {effect:[f32;2]}
#[derive(Deserialize)]
struct Definitions {effects:BTreeMap<String,Effect>,inspire:BTreeMap<String,Inspiration>}
fn definitions()->&'static Definitions {
    static DATA:OnceLock<Definitions>=OnceLock::new();
    DATA.get_or_init(||serde_json::from_str(include_str!("../data/dressing_room.json")).unwrap())
}
#[derive(Clone,Serialize,Deserialize)]
pub struct Audit {
    pub side:usize,pub motivation:Option<Motivation>,pub raw:Vec<u32>,
    pub grants:Vec<(u32,i32)>,pub inspiration:Vec<(u32,f32)>,
    /// Sum of campaign-squad energy loss, including reserves.
    pub squad_energy_spent:f64,
}
fn scalar(value:f32)->Value {Value::Number(value as f64)}
fn runtime_class(values:&Value)->Result<&str> {
    values.required("class")?.text().ok_or("Missing native motivation player class".into())
}
fn grant(runtime:&mut crate::roster::Runtime,weather:&str,gf:f32,red:u32)->Result<i32> {
    if runtime.values.member("fake_param").is_some_and(Value::truthy) {
        return Err("Motivation boundary requires the installed loader's cleared fake parameters".into());
    }
    let tier=runtime.values.required("class_star")?.number()?;
    let class=match (runtime_class(&runtime.values)?,tier) {
        ("fw",1.)=>"F",("fw",t) if t>1.=>"FW",_=>"",
    };
    let duration=runtime.values.required("luck_dur_bonus")?.number()?;
    if duration.fract()!=0. || !duration.is_finite() {return Err("Invalid native Motivation duration".into());}
    let age=crate::sporting_anger::duration(class,duration as i32);
    let base=runtime.values.required("base")?.required("param")?;
    let mut delta=[0.;4];
    for (i,key) in ["prec","pass","atak","cont"].iter().enumerate() {
        delta[i]=(base.required(key)?.number()?*crate::sporting_anger::attribute_bonus() as f32) as f64*100.;
    }
    let skill=(crate::sporting_anger::skill_bonus() as f32*gf) as f64;
    runtime.values.put("luck",scalar(0.))?;
    runtime.patches.retain(|p|p.id!="luck");
    runtime.patches.push(Patch {id:"luck".into(),action_age:Some(age),attribute_delta:delta,
        initial_skill_delta:skill,passive_skill_delta:skill,luck_delta:1,
        action_energy_delta:runtime.values.required("luck_energy_loss")?.number()?,
        modeled:true,..Default::default()});
    // insert_patch invokes update_man immediately, before Yell's energy drain.
    field_player::update_physics(&mut runtime.values,weather,gf,red,&runtime.patches)?;
    Ok(age)
}
fn apply_roster(roster:&mut Capture,motivation:Option<Motivation>,hard:bool,weather:&str,gf:f32,
    red:u32,generator:&mut crate::draw_forecast::Generator,side:usize)->Result<Audit> {
    let native=motivation.map(|m|Value::Object(vec![("id".into(),Value::Text(match m.id {
        Kind::Yell=>"yell",Kind::Inspire=>"inspire",Kind::Relax=>"relax",Kind::Important=>"important",
    }.into())),("level".into(),scalar(m.level as f32))]));
    roster.team_fields.retain(|(k,_)|k!="motivation");
    if let Some(value)=&native {roster.team_fields.push(("motivation".into(),value.clone()));}
    roster.reload.as_mut().ok_or("Missing motivation reload context")?.motivation=native.clone();
    let team=Value::Object(native.map(|v|vec![("motivation".into(),v)]).unwrap_or_default());
    for man in &mut roster.active {
        let campaign=roster.players.get(man.manage_id as usize).ok_or("Invalid motivation campaign identity")?;
        let r=man.runtime.as_mut().ok_or("Missing native motivation runtime")?;
        for (key,v) in [("luck_factor",1.),("luck_energy_loss",0.),("luck_dur_bonus",0.),("energy_bonus",0.),("potential_bonus",0.)] {
            r.values.put(key,scalar(v))?;
        }
        field_player::load_motivation(&mut r.values,campaign,&team,hard)?;
    }
    let mut audit=Audit {side,motivation,raw:vec![],grants:vec![],inspiration:vec![],squad_energy_spent:0.};
    let Some(m)=motivation else {return Ok(audit);};
    if matches!(m.id,Kind::Yell|Kind::Important) {
        for man in &mut roster.active {
            let age=grant(man.runtime.as_mut().unwrap(),weather,gf,red)?;
            audit.grants.push((man.field_id,age));
        }
    }
    if m.id==Kind::Yell {
        let cost=definitions().effects["yell"].upgrade[m.level as usize];
        for campaign in &mut roster.players {
            if !campaign.member("trauma_recover").is_some_and(Value::truthy) {
                let old=campaign.required("energy")?.number()?;
                let next=(old-cost).max(0.);
                campaign.put("energy",scalar(next))?;
                audit.squad_energy_spent+=old as f64-next as f64;
            }
        }
        for man in &mut roster.active {
            let runtime=man.runtime.as_mut().unwrap();
            if !runtime.values.required("trauma")?.truthy() {
                runtime.values.put("energy",roster.players[man.manage_id as usize].required("energy")?.clone())?;
            }
            // Do not update_man again: native cached param/skills precede drain.
            man.energy=runtime.values.required("energy")?.number()?;
        }
    }
    if m.id==Kind::Inspire {
        let key=["base","upgrade1","upgrade2"][m.level as usize];
        let [a,b]=definitions().inspire[key].effect.map(|v|v*100.);
        let count=((b-a)+1.) as u32;
        for man in &mut roster.active {
            let runtime=man.runtime.as_mut().unwrap();
            let amount=a+generator.integer(count,&mut audit.raw) as f32;
            runtime.values.increment("luck",amount)?;
            audit.inspiration.push((man.field_id,amount));
        }
        // Reaching 100 does not insert a patch until the native meter scan.
    }
    Ok(audit)
}
/// Atomic callback on synchronized match state. Only the shared global RNG can
/// advance. Caller must supply the native boundary's already-selected choice;
/// eligibility, payment and once-per-boundary dispatch are separate operations.
pub fn apply(scene:&mut Scene,context:&mut Captured,side:usize,motivation:Option<Motivation>)->Result<Audit> {
    if side>1 || motivation.is_some_and(|m|m.level>2) {return Err("Invalid native motivation choice".into());}
    let mut next=context.clone();let mut board=scene.clone();
    let roster=next.restarts[side].roster.as_mut().ok_or("Missing motivation squad")?;
    if board.players.iter().filter(|p|p.team as usize==side).count()!=roster.active.len() {
        return Err("Motivation boundary requires a complete synchronized cohort".into());
    }
    // Native boundary runtimes are authoritative here. A general roster sync
    // could refresh cached values that this callback deliberately leaves alone.
    let mut ids=std::collections::BTreeSet::new();
    for man in &roster.active {
        let p=board.players.iter().find(|p|p.id==man.field_id && p.team as usize==side)
            .ok_or("Missing motivation board identity")?;
        let runtime=man.runtime.as_ref().ok_or("Missing native motivation runtime")?;
        if !ids.insert(man.field_id) || runtime.values.required("energy")?.number()? as f64!=p.energy {
            return Err("Motivation boundary requires synchronized native players".into());
        }
    }
    let audit=apply_roster(roster,motivation,next.game.difficult_start,&board.weather,board.genius_factor as f32,
        next.game.teams[side].red_cards,&mut next.campaign_generator,side)?;
    let anger_rate=roster.reload.as_ref().unwrap().anger_rate;
    for man in &mut roster.active {
        let runtime=man.runtime.as_ref().unwrap();
        let old=next.players.get(&man.field_id).ok_or("Missing projected motivation player")?;
        let recovery=roster.players[man.manage_id as usize].member("trauma_recover")
            .map(Value::number).transpose()?.unwrap_or(0.);
        let (p,n)=crate::field_projection::project(&runtime.values,crate::field_projection::Context {
            weather:&board.weather,genius_factor:board.genius_factor as f32,red_cards:next.game.teams[side].red_cards,
            anger_rate,recovery_days:recovery,wall:old.wall,is_presser:old.is_presser,
        },&runtime.patches)?;
        man.energy=n.energy;
        let target=board.players.iter_mut().find(|p|p.id==man.field_id).ok_or("Missing motivation board player")?;
        if p.id!=man.field_id || p.team as usize!=side || p.x!=target.x || p.y!=target.y {
            return Err("Motivation boundary requires synchronized native identity/position".into());
        }
        *target=p;next.players.insert(man.field_id,n);
    }
    // Statistics hold an object alias. Reflect this callback's changed runtime
    // immediately without recomputing cached param/skills through update_man.
    let alias=roster.statistics.as_ref().and_then(|s|s.trace.member("last_pass"))
        .and_then(|p|Some((p.member("manage_id")?.clone(),p.member("link_id")?.clone())));
    if let Some((manage,link))=alias {
        let current=roster.active.iter().chain(&roster.changed).chain(&roster.disabled)
            .filter_map(|m|m.runtime.as_ref()).find(|r|r.values.member("manage_id")==Some(&manage)
                && r.values.member("link_id")==Some(&link)).map(|r|r.values.clone());
        if let Some(current)=current {roster.statistics.as_mut().unwrap().trace.put("last_pass",current.as_value().clone())?;}
    }
    *context=next;*scene=board;Ok(audit)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->crate::simulation::State {
        serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap()
    }
    fn own(state:&crate::simulation::State)->&Capture {state.contact_context.restarts[0].roster.as_ref().unwrap()}
    fn own_mut(state:&mut crate::simulation::State)->&mut Capture {state.contact_context.restarts[0].roster.as_mut().unwrap()}
    fn amount(value:&Value,key:&str)->f32 {value.required(key).unwrap().number().unwrap()}
    fn assert_opponent(before:&crate::simulation::State,after:&crate::simulation::State) {
        assert_eq!(serde_json::to_value(&before.contact_context.restarts[1]).unwrap(),serde_json::to_value(&after.contact_context.restarts[1]).unwrap());
        assert_eq!(serde_json::to_value(before.scene.players.iter().filter(|p|p.team==1).collect::<Vec<_>>()).unwrap(),
            serde_json::to_value(after.scene.players.iter().filter(|p|p.team==1).collect::<Vec<_>>()).unwrap());
        assert_eq!(serde_json::to_value(&before.draw_snapshot).unwrap(),serde_json::to_value(&after.draw_snapshot).unwrap());
        assert_eq!(serde_json::to_value(&before.native_ai_snapshot).unwrap(),serde_json::to_value(&after.native_ai_snapshot).unwrap());
    }
    #[test]
    fn yell_grants_before_whole_squad_drain_and_retains_cached_attributes() {
        let mut state=fixture();let first=own(&state).active[0].manage_id as usize;
        let reserves:Vec<_>=(0..own(&state).players.len()).filter(|id|!own(&state).active.iter().any(|m|m.manage_id as usize==*id)).collect();
        own_mut(&mut state).players[first].put("energy",scalar(2.)).unwrap();
        own_mut(&mut state).players[reserves[0]].put("energy",scalar(5.)).unwrap();
        own_mut(&mut state).players[reserves[1]].put("trauma_recover",scalar(5.)).unwrap();
        let alias=own(&state).active[0].runtime.as_ref().unwrap().values.clone();
        own_mut(&mut state).statistics.as_mut().unwrap().trace.put("last_pass",alias.as_value().clone()).unwrap();
        let before=state.clone();
        let audit=apply(&mut state.scene,&mut state.contact_context,0,Some(Motivation {id:Kind::Yell,level:0})).unwrap();
        assert!(audit.raw.is_empty());assert_eq!(audit.grants.len(),11);
        for (old,new) in own(&before).players.iter().zip(&own(&state).players) {
            let expected=if old.member("trauma_recover").is_some_and(Value::truthy) {amount(old,"energy")}
                else {(amount(old,"energy")-10.).max(0.)};
            assert_eq!(amount(new,"energy"),expected);
        }
        let man=&own(&state).active[0];let runtime=man.runtime.as_ref().unwrap();
        assert_eq!(man.energy,0.);assert_eq!(amount(&runtime.values,"energy"),0.);
        assert_eq!(amount(&runtime.values,"luck"),0.);
        assert!(runtime.patches.iter().any(|p|p.id=="luck"));
        let mut expected=own(&before).active[0].runtime.as_ref().unwrap().clone();
        for (k,v) in [("luck_factor",1.),("luck_energy_loss",0.),("luck_dur_bonus",0.),("energy_bonus",0.),("potential_bonus",0.)] {expected.values.put(k,scalar(v)).unwrap();}
        grant(&mut expected,&before.scene.weather,before.scene.genius_factor as f32,before.contact_context.game.teams[0].red_cards).unwrap();
        assert_eq!(runtime.values.required("param").unwrap(),expected.values.required("param").unwrap());
        assert_eq!(own(&state).statistics.as_ref().unwrap().trace.required("last_pass").unwrap(),runtime.values.as_value());
        assert_eq!(serde_json::to_value(&before.contact_context.campaign_generator).unwrap(),serde_json::to_value(&state.contact_context.campaign_generator).unwrap());
        assert_opponent(&before,&state);
    }
    #[test]
    fn inspiration_draws_for_every_active_entry_and_defers_threshold_grants() {
        for level in 0..3 {
            let mut state=fixture();
            for man in &mut own_mut(&mut state).active {man.runtime.as_mut().unwrap().values.put("luck",scalar(100.)).unwrap();}
            let before=state.clone();let mut rng=state.contact_context.campaign_generator.clone();let mut words=vec![];
            let [a,b]=definitions().inspire[["base","upgrade1","upgrade2"][level as usize]].effect.map(|v|v*100.);
            let expected:Vec<_>=(0..11).map(|_|a+rng.integer(((b-a)+1.) as u32,&mut words) as f32).collect();
            let audit=apply(&mut state.scene,&mut state.contact_context,0,Some(Motivation {id:Kind::Inspire,level})).unwrap();
            assert_eq!(audit.raw,words);assert_eq!(audit.raw.len(),11);
            for ((old,new),increment) in own(&before).active.iter().zip(&own(&state).active).zip(expected) {
                let r=new.runtime.as_ref().unwrap();
                assert_eq!(amount(&r.values,"luck"),100.+increment);
                assert_eq!(serde_json::to_value(&r.patches).unwrap(),serde_json::to_value(&old.runtime.as_ref().unwrap().patches).unwrap());
                assert_eq!(new.energy,old.energy);
            }
            assert_opponent(&before,&state);
        }
    }
    #[test]
    fn relax_important_and_absence_have_distinct_native_resets() {
        for choice in [None,Some(Motivation {id:Kind::Relax,level:2}),Some(Motivation {id:Kind::Important,level:2})] {
            let mut state=fixture();state.contact_context.game.difficult_start=true;
            for man in &mut own_mut(&mut state).active {
                let r=&mut man.runtime.as_mut().unwrap().values;
                for (k,v) in [("luck",55.),("luck_factor",9.),("luck_dur_bonus",9.),("luck_energy_loss",9.),("energy_bonus",9.),("potential_bonus",9.)] {r.put(k,scalar(v)).unwrap();}
            }
            let before=state.clone();
            let audit=apply(&mut state.scene,&mut state.contact_context,0,choice).unwrap();
            assert!(audit.raw.is_empty());
            for man in &own(&state).active {
                let r=&man.runtime.as_ref().unwrap().values;
                assert_eq!(amount(r,"luck_energy_loss"),0.);
                match choice.map(|m|m.id) {
                    Some(Kind::Relax)=>{
                        assert_eq!(amount(r,"luck"),55.);assert_eq!(amount(r,"luck_factor"),0.);
                        assert_eq!(amount(r,"energy_bonus"),6.);assert_eq!(amount(r,"potential_bonus"),-2.);
                    },
                    Some(Kind::Important)=>{
                        assert_eq!(amount(r,"luck"),0.);assert_eq!(amount(r,"luck_dur_bonus"),3.);
                        assert_eq!(amount(r,"energy_bonus"),0.);
                    },
                    _=>{assert_eq!(amount(r,"luck"),55.);assert_eq!(amount(r,"luck_factor"),1.);assert_eq!(amount(r,"potential_bonus"),0.);},
                }
            }
            assert_opponent(&before,&state);
        }
    }
    #[test]
    fn late_projection_failure_rolls_back_energy_patches_and_global_words() {
        let mut state=fixture();let last=own(&state).active.last().unwrap().manage_id as usize;
        own_mut(&mut state).players[last].put("trauma_recover",Value::Text("malformed".into())).unwrap();
        let before=serde_json::to_value(&state).unwrap();
        assert!(apply(&mut state.scene,&mut state.contact_context,0,Some(Motivation {id:Kind::Inspire,level:1})).is_err());
        assert_eq!(serde_json::to_value(state).unwrap(),before);
    }
    #[test]
    fn both_teams_share_the_same_global_stream_in_callback_order() {
        let mut state=fixture();let original=state.contact_context.campaign_generator.clone();
        let first=apply(&mut state.scene,&mut state.contact_context,0,Some(Motivation {id:Kind::Inspire,level:0})).unwrap();
        let second=apply(&mut state.scene,&mut state.contact_context,1,Some(Motivation {id:Kind::Inspire,level:0})).unwrap();
        let mut expected=original;let mut raw=vec![];
        for _ in 0..22 {expected.integer(101,&mut raw);}
        assert_eq!([first.raw,second.raw].concat(),raw);
        assert_eq!(serde_json::to_value(expected).unwrap(),serde_json::to_value(state.contact_context.campaign_generator).unwrap());
    }
}
