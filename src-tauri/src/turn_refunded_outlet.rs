//! Forward-outlet allocation prior; shared native replay still decides outcomes.
use super::{Decision,Node};
pub(super) fn order(n:&Node,human:u8,choices:&mut [Decision]) {
    if n.context.ball_head || n.context.ball_hand
        || n.context.restarts.iter().any(|r|r.phase.is_some() || r.free_kick || r.corner || r.throw_in)
        || n.context.restarts[human as usize].turns_remaining<2.
        || !n.context.turn_state.as_ref().is_some_and(|t|t.extra_points[human as usize]>0) {return;}
    let Some(carrier)=n.owner.and_then(|id|n.scene.players.iter().find(|p|p.id==id && p.team==human && !p.is_goalkeeper())) else{return;};
    let goal=if human==0 {11}else{0};
    let forward=if human==0 {1}else{-1};
    let rank=|d:&Decision|->Option<f64>{
        let Decision::Play(s)=d else{return None;};
        if s.action!="pass" || s.actor!=carrier.id {return None;}
        let receiver=n.scene.players.iter().find(|p|p.team==human && !p.wall && !p.is_goalkeeper()
            && [p.x,p.y]==s.target && (p.x-carrier.x)*forward>0
            && (p.x-goal).abs().max((p.y-3).abs())<=4)?;
        Some(crate::play_calculator::effective_attributes(receiver,&n.scene.weather)[0])
    };
    // Only reorder existing ground-pass slots. No new forecasts, family slots,
    // scores, RNG rolls, fixed player IDs or hardcoded target coordinates.
    let slots=choices.iter().enumerate().filter_map(|(i,d)|matches!(d,Decision::Play(s) if s.action=="pass").then_some(i)).collect::<Vec<_>>();
    let mut passes=slots.iter().map(|&i|choices[i].clone()).collect::<Vec<_>>();
    passes.sort_by(|a,b|match (rank(a),rank(b)) {
        (Some(a),Some(b))=>b.total_cmp(&a),
        (Some(_),None)=>std::cmp::Ordering::Less,
        (None,Some(_))=>std::cmp::Ordering::Greater,
        _=>std::cmp::Ordering::Equal,
    });
    for (i,d) in slots.into_iter().zip(passes) {choices[i]=d;}
}

#[cfg(test)]
#[path="turn_refunded_outlet_tests.rs"]
mod tests;
