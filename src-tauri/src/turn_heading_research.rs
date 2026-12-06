//! Research witness finder; no production search behavior is changed here.
use super::*;

fn follows_to_goal(root:&Node,options:&Options)->Result<(bool,Vec<Step>)> {
    let human=root.context.active_team();let mut current=root.clone();let mut steps=vec![];
    for _ in 0..10 {
        if stop(&current.context,human).is_some() {return Ok((false,steps));}
        let (scene,snapshot,context,step,_)=simulation_decision(&current.scene,&current.snapshot,&current.context,
            options,&crate::simulation::Objectives::default(),true,crate::simulation_manager::Policy::Tactical)?;
        steps.push(step);
        if scores(&context)[human as usize]>scores(&root.context)[human as usize] {return Ok((true,steps));}
        current=Node {owner:owner(&scene,&context)?,scene,snapshot,context,steps:vec![],score:0.,stop:None,complete:false};
    }
    Err("Ten-decision scan limit".into())
}

#[test]
fn constructed_support_clearance_has_a_legal_known_rng_goal() {
    let input:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/constructed-heading-support.json")).unwrap();
    let scene:Scene=serde_json::from_value(input["scene"].clone()).unwrap();
    let snapshot:Snapshot=serde_json::from_value(input["snapshot"].clone()).unwrap();
    let context:Captured=serde_json::from_value(input["context"].clone()).unwrap();
    let options:Options=serde_json::from_value(input["options"].clone()).unwrap();
    let human=context.active_team();let root=Node {owner:owner(&scene,&context).unwrap(),scene,snapshot,context,
        steps:vec![],score:0.,stop:None,complete:false};
    let original=serde_json::to_value((&root.scene,&root.snapshot,&root.context)).unwrap();
    let mut known=root.clone();
    for step in input["known_goal_steps"].as_array().unwrap() {
        let mut play=known.scene.clone();play.actor=step["actor"].as_u64().unwrap() as u32;
        play.action=step["action"].as_str().unwrap().into();play.target=serde_json::from_value(step["target"].clone()).unwrap();play.receiver=None;
        known=advance(&known,Decision::Play(play),human,&root.context).unwrap();
    }
    assert_eq!(scores(&known.context)[human as usize],scores(&root.context)[human as usize]+1.);
    let (scored,_)=follows_to_goal(&root,&options).unwrap();
    assert_eq!(scored,cfg!(feature="heading-support-review"));
    let (_,_,_,_,replays)=simulation_decision(&root.scene,&root.snapshot,&root.context,&options,
        &crate::simulation::Objectives::default(),true,crate::simulation_manager::Policy::Tactical).unwrap();
    assert!(replays<=options.replay_budget);
    assert_eq!(serde_json::to_value((&root.scene,&root.snapshot,&root.context)).unwrap(),original);
}

#[test]
#[ignore="Research scan requires the generated portable cross checkpoint"]
fn find_constructed_move_cross_missed_by_small_policy() {
    let directory=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("test-output");
    let input:serde_json::Value=serde_json::from_slice(&std::fs::read(directory.join("heading-elche-cross-checkpoint.json")).unwrap()).unwrap();
    let state:crate::simulation::State=serde_json::from_value(input["state"].clone()).unwrap();
    let strategy:crate::simulation_adversarial::Strategy=serde_json::from_value(input["strategy"].clone()).unwrap();
    let human=state.contact_context.active_team();
    let root=Node {scene:state.scene,snapshot:state.draw_snapshot,context:state.contact_context,
        owner:None,steps:vec![],score:0.,stop:None,complete:false};
    let mut root=Node {owner:owner(&root.scene,&root.context).unwrap(),..root};
    // The source has two actions left. This constructed standard three-action
    // variant lets one legal move generate a two-action regression checkpoint;
    // it is not asserted to be a recorded or replayed native-game position.
    root.context.restarts[human as usize].turns_remaining=3.;
    let headings:Vec<_>=root.scene.players.iter().filter(|p|p.team==human && (crate::crossing::head_level(p)>0 || p.class=="CF"))
        .map(|p|(p.id,point(p))).collect();
    let mut scored_routes=0;let mut checked=0;
    for (header,original) in headings {
        for away in candidates_for(&root,human,false).unwrap().into_iter().filter(|d|
            matches!(d,Decision::Play(s) if s.action=="move" && s.actor==header)) {
            let Ok(mut changed)=advance(&root,away,human,&root.context) else {continue};
            if changed.stop.is_some() {continue;}
            let preparation=changed.steps.clone();changed.steps.clear();changed.score=0.;
            let mut back=changed.scene.clone();back.actor=header;back.action="move".into();back.target=original;back.receiver=None;
            let Ok(returned)=advance(&changed,Decision::Play(back),human,&changed.context) else {continue};
            if returned.stop.is_some() {continue;}
            for cross in candidates_for(&returned,human,false).unwrap().into_iter().filter(|d|
                matches!(d,Decision::Play(s) if s.action=="cross")) {
                let Ok(goal)=advance(&returned,cross,human,&changed.context) else {continue};
                if scores(&goal.context)[human as usize]<=scores(&changed.context)[human as usize] {continue;}
                scored_routes+=1;
                if candidates_for(&changed,human,false).unwrap().into_iter().filter(|d|
                    matches!(d,Decision::Play(s) if s.action=="cross")).any(|d|
                    advance(&changed,d,human,&changed.context).is_ok_and(|n|scores(&n.context)[human as usize]>scores(&changed.context)[human as usize])) {continue;}
                let Ok((baseline_scored,baseline_steps))=follows_to_goal(&changed,&strategy.policy) else {continue};
                checked+=1;
                if baseline_scored {continue;}
                let fixture=serde_json::json!({"scene":changed.scene,"snapshot":changed.snapshot,"context":changed.context,
                    "options":strategy.policy,"native_ai_snapshot":state.native_ai_snapshot,"source_preparation":preparation,
                    "known_goal_steps":goal.steps,"baseline_steps":baseline_steps,
                    "constructed_turn_allowance":3,
                    "scope":"Constructed three-action variant of the portable Elche minute-76 checkpoint followed by one legal support move; not an observed or fully replayed match position"});
                std::fs::write(directory.join("heading-coverage-missed-checkpoint.json"),serde_json::to_vec_pretty(&fixture).unwrap()).unwrap();
                println!("{}",serde_json::json!({"header":header,"scored_routes":scored_routes,"checked":checked,
                    "goal_steps":goal.steps.iter().map(|s|(&s.action,s.target)).collect::<Vec<_>>(),
                    "baseline":fixture["baseline_steps"].as_array().unwrap().iter().map(|s|s["action"].clone()).collect::<Vec<_>>()}));
                return;
            }
        }
    }
    panic!("No missed route found: {scored_routes} known scoring routes, {checked} normal-policy checks");
}
