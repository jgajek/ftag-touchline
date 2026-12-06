//! campaign.experience.calculate, after competition and country resolution.
use crate::{draw_forecast::Generator,format::Result,roster::{Capture,Value}};
use serde::{Deserialize,Serialize};
use std::{collections::BTreeMap,sync::OnceLock};
#[derive(Deserialize)]
struct Limit {r60:f32,r30:f32,r10:f32}
#[derive(Deserialize)]
struct Rules {
    trainers_enabled:bool,junior_age:[f32;2],bonuses:BTreeMap<String,Vec<f32>>,
    class_bases:BTreeMap<String,String>,class_order:Vec<String>,genius_limits:Vec<Limit>,tree_bonus:Vec<f32>,
}
fn rules()->&'static Rules {
    static RULES:OnceLock<Rules>=OnceLock::new();
    RULES.get_or_init(||serde_json::from_str(include_str!("../data/match-experience.json")).expect("Audited match experience definitions"))
}
/// Resolved inputs from campaign.experience.calculate's competition/country
/// lookup. `team_apply` incorporates stadium/league throttling and exp_boost.
/// Profile pending XP uses apply=false; NPC XP is applied immediately.
pub struct Settings {
    pub victory:f32,pub best_extra:[f32;3],pub match_id_factor:f32,pub continent_factor:f32,
    pub gain:f32,pub apply:bool,pub team_apply:f32,pub opponent_score:f32,
    /// Third, second, first by campaign manage ID; NPC applyResult leaves None.
    pub best:Option<[usize;3]>,pub best_player:Option<usize>,
}
#[derive(Debug,Serialize)]
pub struct Experience {
    pub total:f32,pub base:f32,pub trainer:f32,pub reservers:f32,pub junior:f32,
    pub tree:f32,pub best:f32,pub best_match:f32,pub rate:f32,pub class:i32,pub play:f32,
}
fn number(man:&Value,key:&str)->Result<f32> {
    match man.member(key) {None|Some(Value::Null)=>Ok(0.),Some(v)=>v.number()}
}
fn index(value:f32,size:usize)->Result<usize> {
    if value.fract()!=0. || !(0. ..size as f32).contains(&value) {return Err("Invalid match XP definition index".into());}
    Ok(value as usize)
}
fn bonus(trainers:Option<&Value>,key:&str,table:&str)->Result<f32> {
    let Some(trainers)=trainers else {return Ok(0.);};
    let rows=&rules().bonuses[table];
    Ok(rows[index(number(trainers,key)?,rows.len())?]/100.)
}
fn trainer_class(man:&Value)->Result<i32> {
    if number(man,"class_star")?==0. {return Ok(-1);}
    if let Some(classes)=man.member("class2") {
        let short=classes.required("a")?.text().ok_or("Invalid primary XP class")?;
        let base=rules().class_bases.get(short).ok_or("Unknown primary XP class")?;
        Ok(rules().class_order.iter().position(|k|k==base).ok_or("Unknown XP base class")? as i32)
    } else {Ok(index(number(man,"class")?,rules().class_order.len())? as i32)}
}
fn initial_secondary(roster:&Capture,id:usize)->Result<bool> {
    if matches!(roster.replacement,Value::Null) {return Ok(roster.players[id].placement()?[1]==-2.);}
    let Value::Object(backups)=roster.replacement.required("backup")? else {return Err("Invalid XP placement backups".into());};
    let backup=&backups.first().ok_or("Missing XP kickoff backup")?.1;
    let Value::Object(placements)=backup.required("placement")? else {return Err("Invalid XP kickoff placements".into());};
    let Value::Vector(p)=&placements.get(id).ok_or("Missing XP kickoff player")?.1 else {return Err("Invalid XP kickoff placement".into());};
    if p.len()!=2 {return Err("Invalid XP kickoff placement size".into());}
    Ok(p[1]==-2.)
}
/// Atomic calculation, value adjustment and (when requested) XP application.
/// Native f32 evaluation and component-wise ceil/round order are preserved.
pub fn calculate(roster:&mut Capture,settings:&Settings,generator:&mut Generator)->Result<Vec<Experience>> {
    if [settings.victory,settings.match_id_factor,settings.continent_factor,settings.gain,settings.team_apply,settings.opponent_score]
        .into_iter().chain(settings.best_extra).any(|v|!v.is_finite() || v<0.) {
        return Err("Invalid match XP settings".into());
    }
    if !settings.apply && settings.team_apply!=0. {return Err("Pending match XP cannot be applied".into());}
    generator.validate()?;
    let mut next=roster.clone();let mut rng=generator.clone();let mut result=vec![];
    let trainers=next.team_fields.iter().find(|(k,_)|k=="trainers").map(|(_,v)|v.clone());
    let win=if next.score>settings.opponent_score {1.} else if next.score==settings.opponent_score {0.5} else {1_f32/3.};
    let s0=((settings.victory*win)*settings.match_id_factor)*settings.continent_factor;
    let extra=settings.best_extra.map(|v|(((v*win)*settings.match_id_factor)*settings.continent_factor).trunc());
    if !s0.is_finite() || extra.iter().any(|v|!v.is_finite()) {return Err("Match XP factor overflow".into());}
    let reserve=bonus(trainers.as_ref(),"reservers","reservers_trainer")?;
    for id in 0..next.players.len() {
        let play=if matches!(next.replacement,Value::Null) {if next.players[id].placement()?[1]>=0. {1.} else {0.}}
            else {crate::roster_history::played_fraction(&next,id)?};
        let secondary=initial_secondary(&next,id)?;
        let man=&mut next.players[id];
        let class=if rules().trainers_enabled && trainers.is_some() {trainer_class(man)?} else {-1};
        let trainer=if class<0 {0.} else {
            let table=if class==0 {"trainer_gk"} else if class==1 {"trainer_df"} else {"trainer_upgrades"};
            let key=rules().class_order.get(class as usize).ok_or("Invalid XP trainer class")?;
            bonus(trainers.as_ref(),key,table)?
        };
        let age=number(man,"age")?;
        let junior=if rules().trainers_enabled && (rules().junior_age[0]..=rules().junior_age[1]).contains(&age) {
            bonus(trainers.as_ref(),"junior_exp","junior_exp")?
        } else {0.};
        let mut rest=reserve*(1.-play);
        if secondary || (play==0. && man.member("trauma_recover").is_some_and(Value::truthy)) {rest=0.;}
        let tree=man.member("tree").map(|t|number(t,"experience")).transpose()?.unwrap_or(0.);
        let tree=if tree==1. {rules().tree_bonus[1]} else if tree==2. {rules().tree_bonus[2]} else {0.};
        let base=((play*s0)*settings.gain).ceil();
        let trainer=(((play*trainer)*s0)*settings.gain).ceil();
        let reservers=((rest*s0)*settings.gain).ceil();
        let junior=(((play*junior)*s0)*settings.gain).ceil();
        let tree=((((base+trainer)+reservers)+junior)*tree).ceil();
        let best_index=settings.best.and_then(|best|best.iter().position(|&p|p==id));
        let best=best_index.map_or(0.,|i|extra[i]);
        let best_match=if settings.best_player==Some(id) {(extra[2]*0.5).ceil()} else {0.};
        let level=number(man,"level")?;
        let limit=&rules().genius_limits[index(number(man,"genius")?,rules().genius_limits.len())?];
        let rate=if level>=limit.r10 {0.1} else if level>=limit.r30 {0.3} else if level>=limit.r60 {0.6} else {1.};
        let total=[base,trainer,reservers,junior,tree,best,best_match].iter().fold(0_f32,|sum,v|sum+(v*rate).round());
        if !total.is_finite() {return Err("Match XP component overflow".into());}
        let apply=if settings.apply && man.member("loan").is_some() {1.} else {settings.team_apply};
        let mut row=Experience {total,base,trainer,reservers,junior,tree,best,best_match,rate,class,play};
        if apply!=0. && level<100. {crate::player_leveling::award(man,total*apply,&mut rng)?;}
        else if apply==0. && level==100. {
            row.total=0.;row.base=0.;row.trainer=0.;row.reservers=0.;row.junior=0.;row.tree=0.;row.best=0.;row.best_match=0.;
        }
        let value=number(man,"value")?+best_index.map_or(0.,|i|(i+1) as f32)+if play!=0. {1.} else {-1.};
        man.put("value",Value::Number(value.clamp(0.,20.) as f64))?;
        result.push(row);
    }
    *roster=next;*generator=rng;Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_late_player_rolls_back_xp_levels_values_and_global_draws() {
        let (played,_)=crate::match_performance::tests::recorded_end();
        let mut roster=played.contact_context.restarts.iter().filter_map(|r|r.roster.as_ref()).find(|r|!r.profile).unwrap().clone();
        roster.players.last_mut().unwrap().put("genius",Value::Number(-1.)).unwrap();
        let before=serde_json::to_value(&roster).unwrap();
        let mut rng=played.contact_context.campaign_generator.clone();let before_rng=serde_json::to_value(&rng).unwrap();
        let settings=Settings {victory:25.,best_extra:[5.,15.,25.],match_id_factor:1.,continent_factor:2.,
            gain:1.,apply:true,team_apply:1.,opponent_score:0.,best:None,best_player:Some(23)};
        assert!(calculate(&mut roster,&settings,&mut rng).is_err());
        assert_eq!(serde_json::to_value(roster).unwrap(),before);
        assert_eq!(serde_json::to_value(rng).unwrap(),before_rng);
    }
    #[test]
    fn native_profile_pending_xp_matches_every_component_for_every_player() {
        let (played,observed)=crate::match_performance::tests::recorded_end();
        let side=played.contact_context.restarts.iter().position(|r|r.roster.as_ref().unwrap().profile).unwrap();
        let mut roster=played.contact_context.restarts[side].roster.clone().unwrap();
        let native=observed.contact_context.restarts[side].roster.as_ref().unwrap();
        let ranking=crate::match_performance::rank(std::array::from_fn(|i|played.contact_context.restarts[i].roster.as_ref().unwrap()),
            &played.draw_snapshot.generator,[1,0]).unwrap();
        let best=std::array::from_fn(|i|ranking.teams[side][2-i].manage_id as usize);
        let expected:serde_json::Value=serde_json::from_str(include_str!(
            "../../tests/fixtures/native-continuous-profile-pending-experience.json")).unwrap();
        assert_eq!(serde_json::to_value(best).unwrap(),expected["best"]);
        let settings=Settings {victory:25.,best_extra:[5.,15.,25.],match_id_factor:1.,continent_factor:1.2_f32*0.8_f32,
            gain:1.,apply:false,team_apply:0.,opponent_score:4.,best:Some(best),best_player:None};
        let mut rng=played.contact_context.campaign_generator.clone();let before=serde_json::to_value(&rng).unwrap();
        let values=calculate(&mut roster,&settings,&mut rng).unwrap();
        // Compare every field captured in the native pending-XP report.
        for (id,row) in values.iter().enumerate() {
            let actual=serde_json::to_value(row).unwrap();
            for (key,value) in expected["values"][id].as_object().unwrap() {
                assert_eq!(actual[key].as_f64(),value.as_f64(),"native pending XP player {id}, {key}");
            }
            for key in ["experience","level","param","value"] {
                assert_eq!(roster.players[id].member(key),native.players[id].member(key),"profile player {id}, {key}");
            }
        }
        assert_eq!(serde_json::to_value(rng).unwrap(),before,"pending XP consumes no global draws");
    }
    #[test]
    fn native_npc_match_xp_matches_all_players_and_level_up_attributes() {
        let (played,observed)=crate::match_performance::tests::recorded_end();
        let side=played.contact_context.restarts.iter().position(|r|!r.roster.as_ref().unwrap().profile).unwrap();
        let mut roster=played.contact_context.restarts[side].roster.clone().unwrap();
        let native=observed.contact_context.restarts[side].roster.as_ref().unwrap();
        let ranking=crate::match_performance::rank(std::array::from_fn(|i|played.contact_context.restarts[i].roster.as_ref().unwrap()),
            &played.draw_snapshot.generator,[1,0]).unwrap();
        let settings=Settings {victory:25.,best_extra:[5.,15.,25.],match_id_factor:1.,continent_factor:2.,
            gain:1.,apply:true,team_apply:1.,opponent_score:0.,best:None,
            best_player:Some(ranking.best_manage_id as usize)};
        let mut rng=played.contact_context.campaign_generator.clone();let before=rng.index;
        let values=calculate(&mut roster,&settings,&mut rng).unwrap();
        for (id,(man,expected)) in roster.players.iter().zip(&native.players).enumerate() {
            for key in ["level","experience","param","train","skill","value"] {
                assert_eq!(man.member(key),expected.member(key),"native NPC player {id}, {key}; XP {:?}",values[id]);
            }
        }
        assert_eq!(rng.index-before,6,"level ups account for six draws; NPC class development is a later phase");
    }
}
