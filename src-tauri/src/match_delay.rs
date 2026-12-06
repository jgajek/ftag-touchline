//! Installed action.check_match_delay, called by setup_advance before the
//! ordinary turn switch. The booking is deterministic, not a contact roll.
use crate::{discipline::Captured,draw_forecast::Snapshot,format::Result,
    play_calculator::{Scene,point}};

pub(crate) struct Outcome {
    pub player:u32,
    pub detail:String,
    pub owner:Option<u32>,
    pub ball:[i32;2],
    pub moves:Vec<(u32,[i32;2])>,
    pub changes:Vec<crate::field_match_reload::Processed>,
}
/// Includes the native non-keeper case: surrounding your carrier entirely
/// with teammates is also delay, except beside the opponent's goal.
fn offender(s:&Scene,c:&Captured,ball:Option<u32>,team:u8)->Option<(usize,bool)> {
    let clock=c.turn_state.as_ref()?;
    if c.game.tutorial_delay_exempt || clock.terminated || c.game.duration>=clock.max_duration
        || c.restarts[team as usize].turns_remaining!=0. {return None;}
    let i=s.players.iter().position(|p|Some(p.id)==ball && p.team==team)?;
    let at=point(&s.players[i]);let goal=[if team==0 {0}else{11},3];
    let penalty=at==goal || at[0]==if team==0 {1}else{10} && (2..=4).contains(&at[1]);
    if at==goal {return Some((i,true));}
    let other=[11-goal[0],3];
    if (at[0]-other[0]).abs().max((at[1]-3).abs())<=1 {return None;}
    for x in (at[0]-1).max(1)..=(at[0]+1).min(10) {
        for y in (at[1]-1).max(0)..=(at[1]+1).min(6) {
            if !s.players.iter().rev().find(|p|!p.wall && point(p)==[x,y])
                .is_some_and(|p|p.team==team) {return None;}
        }
    }
    Some((i,penalty))
}
pub(crate) fn apply(s:&mut Scene,c:&mut Captured,rng:&mut Snapshot,raw:&mut Vec<u32>,
    campaign_raw:&mut Vec<u32>,ball:Option<u32>,team:u8)->Result<Option<Outcome>> {
    let Some((i,penalty))=offender(s,c,ball,team) else {return Ok(None);};
    if !crate::arrangements::available(s,c) {
        return Err("Timewasting booking needs captured restart formations; refresh the match".into());
    }
    let id=s.players[i].id;let name=s.players[i].name.clone();let at=point(&s.players[i]);
    let before:std::collections::BTreeMap<_,_>=s.players.iter().map(|p|(p.id,point(p))).collect();
    // Native insert_card(v=1) writes yellow directly, even if this field
    // player already has a yellow. Campaign accumulation is a separate rule.
    c.players.get_mut(&id).ok_or("Missing timewasting carrier")?.card=1;
    if let Some(r)=c.restarts[team as usize].roster.as_mut() {
        r.insert_card(id,1,0.)?;
        if let Some(stats)=r.statistics.as_mut() {
            stats.trace.increment("violation",1.)?;
            if penalty {stats.trace.increment("violation_penalti",1.)?;}
        }
    }
    for restart in &mut c.restarts {
        if let Some(stats)=restart.roster.as_mut().and_then(|r|r.statistics.as_mut()) {
            stats.trace.delete("last_pass")?;stats.trace.delete("last_action_pass")?;
        }
    }
    let mut owner=ball;
    if !penalty {
        crate::possession::reset_position(s,c,rng,raw,i,true);
        crate::possession::reset_ball(s,c)?;
        owner=None;
    }
    crate::match_notification::card(&mut c.campaign_generator,campaign_raw);
    let mut changes=vec![];
    let reloads=c.restarts.iter().filter(|r|r.roster.as_ref().and_then(|r|r.reload.as_ref()).is_some()).count();
    if reloads==1 {return Err("Incomplete timewasting squad-change capture".into());}
    if reloads==2 {
        changes.push(crate::field_match_reload::process(c,s,
            crate::field_match_reload::ProcessOptions{affected_team:1-team,card:0,injury:false},
            &mut rng.generator,raw)?);
        owner=c.restarts.iter().enumerate().find_map(|(side,r)|
            (r.ball_slot>=0).then(||side as u32*100+r.ball_slot as u32+1));
    }
    let next=if penalty {crate::penalties::begin(s,c,1-team,owner,at)?}
        else {crate::free_kicks::begin(s,c,rng,raw,1-team,at)?};
    let next=next.ok_or("Timewasting restart could not be prepared")?;
    let moves=s.players.iter().filter(|p|before.get(&p.id)!=Some(&point(p)))
        .map(|p|(p.id,point(p))).collect();
    Ok(Some(Outcome{player:id,detail:format!("Yellow card for timewasting: {name} · Concedes a {}",
        if penalty {"penalty"}else{"free kick"}),owner:next.owner,ball:next.ball,moves,changes}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->(Scene,Captured,Snapshot) {
        let (mut s,mut c)=crate::arrangements::tests::fixture();
        let r=serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        c.game.duration=44.;c.turn_state.as_mut().unwrap().max_duration=46.;
        c.restarts[0].turns_remaining=0.;c.restarts[1].turns_remaining=0.;
        let i=s.players.iter().position(|p|p.id==1).unwrap();s.players[i].x=0;s.players[i].y=3;
        s.ball=1;c.ball_position=[0,3];crate::turns::sync_ball_slots(&s,&mut c,Some(1));
        c.ball_head=false;c.turn_state.as_mut().unwrap().skip=[false;2];
        for p in &s.players {
            let n=c.players.get_mut(&p.id).unwrap();n.position=point(p);n.unavailable=false;
            n.offside=false;n.reject_ball=false;
        }
        (s,c,r)
    }
    #[test]
    fn keeper_booking_is_deterministic_and_concedes_penalty_before_period_limit() {
        let (mut s,mut c,mut r)=fixture();let before=r.clone();let mut raw=vec![];let mut campaign=vec![];
        let extra=c.turn_state.as_ref().unwrap().duration_extra;
        let f=apply(&mut s,&mut c,&mut r,&mut raw,&mut campaign,Some(1),0).unwrap().unwrap();
        assert_eq!(f.player,1);assert_eq!(c.players[&1].card,1);
        let phase=c.restarts[1].phase.as_ref().unwrap();assert_eq!(phase.kind,"penalty");assert_eq!(phase.kick_team,1);
        assert_eq!(r.generator,before.generator);assert_eq!(r.history,before.history);assert!(raw.is_empty());
        assert_eq!(campaign.len(),1,"only the card photograph consumes a campaign word");
        assert_eq!(c.turn_state.as_ref().unwrap().duration_extra,extra,"delay adds no foul stoppage time");
    }
    #[test]
    fn check_waits_for_last_point_and_skips_period_end_tutorial_and_other_possession() {
        let (s,c,_)=fixture();
        for kind in ["points","period","terminated","license","opponent","loose"] {
            let mut c=c.clone();let mut ball=Some(1);
            match kind {
                "points"=>c.restarts[0].turns_remaining=1.,
                "period"=>c.game.duration=46.,
                "terminated"=>c.turn_state.as_mut().unwrap().terminated=true,
                "license"=>c.game.tutorial_delay_exempt=true,
                "opponent"=>ball=Some(101),
                _=>ball=None,
            }
            assert!(offender(&s,&c,ball,0).is_none(),"{kind}");
        }
    }
    #[test]
    fn existing_yellow_is_not_falsely_converted_into_native_red() {
        let (mut s,mut c,mut r)=fixture();c.players.get_mut(&1).unwrap().card=1;
        apply(&mut s,&mut c,&mut r,&mut vec![],&mut vec![],Some(1),0).unwrap().unwrap();
        assert_eq!(c.players[&1].card,1);assert_eq!(c.game.teams[0].red_cards,0);
    }
    #[test]
    fn last_off_ball_move_still_books_the_carrier_and_surfaces_the_event() {
        let (mut s,mut c,r)=fixture();
        s.actor=2;s.action="move".into();s.target=[5,2];c.restarts[0].turns_remaining=1.;c.game.duration=40.;
        c.ball_hand=false;
        let f=crate::movement::forecast(&s,&r,&c).unwrap();
        assert!(f.stages.iter().any(|s|s.kind=="timewasting"&&s.actor==1));
        assert_eq!(f.contact_context.players[&1].card,1);
        assert!(f.contact_context.restarts[1].phase.as_ref().is_some_and(|p|p.kind=="penalty"));
        assert_eq!(c.players[&1].card,0,"the capture stays unchanged");
    }
    #[test]
    fn enclosed_carrier_is_delay_but_empty_or_opposing_square_and_attacking_goal_are_not() {
        let (mut s,c,_)=fixture();let original=s.players[0].clone();s.players.clear();
        for x in 4..=6 {for y in 2..=4 {let mut p=original.clone();p.id=(x*7+y) as u32;p.team=0;p.x=x;p.y=y;s.players.push(p);}}
        let id=s.players.iter().find(|p|point(p)==[5,3]).unwrap().id;
        assert!(offender(&s,&c,Some(id),0).is_some_and(|(_,penalty)|!penalty));
        s.players[0].team=1;assert!(offender(&s,&c,Some(id),0).is_none());
        s.players.remove(0);assert!(offender(&s,&c,Some(id),0).is_none());
        for p in &mut s.players {p.x+=5;}
        assert!(offender(&s,&c,Some(id),0).is_none());
    }
    #[test]
    fn full_native_roster_books_the_keeper_and_preserves_the_penalty_owner() {
        let state:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let mut s=state.scene;let mut c=state.contact_context;let mut r=state.draw_snapshot;
        c.restarts[0].turns_remaining=0.;c.restarts[1].turns_remaining=0.;
        c.game.duration=44.;c.turn_state.as_mut().unwrap().max_duration=46.;
        crate::turns::sync_ball_slots(&s,&mut c,Some(1));
        let before=r.generator.clone();
        let f=apply(&mut s,&mut c,&mut r,&mut vec![],&mut vec![],Some(1),0).unwrap().unwrap();
        assert_eq!(c.players[&1].card,1);
        let roster=c.restarts[0].roster.as_ref().unwrap();
        assert_eq!(roster.active.iter().find(|m|m.field_id==1).unwrap().card,1);
        assert_eq!(roster.statistics.as_ref().unwrap().trace.required("yellow").unwrap().number().unwrap(),1.);
        assert_eq!(roster.statistics.as_ref().unwrap().trace.required("violation_penalti").unwrap().number().unwrap(),1.);
        assert_eq!(f.owner,Some(1));assert_eq!(c.restarts[1].phase.as_ref().unwrap().kind,"penalty");
        assert_eq!(before,r.generator,"the booking and penalty setup consume no match RNG here");
    }
    #[test]
    fn search_step_reports_card_for_a_different_player_than_the_last_mover() {
        let state:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let mut s=state.scene;let mut c=state.contact_context;let r=state.draw_snapshot;
        s.actor=2;s.ball=1;c.ball_hand=false;c.ball_head=false;c.ball_position=[0,3];
        c.restarts[0].turns_remaining=1.;c.restarts[1].turns_remaining=0.;
        c.restarts[0].first_move=false;c.restarts[0].goal_kick=false;
        c.game.duration=40.;c.turn_state.as_mut().unwrap().max_duration=46.;
        c.turn_state.as_mut().unwrap().skip=[false;2];
        for p in c.players.values_mut() {p.unavailable=false;}
        crate::turns::sync_ball_slots(&s,&mut c,Some(1));
        let (_,_,next,step)=crate::turn_search::replay_human_decision(&s,&r,&c,0,
            &crate::simulation::FirstDecision::Play{actor:2,action:"move".into(),target:[1,2],receiver:None}).unwrap();
        assert!(step.events.iter().any(|e|e.contains("Yellow card for timewasting")));
        assert_eq!(step.actor,Some(2));assert_eq!(next.players[&1].card,1);
        assert_eq!(next.restarts[1].phase.as_ref().unwrap().kind,"penalty");
    }
}
