//! Non-random finalize_campaign positional XP, separate from general leveling.
use crate::{format::Result,roster::{Capture,Value}};
use serde::{Deserialize,Serialize};
use std::sync::OnceLock;

#[derive(Deserialize)]
struct PlayBonus {action_duration:f32,bonus:f32}
#[derive(Deserialize)]
struct Rules {card_yellow:f32,card_red:f32,scouting_after_match:f32,play_bonus:Vec<PlayBonus>}
fn rules()->&'static Rules {
    static RULES:OnceLock<Rules>=OnceLock::new();
    RULES.get_or_init(||serde_json::from_str(include_str!("../data/match-completion.json")).expect("Audited match-completion definitions"))
}
pub(crate) fn card_penalty(card:u8)->Result<f32> {
    match card {0=>Ok(0.),1=>Ok(rules().card_yellow),2=>Ok(rules().card_red),_=>Err("Invalid performance card".into())}
}
#[derive(Debug,Serialize)]
pub struct PositionAward {pub manage_id:usize,pub experience:Vec<f32>}

fn indexed(value:&Value,index:usize)->Result<&Value> {
    let Value::Object(entries)=value else {return Err("Invalid native backup array".into());};
    entries.get(index).map(|(_,v)|v).ok_or_else(||"Missing native backup member".into())
}

/// field_team.cleanup_team restores the kickoff campaign placement and selected
/// classes, then removes the temporary match backups. Runtime field cohorts are
/// retained: native cleanup operates on the campaign squad, not the pitch.
pub fn cleanup(roster:&mut Capture)->Result<()> {
    let mut next=roster.clone();
    let backup=indexed(next.replacement.required("backup")?,0)?.clone();
    for (id,man) in next.players.iter_mut().enumerate() {
        let placement=indexed(backup.required("placement")?,id)?.clone();
        let Value::Vector(p)=&placement else {return Err("Invalid restored native placement".into());};
        if p.len()!=2 || p.iter().any(|v|!v.is_finite()) {return Err("Invalid restored native placement".into());}
        man.put("placement",placement)?;
        let class=indexed(backup.required("class")?,id)?;
        if class.truthy() {
            let Value::Object(classes)=man.member_mut("class2").ok_or("Missing restored native classes")? else {
                return Err("Invalid restored native classes".into());
            };
            let old=classes.iter().position(|(k,_)|k=="a").ok_or("Missing primary native class")?;
            let selected=classes.iter().position(|(_,v)|v==class).ok_or("Missing restored native class")?;
            classes[old].0.clear();classes[selected].0="a".into();
        }
        let replacement=indexed(backup.required("replace")?,id)?;
        if replacement.truthy() {man.put("replace",replacement.clone())?;} else {man.delete("replace")?;}
    }
    next.update_order()?;
    next.replacement=Value::Null;
    let instant=next.team_fields.iter().find(|(k,_)|k=="config_instant_energy").is_some_and(|(_,v)|v.truthy());
    for man in &mut next.players {
        man.delete("class_exp2")?;man.delete("card_backup")?;
        if instant {man.put("energy",Value::Number(100.))?;}
    }
    next.team_fields.retain(|(k,_)|k!="formation_backup_half0" && k!="formation_backup_half1");
    *roster=next;
    Ok(())
}

