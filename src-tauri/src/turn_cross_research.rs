//! Cross recipient tags are display metadata, not distinct aerial decisions.
use super::*;
fn fixture()->Node {
    let v:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/constructed-heading-support.json")).unwrap();
    let scene:Scene=serde_json::from_value(v["scene"].clone()).unwrap();
    let context:Captured=serde_json::from_value(v["context"].clone()).unwrap();
    Node {owner:owner(&scene,&context).unwrap(),scene,context,
        snapshot:serde_json::from_value(v["snapshot"].clone()).unwrap(),
        steps:vec![],score:0.,stop:None,complete:false}
}
fn continuation(n:&Node)->serde_json::Value {
    let mut scene=n.scene.clone();scene.receiver=None;
    let mut steps=serde_json::to_value(&n.steps).unwrap();
    for step in steps.as_array_mut().unwrap() {
        for key in ["receiver","receiver_name","target_player_id","target_player_name","target_player_position"] {
            step.as_object_mut().unwrap().remove(key);
        }
    }
    serde_json::json!({"scene":scene,"snapshot":n.snapshot,"context":n.context,
        "owner":n.owner,"steps":steps,"score":n.score,"stop":n.stop,"complete":n.complete})
}
#[test]
fn receiver_tags_preserve_full_cross_continuations_across_rng_offsets() {
    let mut root=fixture();let human=root.context.active_team();
    let carrier=root.owner.unwrap();let actor=root.scene.players.iter().find(|p|p.id==carrier).unwrap();
    let (target,_)=crate::crossing::flank(actor).unwrap();
    let ids:Vec<_>=root.scene.players.iter().filter(|p|p.team==human && p.id!=carrier && !p.wall).map(|p|p.id).collect();
    assert_eq!(ids.len(),10);
    let mut outcomes=BTreeSet::new();
    for _ in 0..24 {
        let mut cross=root.scene.clone();cross.actor=carrier;cross.action="cross".into();cross.target=target;cross.receiver=None;
        let original=serde_json::to_value((&root.scene,&root.context,&root.snapshot)).unwrap();
        let baseline=advance(&root,Decision::Play(cross.clone()),human,&root.context).unwrap();
        outcomes.insert(baseline.steps[0].outcome.clone());
        for id in &ids {
            cross.receiver=Some(*id);
            assert!(crate::play_calculator::legal(&cross).unwrap());
            let tagged=advance(&root,Decision::Play(cross.clone()),human,&root.context).unwrap();
            assert_eq!(tagged.steps[0].receiver,Some(*id));
            assert_eq!(tagged.steps[0].native_logic,baseline.steps[0].native_logic);
            assert_eq!(continuation(&tagged),continuation(&baseline));
        }
        assert_eq!(serde_json::to_value((&root.scene,&root.context,&root.snapshot)).unwrap(),original);
        root.snapshot.generator.next();
    }
    assert!(outcomes.len()>1,"Cover multiple cross outcomes");
}
#[test]
fn canonical_cross_generation_keeps_the_automatic_delivery() {
    let root=fixture();let human=root.context.active_team();
    let choices=play_candidates_for(&root,human,false);
    let crosses:Vec<_>=choices.iter().filter(|s|s.action=="cross").collect();
    assert!(!crosses.is_empty());
    let canonical:Vec<_>=crosses.iter().filter(|s|s.receiver.is_none()).collect();
    assert_eq!(canonical.len(),1);
    assert_eq!(crosses.len(),if cfg!(feature="canonical-crosses") {1} else {11});
}

#[test]
fn legality_cache_preserves_the_entire_ordered_candidate_stream_and_input() {
    let base=fixture();let human=base.context.active_team();
    let mut total_crosses=0;
    for variant in 0..8 {
        let mut root=base.clone();
        match variant {
            1=>root.context.restarts[human as usize].turns_remaining=0.,
            2=>root.context.restarts[human as usize].first_move=true,
            3=>root.context.ball_head=true,
            4=>root.context.ball_hand=true,
            5=>root.context.restarts[human as usize].free_kick=true,
            6=>root.scene.players.iter_mut().filter(|p|p.team==human).for_each(|p|p.energy=1.),
            7=>root.context.players.get_mut(&root.owner.unwrap()).unwrap().card=2,
            _=>{}
        }
        let before=serde_json::to_value((&root.scene,&root.context,&root.snapshot)).unwrap();
        for tactical in [false,true] {
            let old=play_candidates_with_cross_policy::<false,false>(&root,human,tactical);
            let cached=play_candidates_with_cross_policy::<true,false>(&root,human,tactical);
            total_crosses+=old.iter().filter(|s|s.action=="cross").count();
            assert_eq!(serde_json::to_value(&cached).unwrap(),serde_json::to_value(&old).unwrap(),"variant {variant}, tactical {tactical}");
            let shared:Vec<_>=play_choices_with_cross_policy::<true,false,true>(&root,human,tactical).into_iter().map(Decision::into_play).collect();
            assert_eq!(serde_json::to_value(&shared).unwrap(),serde_json::to_value(&old).unwrap(),"shared variant {variant}, tactical {tactical}");
        }
        assert_eq!(serde_json::to_value((&root.scene,&root.context,&root.snapshot)).unwrap(),before);
    }
    assert!(total_crosses>=22,"Exercise repeated receiver tags in both generation modes");
}

#[test]
fn shared_crosses_keep_distinct_tags_and_detach_before_mutation() {
    let root=fixture();let human=root.context.active_team();
    let choices=play_choices_with_cross_policy::<true,false,true>(&root,human,false);
    let shared:Vec<_>=choices.iter().filter_map(|d|match d {
        Decision::SharedCross{scene,receiver}=>Some((scene,receiver)),_=>None}).collect();
    assert_eq!(shared.len(),11);
    for (scene,_) in &shared {assert!(std::rc::Rc::ptr_eq(scene,shared[0].0));}
    let expected=serde_json::to_value(shared[0].0.as_ref()).unwrap();
    let mut first=materialize_cross(std::rc::Rc::clone(shared[0].0),*shared[0].1);
    first.players[0].x=99;first.players[0].name="Detached".into();first.receiver=Some(u32::MAX);
    for (scene,_) in &shared {assert_eq!(serde_json::to_value(scene.as_ref()).unwrap(),expected);}
    let tags:BTreeSet<_>=shared.iter().map(|(_,r)|**r).collect();assert_eq!(tags.len(),11);
}
#[test]
fn shared_and_owned_cross_replays_preserve_all_metadata_and_native_resets() {
    let mut root=fixture();let human=root.context.active_team();
    for _ in 0..4 {
        let choices=play_choices_with_cross_policy::<true,false,true>(&root,human,false);
        let crosses:Vec<_>=choices.into_iter().filter(|d|matches!(d,Decision::SharedCross{..})).collect();
        assert_eq!(crosses.len(),11);
        for d in crosses {
            let owned=d.clone().into_play();
            let a=advance(&root,d,human,&root.context).unwrap();
            let b=advance(&root,Decision::Play(owned),human,&root.context).unwrap();
            assert_eq!(serde_json::to_value((&a.scene,&a.snapshot,&a.context,&a.steps,a.owner,a.score,a.stop,a.complete)).unwrap(),
                serde_json::to_value((&b.scene,&b.snapshot,&b.context,&b.steps,b.owner,b.score,b.stop,b.complete)).unwrap());
            assert_eq!(a.steps[0].native_logic,b.steps[0].native_logic);
        }
        root.snapshot.generator.next();
    }
}
