//! Candidate allocation invariants for the ordinary home/away and fatigue cases.
use super::*;
use crate::{simulation::State,turn_search::Node};

fn fixture(human:u8)->(Node,Vec<Decision>) {
    let s:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
    let mut n=Node{scene:s.scene,snapshot:s.draw_snapshot,context:s.contact_context,owner:Some(1),steps:vec![],score:0.,stop:None,complete:false};
    let template=n.scene.players[0].clone();
    n.scene.players=[(1,[5,3],30.),(2,[3,3],80.),(3,[8,2],50.),(4,[8,4],70.)].into_iter().map(|(id,at,shot)| {
        let mut p=template.clone();p.id=id;p.team=human;p.x=if human==0 {at[0]}else{11-at[0]};p.y=at[1];
        p.goalkeeper=Some(false);p.class="FW".into();p.attributes[0]=shot;p.post_condition_attributes=[0.;4];p.energy=100.;p
    }).collect();
    for r in &mut n.context.restarts {r.phase=None;r.free_kick=false;r.corner=false;r.throw_in=false;}
    n.context.ball_head=false;n.context.ball_hand=false;
    n.context.restarts[human as usize].turns_remaining=2.;
    n.context.turn_state.as_mut().unwrap().extra_points[human as usize]=1;
    let choices=[(2,"pass"),(3,"pass"),(2,"move"),(4,"pass")].map(|(receiver,action)| {
        let mut scene=n.scene.clone();scene.actor=1;scene.action=action.into();
        let p=scene.players.iter().find(|p|p.id==receiver).unwrap();scene.target=[p.x,p.y];
        Decision::Play(scene)
    }).to_vec();
    (n,choices)
}
fn signature(choices:&[Decision])->Vec<(String,u32,[i32;2])> {
    choices.iter().map(|d|match d {Decision::Play(s)=>(s.action.clone(),s.actor,s.target),_=>panic!("play fixture")}).collect()
}
#[test]
fn reallocates_only_existing_pass_slots_in_both_attack_directions() {
    for human in 0..2 {
        let (n,mut choices)=fixture(human);let before=signature(&choices);
        order(&n,human,&mut choices);let after=signature(&choices);
        assert_eq!(after[2],before[2]);assert_eq!(after[0],before[3]);assert_eq!(after[1],before[1]);
        let (mut a,mut b)=(before,after);a.sort();b.sort();assert_eq!(a,b);
    }
}
#[test]
fn uses_actual_fatigue_and_preserves_unearned_or_spent_action_contexts() {
    let (mut n,mut choices)=fixture(0);
    n.scene.players.iter_mut().find(|p|p.id==4).unwrap().energy=0.;
    order(&n,0,&mut choices);assert_eq!(signature(&choices)[0].2,[8,2]);
    let (mut n,mut choices)=fixture(0);let before=signature(&choices);
    n.context.turn_state.as_mut().unwrap().extra_points[0]=0;
    order(&n,0,&mut choices);assert_eq!(signature(&choices),before);
    n.context.turn_state.as_mut().unwrap().extra_points[0]=1;
    n.context.restarts[0].turns_remaining=1.;
    order(&n,0,&mut choices);assert_eq!(signature(&choices),before);
}