/// Save the profile field cohort, combine accumulated action XP with rounded
/// playing bonuses for each loaded placement segment, then publish campaign XP.
/// Intended for one finalize_campaign phase; does not run general XP leveling,
/// cleanup or squad changes. All changes roll back if any player is malformed.
pub fn profile_position_awards(roster:&mut Capture,action_duration:f32,mode:f32,national_team:bool)
    ->Result<Vec<PositionAward>> {
    if !roster.profile {return Err("Post-match profile awards require the profile roster".into());}
    if !action_duration.is_finite() || action_duration<=0. || !mode.is_finite() {
        return Err("Invalid post-match award settings".into());
    }
    // get_play_bonus starts with duration_index=0. Unlisted action durations
    // use the first row, rather than suppressing the participation bonus.
    let bonus=rules().play_bonus.iter().find(|r|r.action_duration==action_duration)
        .map_or(rules().play_bonus[0].bonus,|r|r.bonus);
    let mut next=roster.clone();
    next.save_field_state()?;
    let mut awards=vec![];
    for id in 0..next.players.len() {
        let mut experience=vec![0_f32;13];
        if let Some(v)=next.players[id].member("class_exp2") {
            let Value::Vector(values)=v else {return Err("Invalid accumulated post-match XP".into());};
            if values.len()!=experience.len() {return Err("Invalid accumulated XP length".into());}
            for (total,v) in experience.iter_mut().zip(values) {*total+=v;}
        }
        for segment in crate::roster_history::segments(&next,id)? {
            let amount=(segment.duration*bonus).ceil();
            if let Some(index)=crate::action_progress::default_class_experience_index(
                &next.players[id],segment.placement,mode)? {
                experience[index]+=amount;
                let scouting=next.players[id].member("scouting").map(Value::number).transpose()?.unwrap_or(0.);
                if scouting<1. {next.players[id].increment("scouting_match",amount*rules().scouting_after_match)?;}
            }
        }
        if !national_team {
            if let Some(current)=next.players[id].member_mut("class_exp") {
                let Value::Vector(values)=current else {return Err("Invalid campaign XP vector".into());};
                if values.len()!=experience.len() {return Err("Invalid campaign XP length".into());}
                for (total,v) in values.iter_mut().zip(&experience) {*total+=v;}
            }
            awards.push(PositionAward {manage_id:id,experience});
        }
    }
    *roster=next;
    Ok(awards)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleanup_restores_both_native_campaign_formations_and_selected_classes() {
        let (played,observed)=crate::match_performance::tests::recorded_end();
        for side in 0..2 {
            let mut roster=played.contact_context.restarts[side].roster.clone().unwrap();
            let native=observed.contact_context.restarts[side].roster.as_ref().unwrap();
            cleanup(&mut roster).unwrap();
            assert_eq!(roster.replacement,native.replacement);
            for (id,(man,expected)) in roster.players.iter().zip(&native.players).enumerate() {
                for key in ["placement","class2","replace","class_exp2","card_backup"] {
                    assert_eq!(man.member(key),expected.member(key),"side {side}, player {id}, {key}");
                }
            }
            for key in ["order","formation_backup_half0","formation_backup_half1"] {
                let field=|r:&Capture|r.team_fields.iter().find(|(k,_)|k==key).map(|(_,v)|v.clone());
                assert_eq!(field(&roster),field(native),"side {side}: {key}");
            }
        }
    }
    #[test]
    fn post_match_positional_awards_match_every_native_profile_player() {
        let (played,observed)=crate::match_performance::tests::recorded_end();
        let side=played.contact_context.restarts.iter().position(|r|r.roster.as_ref().unwrap().profile).unwrap();
        let mut roster=played.contact_context.restarts[side].roster.clone().unwrap();
        let native=observed.contact_context.restarts[side].roster.as_ref().unwrap();
        let awards=profile_position_awards(&mut roster,played.contact_context.game.action_duration,
            played.contact_context.game.gain_class_exp.unwrap(),false).unwrap();
        assert_eq!(awards.len(),roster.players.len());
        for (id,(player,expected)) in roster.players.iter().zip(&native.players).enumerate() {
            assert_eq!(player.member("class_exp"),expected.member("class_exp"),"campaign player {id}: native positional XP");
            assert_eq!(player.member("scouting_match"),expected.member("scouting_match"),"campaign player {id}: native match scouting");
        }
        for (man,expected) in roster.active.iter().zip(&native.active) {
            assert_eq!(man.class_exp,expected.class_exp,"field action XP is saved and cleared");
        }
    }
    #[test]
    fn malformed_late_player_rolls_back_saved_action_xp_and_earlier_awards() {
        let (played,_)=crate::match_performance::tests::recorded_end();
        let mut roster=played.contact_context.restarts.iter()
            .filter_map(|r|r.roster.as_ref()).find(|r|r.profile).unwrap().clone();
        roster.players.last_mut().unwrap().put("class_exp2",Value::Vector(vec![1.])).unwrap();
        let before=serde_json::to_value(&roster).unwrap();
        assert!(profile_position_awards(&mut roster,2.,1.,false).is_err());
        assert_eq!(before,serde_json::to_value(roster).unwrap());
    }
}
