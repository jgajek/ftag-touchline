//! Bounded provenance and opt-in formation proposals from completed matches.
//! A proposal allocates one full trial; it never certifies health or utility.
use crate::{simulation::{Report,State},simulation_adversarial::{LineupEdit,Strategy}};
use serde::Serialize;

#[derive(Clone,Debug,Serialize)]
pub struct Evidence {
    pub event:usize,pub period:u8,pub minute:f32,pub manage_id:usize,
    pub victim:String,pub supplier:String,pub physical_side:usize,
    pub supplier_position:[i32;2],pub victim_position:[i32;2],
    pub native_width_offset:i8,pub injury_days:f32,
}
#[derive(Clone,Default,Serialize)]
pub struct Trial {
    pub evidence:Option<Evidence>,pub attempted:bool,pub complete:bool,pub selected:bool,
    pub utility:Option<f64>,pub replays:usize,pub invalid:Option<String>,pub reason:String,
}
/// Retain at most one small record, not the report or its RNG/state snapshots.
/// Pitch IDs are reused after substitutions; require a unique starting name
/// and an immediately preceding human delivery to the same recorded receiver.
pub fn capture(initial:&State,report:&Report)->Option<Evidence> {
    if !report.complete || report.metrics[0].added_injury_days<25. {return None;}
    let side=initial.sides.iter().position(|&c|c==0)?;
    let roster=initial.contact_context.restarts[side].roster.as_ref()?;
    for (index,event) in report.events.iter().enumerate() {
        for contact in &event.step.contacts {
            let days=contact.resolution.recovery_days.unwrap_or(0.);
            if !contact.resolution.injured || days<25. {continue;}
            let ids:Vec<_>=roster.players.iter().enumerate().filter(|(_,p)|
                p.member("name").and_then(|v|v.text())==Some(contact.victim_name.as_str()))
                .map(|(id,_)|id).collect();
            if ids.len()!=1 || !roster.active.iter().any(|p|p.manage_id as usize==ids[0]) {continue;}
            let previous=index.checked_sub(1).and_then(|i|report.events.get(i))?;
            let step=&previous.step;
            if previous.team!=0 || previous.period!=event.period || !matches!(step.action.as_str(),"pass"|"lofted"|"layoff"|"cross")
                || step.ball_owner_name.as_deref()!=Some(contact.victim_name.as_str())
                || step.target_player_id!=Some(contact.victim) {return None;}
            let position=|id|step.projected_positions.iter().find(|(p,_)|*p==id).map(|(_,p)|*p);
            let supplier_position=position(step.actor?)?;
            let victim_position=position(contact.victim)?;
            if supplier_position[1]==victim_position[1] || !(1..=2).contains(&event.period) {return None;}
            let physical_side=if event.period==1 {side}else{1-side};
            let native_width_offset=(supplier_position[1]-victim_position[1]).signum() as i8
                *if physical_side==0 {1}else{-1};
            return Some(Evidence {event:index,period:event.period,minute:event.minute,manage_id:ids[0],
                victim:contact.victim_name.clone(),supplier:step.name.clone(),physical_side,
                supplier_position,victim_position,native_width_offset,injury_days:days});
        }
    }
    None
}
pub fn proposal(strategy:&Strategy,evidence:&Evidence)->Option<Strategy> {
    if ![-1,1].contains(&evidence.native_width_offset) {return None;}
    let mut candidate=strategy.clone();
    if let Some(lineup)=&mut candidate.lineup {
        let player=lineup.iter_mut().find(|p|p.manage_id==evidence.manage_id)?;
        player.placement[0]+=evidence.native_width_offset as f32;
    }else{
        candidate.edits.push(LineupEdit::Move {manage_id:evidence.manage_id,offset:[evidence.native_width_offset,0]});
    }
    candidate.label.push_str(" / supplier-lane injury proposal");
    Some(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{simulation::{self,Event,Opponent,Rules},turn_search::ContactEvent};
    fn fixture()->(State,Report) {
        let state=simulation::tests::fixture();
        let mut report=simulation::run(&state,&Rules {max_decisions:1,opponent:Opponent::DiagnosticPlanner,..Default::default()}).unwrap();
        let active=&state.contact_context.restarts[0].roster.as_ref().unwrap().active[1];
        let name=state.contact_context.restarts[0].roster.as_ref().unwrap().players[active.manage_id as usize].required("name").unwrap().text().unwrap().to_string();
        let mut delivery=report.events[0].step.clone();
        delivery.actor=Some(999);delivery.name="Supplier".into();delivery.action="pass".into();
        delivery.ball_owner_name=Some(name.clone());delivery.target_player_id=Some(active.field_id);
        delivery.projected_positions=vec![(999,[7,2]),(active.field_id,[8,3])];delivery.contacts.clear();
        let mut injury=delivery.clone();injury.contacts=vec![ContactEvent {offender:101,offender_name:"Opponent".into(),
            victim:active.field_id,victim_name:name,resolution:crate::discipline::Resolution {
                injured:true,recovery_days:Some(61.),..Default::default()}}];
        let event=|team,step|Event {period:1,minute:6.,team,score:[0.,0.],rng_index:0,campaign_rng_index:0,step,native_selection_draws:vec![]};
        report.events=vec![event(0,delivery),event(1,injury)];
        report.complete=true;report.metrics[0].added_injury_days=61.;(state,report)
    }
    #[test]
    fn provenance_preserves_native_width_under_away_and_halftime_reflection() {
        for (away,half) in [(false,false),(true,false),(false,true)] {
            let (mut state,mut report)=fixture();
            if away {state.sides=[1,0];state.contact_context.restarts.swap(0,1);}
            for event in &mut report.events {
                if half {event.period=2;}
                if away||half {for (_,p) in &mut event.step.projected_positions {p[0]=11-p[0];p[1]=6-p[1];}}
            }
            let evidence=capture(&state,&report).unwrap();
            assert_eq!(evidence.native_width_offset,-1);
            assert_eq!(evidence.injury_days,61.);
        }
    }
    #[test]
    fn incomplete_ambiguous_and_unreceived_injuries_provide_no_proposal() {
        let (mut state,mut report)=fixture();
        report.complete=false;assert!(capture(&state,&report).is_none());report.complete=true;
        report.events[0].step.ball_owner_name=None;assert!(capture(&state,&report).is_none());
        let (s,r)=fixture();state=s;report=r;
        let id=capture(&state,&report).unwrap().manage_id;
        let roster=state.contact_context.restarts[0].roster.as_mut().unwrap();
        roster.players.push(roster.players[id].clone());assert!(capture(&state,&report).is_none());
        let (s,mut r)=fixture();r.metrics[0].added_injury_days=24.;assert!(capture(&s,&r).is_none());
    }
    #[test]
    fn proposal_keeps_policy_management_and_all_other_placements() {
        let (state,report)=fixture();let evidence=capture(&state,&report).unwrap();
        let strategy=Strategy {label:"Plan".into(),policy:Default::default(),objectives:Default::default(),
            management:Default::default(),talks:None,lineup:None,edits:vec![]};
        let candidate=proposal(&strategy,&evidence).unwrap();
        assert_eq!(candidate.edits,vec![LineupEdit::Move {manage_id:evidence.manage_id,offset:[-1,0]}]);
        assert_eq!(serde_json::to_value(&candidate.policy).unwrap(),serde_json::to_value(&strategy.policy).unwrap());
        assert_eq!(candidate.management,strategy.management);
        let mut fixed=strategy.clone();fixed.lineup=Some(vec![crate::simulation_adversarial::SetupPlayer {
            manage_id:evidence.manage_id,placement:[3.,8.],primary_class:None}]);
        assert_eq!(proposal(&fixed,&evidence).unwrap().lineup.unwrap()[0].placement,[2.,8.]);
        // A proposal is not a legality proof: deployment owns validation.
    }
}
