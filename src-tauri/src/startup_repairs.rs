//! init_team.teamRepairs2's existing-player path before field initialization.
//! A required fixupFootballer callback stays incomplete until generated-player
//! mechanics exist; it never returns a partially repaired squad as complete.
use crate::{format::Result,roster::{Capture,Value,card_status}};
use serde::Serialize;
#[derive(Clone,Serialize)]
pub struct Slot {pub slot:usize,pub initial:usize,pub reason:u8,pub candidate:Option<usize>}
#[derive(Serialize)]
pub struct Replay {
    pub slots:Vec<Slot>,pub requires_generated_players:Vec<usize>,pub complete:bool,
    pub roster:Option<Capture>,
}
/// `main_size` is campaign.def.managerMain.teams.size_main (11 in the installed
/// rules). Only the first min(main_size, len(team.order)) slots are processed.
/// Injury-recovery presence overrides suspension-recovery in the reason code.
pub fn replay(roster:&Capture,main_size:usize)->Result<Replay> {
    if main_size==0 || main_size>64 || roster.players.len()>4096 {return Err("Invalid native kickoff repair size".into());}
    let competition=roster.match_id.as_deref().ok_or("Missing kickoff repair competition")?;
    let order=roster.team_fields.iter().find(|(k,_)|k=="order").map(|(_,v)|v).ok_or("Missing kickoff repair order")?;
    let Value::Vector(order)=order else{return Err("Invalid kickoff repair order".into());};
    if order.len()>roster.players.len() || order.iter().enumerate().any(|(i,n)|!n.is_finite() || n.fract()!=0. || *n<0. || *n>=roster.players.len() as f32 || order[..i].contains(n)) {
        return Err("Invalid or ambiguous kickoff repair order".into());
    }
    let mut slots=vec![];
    for (slot,id) in order.iter().take(main_size).enumerate() {
        let initial=*id as usize;let man=&roster.players[initial];
        let mut reason=if card_status(man,competition)?.recovery!=0. {2}else{0};
        if man.member("trauma_recover").is_some_and(Value::truthy) {reason=1;}
        slots.push(Slot{slot,initial,reason,candidate:None});
    }
    let mut next=roster.clone();
    for slot in slots.iter_mut().filter(|s|s.reason>0) {
        if let Some(candidate)=next.find_replacement(slot.initial,false,true)? {
            let a=next.players[slot.initial].placement()?;let b=next.players[candidate.index].placement()?;
            next.players[slot.initial].put("placement",Value::Vector(b.to_vec()))?;
            next.players[candidate.index].put("placement",Value::Vector(a.to_vec()))?;
            slot.candidate=Some(candidate.index);
        }
    }
    let requires_generated_players=slots.iter().filter(|s|s.reason>0 && s.candidate.is_none()).map(|s|s.slot).collect::<Vec<_>>();
    if !requires_generated_players.is_empty() {return Ok(Replay{slots,requires_generated_players,complete:false,roster:None});}
    // Native order matters: collision repair follows updateOrder, so do not
    // silently re-sort again after any collision moves.
    next.update_order()?;crate::opponent_preparation::fix_collisions(&mut next)?;
    Ok(Replay{slots,requires_generated_players,complete:true,roster:Some(next)})
}
/// Remaining kickoff squad callbacks after teamRepairs2. Formation backups
/// use campaign player order, not the sorted eleven-player field order.
pub fn prepare_existing(roster:&Capture,main_size:usize)->Result<Replay> {
    roster.limited_formation.ok_or("Missing kickoff limited-formation setting")?;
    let mut result=replay(roster,main_size)?;
    if let Some(next)=&mut result.roster {
        recover_existing(next)?;
    }
    Ok(result)
}
/// Called only after repair notifications have completed (or their no-message
/// branch has been established). Does not rerun squad repairs.
pub(crate) fn recover_existing(next:&mut Capture)->Result<()> {
    let limited=next.limited_formation.ok_or("Missing kickoff limited-formation setting")?;
    next.recover_placement_at(-2.)?;
    if limited {
            let value=Value::Object(next.players.iter().map(|p|Ok((String::new(),Value::Vector(p.placement()?.to_vec())))).collect::<Result<Vec<_>>>()?);
            if let Some((_,v))=next.team_fields.iter_mut().find(|(k,_)|k=="formation_backup_half0") {*v=value;}
            else {next.team_fields.push(("formation_backup_half0".into(),value));}
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->Capture {
        let s:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/specialist-kickoff.json")).unwrap();
        let mut c=s.contact_context.restarts[0].roster.clone().unwrap();
        c.match_id=Some("amateur".into());c.nationality=Some(crate::roster::NationalityRules{minimum_native:None,formation_enabled:None});
        c.players=(0..14).map(|i|Value::Object(vec![("placement".into(),Value::Vector(if i<11 {vec![(i%7) as f32,(1+i/7) as f32]}else{vec![(i-11) as f32,-1.]})),
            ("class".into(),Value::Number(1.)),("param".into(),Value::Vector(vec![10.;4])),("nation".into(),Value::Text("poland".into()))])).collect();
        c.team_fields.retain(|(k,_)|k!="order");c.team_fields.push(("order".into(),Value::Vector((0..14).map(|n|n as f32).collect())));c
    }
    #[test]
    fn sequential_repairs_do_not_reuse_a_player_promoted_to_the_field() {
        let mut c=fixture();for i in [0,1] {c.players[i].put("trauma_recover",Value::Number(1.)).unwrap();c.players[i].put("trauma",Value::Number(1.)).unwrap();}
        let before=serde_json::to_value(&c).unwrap();let r=replay(&c,11).unwrap();assert!(r.complete);
        assert_eq!(r.slots[0].candidate,Some(11));assert_eq!(r.slots[1].candidate,Some(12));
        assert_eq!(r.roster.unwrap().players[11].placement().unwrap(),[0.,1.]);assert_eq!(serde_json::to_value(&c).unwrap(),before);
    }
    #[test]
    fn deferred_card_recovery_counts_and_injury_reason_takes_precedence() {
        let mut c=fixture();c.players[0].put("card",Value::Object(vec![("recover".into(),Value::Vector(vec![-1.;4]))])).unwrap();
        let r=replay(&c,11).unwrap();assert_eq!(r.slots[0].reason,2);assert!(r.slots[0].candidate.is_some());
        c.players[0].put("trauma_recover",Value::Number(1.)).unwrap();assert_eq!(replay(&c,11).unwrap().slots[0].reason,1);
    }
    #[test]
    fn unavailable_generated_player_callback_never_exposes_a_partial_squad() {
        let mut c=fixture();for man in &mut c.players {man.put("trauma_recover",Value::Number(1.)).unwrap();man.put("trauma",Value::Number(1.)).unwrap();}
        let r=replay(&c,11).unwrap();assert!(!r.complete && r.roster.is_none());assert_eq!(r.requires_generated_players.len(),11);
    }
    #[test]
    fn secondary_reserve_rows_are_available_but_duplicate_order_is_invalid() {
        let mut c=fixture();c.players[0].put("trauma_recover",Value::Number(1.)).unwrap();c.players[0].put("trauma",Value::Number(1.)).unwrap();
        c.players[11].put("placement",Value::Vector(vec![0.,-2.])).unwrap();assert_eq!(replay(&c,11).unwrap().slots[0].candidate,Some(11));
        c.team_fields.iter_mut().find(|(k,_)|k=="order").unwrap().1=Value::Vector(vec![0.,0.]);assert!(replay(&c,11).is_err());
    }
    #[test]
    fn kickoff_moves_banned_bench_players_to_reserves_and_backs_up_recovered_positions() {
        let mut c=fixture();c.limited_formation=Some(true);
        c.players[11].put("card",Value::Object(vec![("recover".into(),Value::Vector(vec![1.;4]))])).unwrap();
        c.players[13].put("placement",Value::Vector(vec![7.,-2.])).unwrap();
        let r=prepare_existing(&c,11).unwrap();let next=r.roster.unwrap();
        assert_eq!(next.players[11].placement().unwrap(),[0.,-2.]);assert_eq!(next.players[13].placement().unwrap(),[1.,-2.]);
        assert_eq!(next.players[12].placement().unwrap(),[1.,-1.]);
        let backup=next.team_fields.iter().find(|(k,_)|k=="formation_backup_half0").unwrap();
        let Value::Object(values)=&backup.1 else{panic!()};
        assert_eq!(values[11].1,Value::Vector(vec![0.,-2.]));assert_eq!(values.len(),14);
        assert_eq!(c.players[11].placement().unwrap(),[0.,-1.]);
    }
    #[test]
    fn kickoff_backup_requires_a_captured_setting_and_preserves_legacy_default_row() {
        let mut c=fixture();c.limited_formation=None;assert!(prepare_existing(&c,11).is_err());
        c.limited_formation=Some(false);c.players[11].put("card",Value::Object(vec![("recover".into(),Value::Vector(vec![1.;4]))])).unwrap();
        let mut legacy=c.clone();legacy.recover_placement().unwrap();assert_eq!(legacy.players[11].placement().unwrap()[1],-1.);
        assert_eq!(prepare_existing(&c,11).unwrap().roster.unwrap().players[11].placement().unwrap()[1],-2.);
        assert!(c.recover_placement_at(f32::NAN).is_err());
    }
}
