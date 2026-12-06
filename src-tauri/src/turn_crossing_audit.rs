//! Read-only, opt-in inspection of actual human Follow decision checkpoints.
//! Diagnostic replays never enter the advice cache or select match decisions.
use super::*;
use std::cell::RefCell;
#[derive(Clone,Serialize)]
pub struct Player {pub field_id:u32,pub manage_id:Option<u32>,pub name:String,pub position:[i32;2],pub class:String,pub heading:u8}
#[derive(Serialize)]
pub struct GoalRoute {pub first:Step,pub cross:Step,pub score:[f32;2]}
#[derive(Serialize)]
pub struct Frame {
    pub period:u8,pub minute:f32,pub human_side:u8,pub score:[f32;2],pub points:f32,pub selected_action:String,pub selected_player:Option<Player>,pub selected_target:[i32;2],
    pub carrier:Option<Player>,pub headers:Vec<Player>,pub reason:String,pub immediate:Option<Step>,
    pub immediate_score:Option<[f32;2]>,pub immediate_error:Option<String>,pub support_goals:Vec<GoalRoute>,pub approach_goals:Vec<GoalRoute>,
    pub diagnostic_replays:usize,
}
thread_local! {static FRAMES:RefCell<Option<Vec<Frame>>>=const {RefCell::new(None)};}
pub fn start()->Result<()> {FRAMES.with(|s|{
    let mut s=s.borrow_mut();if s.is_some() {return Err("Crossing audit already active on this thread".into());}
    *s=Some(vec![]);Ok(())
})}
pub fn take()->Result<Vec<Frame>> {FRAMES.with(|s|s.borrow_mut().take().ok_or("Crossing audit is not active".into()))}
fn player(p:&crate::play_calculator::Footballer,c:&Captured)->Player {
    Player{field_id:p.id,manage_id:c.restarts[p.team as usize].roster.as_ref().and_then(|r|r.active.iter().find(|m|m.field_id==p.id)).map(|m|m.manage_id),
        name:p.name.clone(),position:point(p),class:p.class.clone(),heading:crate::crossing::head_level(p)}
}
pub(crate) fn record(state:&crate::simulation::State,selected:&Step)->Result<()> {
    if !FRAMES.with(|s|s.borrow().is_some()) {return Ok(());}
    let frame=inspect(state,selected)?;FRAMES.with(|s|s.borrow_mut().as_mut().unwrap().push(frame));Ok(())
}
/// Probe an immediate cross and up to three support pairs, or up to three
/// approach/delivery pairs. These are conditional opportunities, not a value
/// judgment about the chosen action or proof of a better complete match.
fn inspect(state:&crate::simulation::State,selected:&Step)->Result<Frame> {
    let c=&state.contact_context;let human=crate::simulation_search::human_side(state)? as u8;
    let clock=c.turn_state.as_ref().ok_or("Missing crossing audit clock")?;
    let mut frame=Frame{period:clock.period,minute:c.game.duration+clock.duration_base,human_side:human,score:scores(c),points:c.restarts[human as usize].turns_remaining,
        selected_action:selected.action.clone(),selected_player:state.scene.players.iter().find(|p|Some(p.id)==selected.actor).map(|p|player(p,c)),selected_target:selected.target,
        carrier:None,headers:state.scene.players.iter().filter(|p|p.team==human && (crate::crossing::head_level(p)>0 || p.class=="CF")).map(|p|player(p,c)).collect(),
        reason:String::new(),immediate:None,immediate_score:None,immediate_error:None,support_goals:vec![],approach_goals:vec![],diagnostic_replays:0};
    if c.restarts.iter().any(|r|r.phase.is_some()) {frame.reason="restart".into();return Ok(frame);}
    let own=owner(&state.scene,c)?.and_then(|id|state.scene.players.iter().find(|p|p.id==id && p.team==human));
    let Some(a)=own else{frame.reason="no_human_carrier".into();return Ok(frame);};frame.carrier=Some(player(a,c));
    if c.ball_hand || c.ball_head {frame.reason="aerial_or_held_possession".into();return Ok(frame);}
    let root=Node{scene:state.scene.clone(),snapshot:state.draw_snapshot.clone(),context:c.clone(),owner:Some(a.id),steps:vec![],score:0.,stop:None,complete:false};
    let Some((target,_))=crate::crossing::flank(a) else{
        frame.reason="carrier_outside_crossing_cells".into();
        let (routes,used)=approaches(&root,human)?;frame.approach_goals=routes;frame.diagnostic_replays=used;return Ok(frame);
    };
    let mut cross=root.scene.clone();cross.actor=a.id;cross.action="cross".into();cross.target=target;cross.receiver=None;
    frame.diagnostic_replays+=1;
    let immediate=advance(&root,Decision::Play(cross),human,c);
    match immediate {
        Ok(next)=>{
            frame.immediate=next.steps.last().cloned();frame.immediate_score=Some(scores(&next.context));
            if scores(&next.context)[human as usize]>scores(c)[human as usize] {frame.reason="immediate_scoring_cross".into();return Ok(frame);}
            frame.reason="immediate_cross_not_goal".into();
        },Err(error)=>{frame.reason="immediate_cross_rejected".into();frame.immediate_error=Some(error);}
    }
    let choices=candidates_for(&root,human,false)?;let proposals=heading_review::proposals(&root,&choices,human);
    let (routes,used)=heading_review::review(&root,proposals,human,6);frame.diagnostic_replays+=used;
    for (first,end) in routes {
        frame.support_goals.push(GoalRoute{first:first.steps.last().cloned().ok_or("Missing crossing support move")?,
            cross:end.steps.last().cloned().ok_or("Missing supported cross")?,score:scores(&end.context)});
    }
    Ok(frame)
}
/// Inspect at most three legal carrier moves/deliveries into crossing cells.
/// This does not exhaust supply routes, target choices or later possessions.
fn approaches(root:&Node,human:u8)->Result<(Vec<GoalRoute>,usize)> {
    let actor=root.owner.ok_or("Missing approach carrier")?;
    let a=root.scene.players.iter().find(|p|p.id==actor).ok_or("Missing approach footballer")?;
    let mut choices=candidates_for(root,human,false)?.into_iter().filter_map(|d|match d {
        Decision::Play(s) if s.actor==actor && matches!(s.action.as_str(),"dribble"|"flankrun"|"breakin"|"feint"|"nutmeg"|"pass"|"lofted"|"longpass"|"swap")=>{
            let mut at=a.clone();at.x=s.target[0];at.y=s.target[1];crate::crossing::flank(&at).map(|(_,factor)|(factor,s))
        },_=>None,
    }).collect::<Vec<_>>();
    choices.sort_by_key(|(factor,s)|(*factor,match s.action.as_str(){"flankrun"=>0,"dribble"=>1,"pass"=>2,"longpass"=>3,"swap"=>4,_=>5},s.target));
    let mut used=0;let mut routes=vec![];let mut seen=BTreeSet::new();let mut attempted=0;
    for (_,choice) in choices {
        if !seen.insert(choice.target) {continue;}if attempted>=3 {break;}attempted+=1;
        used+=1;let Ok(first)=advance(root,Decision::Play(choice),human,&root.context) else{continue;};
        if first.stop.is_some() || first.context.ball_hand || first.context.ball_head {continue;}
        let Some(carrier)=first.scene.players.iter().find(|p|Some(p.id)==first.owner && p.team==human) else{continue;};
        let Some((target,_))=crate::crossing::flank(carrier) else{continue;};
        let mut cross=first.scene.clone();cross.actor=carrier.id;cross.action="cross".into();cross.target=target;cross.receiver=None;
        used+=1;let Ok(end)=advance(&first,Decision::Play(cross),human,&root.context) else{continue;};
        if scores(&end.context)[human as usize]>scores(&root.context)[human as usize] {
            routes.push(GoalRoute{first:first.steps.last().cloned().ok_or("Missing crossing approach")?,cross:end.steps.last().cloned().ok_or("Missing approached cross")?,score:scores(&end.context)});
        }
    }
    Ok((routes,used))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audit_is_owned_by_the_current_thread_and_never_starts_implicitly() {
        assert!(take().is_err());start().unwrap();assert!(start().is_err());assert!(take().unwrap().is_empty());assert!(take().is_err());
        start().unwrap();std::thread::spawn(||{assert!(take().is_err());start().unwrap();assert!(take().unwrap().is_empty());}).join().unwrap();
        assert!(take().unwrap().is_empty());
    }
    #[test]
    fn audit_recognizes_exact_support_and_immediate_goals_without_mutating_the_checkpoint() {
        let input:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/constructed-heading-support.json")).unwrap();
        let scene:Scene=serde_json::from_value(input["scene"].clone()).unwrap();
        let snapshot:Snapshot=serde_json::from_value(input["snapshot"].clone()).unwrap();
        let context:Captured=serde_json::from_value(input["context"].clone()).unwrap();
        let options=serde_json::from_value(input["options"].clone()).unwrap();
        let sides=if snapshot.human[0] {[0,1]}else{[1,0]};
        let mut state=crate::simulation::State{scene,draw_snapshot:snapshot,contact_context:context,zero_time_passes:0,sides,
            native_ai_snapshot:None,manager_motivation:None,cup:None};
        let frozen=crate::match_checkpoint::state_digest(&state).unwrap();
        let (_,_,_,step,_)=simulation_decision(&state.scene,&state.draw_snapshot,&state.contact_context,&options,
            &Default::default(),true,crate::simulation_manager::Policy::Tactical).unwrap();
        let frame=inspect(&state,&step).unwrap();assert!(!frame.support_goals.is_empty());assert!(frame.diagnostic_replays<=7);
        assert_eq!(frozen,crate::match_checkpoint::state_digest(&state).unwrap());
        let human=crate::simulation_search::human_side(&state).unwrap() as u8;
        let root=Node{owner:owner(&state.scene,&state.contact_context).unwrap(),scene:state.scene.clone(),snapshot:state.draw_snapshot.clone(),
            context:state.contact_context.clone(),steps:vec![],score:0.,stop:None,complete:false};
        let mut play=root.scene.clone();play.actor=110;play.action="move".into();play.target=[3,3];play.receiver=None;
        let next=advance(&root,Decision::Play(play),human,&root.context).unwrap();
        state.scene=next.scene;state.draw_snapshot=next.snapshot;state.contact_context=next.context;
        let frame=inspect(&state,&step).unwrap();assert_eq!(frame.reason,"immediate_scoring_cross");
        assert_eq!(frame.diagnostic_replays,1);assert!(frame.support_goals.is_empty());
    }
}
