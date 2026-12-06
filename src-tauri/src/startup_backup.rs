//! init_team.copy_tactic_data's ordinary (restore=false, new dst) backup.
//! Portable values preserve ordered members and value content. The native
//! VM's general shared-object identity is not represented by roster::Value.
use crate::{format::Result,roster::{Capture,Value}};
use serde::Serialize;
#[derive(Serialize)]
pub struct Replay {pub roster:Capture,pub backup_team:Value}
/// Match initialization only needs the card baselines: the immutable virtual
/// preparation base already retains the full original squad. Avoid copying a
/// second full squad just to initialize these per-player comparisons.
pub fn install_card_backups(roster:&mut Capture)->Result<()> {
    if roster.players.len()>4096 || roster.players.iter().any(|p|match p {
        Value::Object(_)=>false,
        Value::Table(_)=>p.member("card").is_some() && p.member("card_backup").is_none(),
        _=>true,
    }) {
        return Err("Invalid startup backup player collection".into());
    }
    for player in &mut roster.players {
        if let Some(card)=player.member("card").cloned() {player.put("card_backup",card)?;}
    }
    Ok(())
}
pub fn replay(roster:&Capture)->Result<Replay> {
    let order=roster.team_fields.iter().find(|(k,_)|k=="order").map(|(_,v)|v.clone()).ok_or("Missing startup backup order")?;
    let mut next=roster.clone();
    // copy(man) occurs BEFORE card_backup is installed on the source player.
    let players=next.players.iter().cloned().map(|p|(String::new(),p)).collect();
    install_card_backups(&mut next)?;
    Ok(Replay{roster:next,backup_team:Value::Object(vec![("list".into(),Value::Object(players)),("order".into(),order)])})
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->Capture {
        let state:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        state.contact_context.restarts[0].roster.clone().unwrap()
    }
    fn card(n:f32)->Value {Value::Object(vec![("card1".into(),Value::Vector(vec![n;4]))])}
    #[test]
    fn backup_precedes_source_card_baseline_and_preserves_absence_vs_null() {
        let mut r=fixture();r.players.truncate(3);
        for p in &mut r.players {p.delete("card").unwrap();p.delete("card_backup").unwrap();}
        r.players[0].put("card",card(2.)).unwrap();r.players[0].put("card_backup",card(1.)).unwrap();
        r.players[1].put("card",Value::Null).unwrap();r.players[2].put("card_backup",card(3.)).unwrap();
        let before=serde_json::to_vec(&r).unwrap();let out=replay(&r).unwrap();
        assert_eq!(out.roster.players[0].member("card_backup"),Some(&card(2.)));
        assert_eq!(out.roster.players[1].member("card_backup"),Some(&Value::Null));
        assert_eq!(out.roster.players[2].member("card_backup"),Some(&card(3.)));
        let Value::Object(players)=out.backup_team.required("list").unwrap() else{panic!()};
        assert_eq!(players[0].1.member("card_backup"),Some(&card(1.)));
        assert!(players[1].1.member("card_backup").is_none());assert_eq!(serde_json::to_vec(&r).unwrap(),before);
    }
    #[test]
    fn kickoff_baseline_distinguishes_old_and_new_yellows_after_roster_reload() {
        let mut r=fixture();r.match_id=Some("amateur".into());
        r.players[0].put("card",card(2.)).unwrap();r.players[0].delete("card_backup").unwrap();
        install_card_backups(&mut r).unwrap();
        assert!(!crate::roster::card_status(&r.players[0],"amateur").unwrap().current_yellow);
        r.players[0].put("card",card(3.)).unwrap();
        assert!(crate::roster::card_status(&r.players[0],"amateur").unwrap().current_yellow);
        assert_eq!(r.players[0].member("card_backup"),Some(&card(2.)));
    }
    #[test]
    fn malformed_roster_does_not_partly_install_baselines() {
        let mut r=fixture();r.players[0].put("card",card(2.)).unwrap();r.players.push(Value::Null);
        let before=serde_json::to_vec(&r).unwrap();assert!(install_card_backups(&mut r).is_err());
        assert_eq!(serde_json::to_vec(&r).unwrap(),before);
        r.players.pop();r.players.push(Value::Table(vec![("card".into(),card(1.))]));
        let before=serde_json::to_vec(&r).unwrap();assert!(install_card_backups(&mut r).is_err());
        assert_eq!(serde_json::to_vec(&r).unwrap(),before);
    }
}
