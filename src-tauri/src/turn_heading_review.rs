//! Bounded exact move/cross review using only unused human replay budget.
use super::*;

fn carrier(root:&Node,human:u8)->Option<&crate::play_calculator::Footballer> {
    if root.context.restarts.iter().any(|r|r.phase.is_some()) || root.context.ball_hand || root.context.ball_head {return None;}
    let p=root.scene.players.iter().find(|p|Some(p.id)==root.owner && p.team==human)?;
    crate::crossing::flank(p)?;Some(p)
}
fn receiver(p:&crate::play_calculator::Footballer,at:[i32;2],a:&crate::play_calculator::Footballer)->bool {
    let front=if a.team==0 {10}else{1};let depth=if a.team==0 {front-at[0]}else{at[0]-front};
    (0..=2).contains(&depth) && (2..=4).contains(&at[1]) && (at[1]-a.y).abs()>=2
        && (depth==0 || crate::crossing::head_level(p)>0 || p.class=="CF")
}
/// Geometry ranks proposals only. Refreshed classes, occupied cells, native
/// header order and all draws are decided by exact move/cross replays.
pub(super) fn proposals(root:&Node,choices:&[Decision],human:u8)->Vec<Decision> {
    let Some(a)=carrier(root,human) else {return vec![]};
    let mut clear=vec![];let mut enter=vec![];
    for p in root.scene.players.iter().filter(|p|p.team==human && p.id!=a.id
        && (crate::crossing::head_level(p)>0 || p.class=="CF")) {
        let is_receiver=receiver(p,point(p),a);
        let moves:Vec<_>=choices.iter().filter_map(|d|match d {
            Decision::Play(s) if s.action=="move" && s.actor==p.id=>Some((d,s)),_=>None}).collect();
        if is_receiver {
            if let Some((d,s))=moves.iter().filter(|(_,s)|!receiver(p,s.target,a)).min_by_key(|(_,s)| {
                let distance=(s.target[0]-p.x).abs().max((s.target[1]-p.y).abs());
                (distance,i32::from(s.target[0]!=p.x && s.target[1]!=p.y),s.target)
            }) {
                let depth=if human==0 {10-p.x}else{p.x-1};
                clear.push(((p.y-a.y).abs(),depth,p.id,(*d).clone(),s.target));
            }
        } else if let Some((d,_))=moves.iter().filter(|(_,s)|receiver(p,s.target,a)).min_by_key(|(_,s)| {
            let depth=if human==0 {10-s.target[0]}else{s.target[0]-1};
            (depth,(s.target[0]-p.x).abs().max((s.target[1]-p.y).abs()),s.target)
        }) {enter.push((std::cmp::Reverse(crate::crossing::head_level(p)),p.id,(*d).clone()));}
    }
    clear.sort_by_key(|v|(v.0,v.1,v.2));enter.sort_by_key(|v|(v.0,v.1));
    let mut result=vec![];
    // Cover a displaced/competing early receiver and a newly available lane,
    // instead of spending all available support trials on one actor's moves.
    if let Some(c)=clear.first() {result.push(c.3.clone());}
    if let Some(e)=enter.first() {result.push(e.2.clone());}
    for c in clear.into_iter().skip(1) {if result.len()<3 {result.push(c.3);}}
    for e in enter.into_iter().skip(1) {if result.len()<3 {result.push(e.2);}}
    result
}
pub(super) fn review(root:&Node,choices:Vec<Decision>,human:u8,budget:usize)->(Vec<(Node,Node)>,usize) {
    let mut used=0;let mut routes=vec![];
    for choice in choices.into_iter().take(3) {
        if budget.saturating_sub(used)<2 {break;}
        used+=1;
        let Ok(first)=advance(root,choice,human,&root.context) else {continue};
        if first.stop.is_some() {continue;}
        let Some(a)=carrier(&first,human) else {continue};
        let Some((target,_))=crate::crossing::flank(a) else {continue};
        let mut cross=first.scene.clone();cross.actor=a.id;cross.action="cross".into();cross.target=target;cross.receiver=None;
        used+=1;
        if let Ok(end)=advance(&first,Decision::Play(cross),human,&root.context) {
            if scores(&end.context)[human as usize]>scores(&root.context)[human as usize] {routes.push((first,end));}
        }
    }
    (routes,used)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->(Node,Options) {
        let input:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/constructed-heading-support.json")).unwrap();
        let scene:Scene=serde_json::from_value(input["scene"].clone()).unwrap();
        let snapshot:Snapshot=serde_json::from_value(input["snapshot"].clone()).unwrap();
        let context:Captured=serde_json::from_value(input["context"].clone()).unwrap();
        let options=serde_json::from_value(input["options"].clone()).unwrap();
        (Node {owner:owner(&scene,&context).unwrap(),scene,snapshot,context,steps:vec![],score:0.,stop:None,complete:false},options)
    }
    #[test]
    fn exact_support_review_spends_only_available_budget_and_never_mutates_input() {
        let (root,_)=fixture();let human=root.context.active_team();
        let before=serde_json::to_value((&root.scene,&root.snapshot,&root.context)).unwrap();
        let choices=proposals(&root,&candidates_for(&root,human,false).unwrap(),human);
        assert!(!choices.is_empty());
        for budget in [0,1,2,3,6] {
            let (routes,used)=review(&root,choices.clone(),human,budget);
            assert!(used<=budget && used<=6);
            if budget<2 {assert!(routes.is_empty() && used==0);}
            if budget>=2 {assert!(!routes.is_empty());}
            for (first,end) in routes {
                assert_eq!(first.steps[0].action,"move");assert_eq!(end.steps.last().unwrap().action,"cross");
                assert!(scores(&end.context)[human as usize]>scores(&root.context)[human as usize]);
            }
            assert_eq!(serde_json::to_value((&root.scene,&root.snapshot,&root.context)).unwrap(),before);
        }
    }
    #[test]
    fn an_existing_immediate_header_remains_the_first_choice() {
        let (root,options)=fixture();let human=root.context.active_team();let mut play=root.scene.clone();
        play.actor=110;play.action="move".into();play.target=[3,3];play.receiver=None;
        let next=advance(&root,Decision::Play(play),human,&root.context).unwrap();
        let (_,_,after,step,replays)=simulation_decision(&next.scene,&next.snapshot,&next.context,&options,
            &crate::simulation::Objectives::default(),true,crate::simulation_manager::Policy::Tactical).unwrap();
        assert_eq!(step.action,"cross");assert_eq!(scores(&after)[human as usize],scores(&next.context)[human as usize]+1.);
        assert!(replays<=options.replay_budget);
    }
}
