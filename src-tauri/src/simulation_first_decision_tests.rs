use super::*;
#[test]
fn ordinary_shot_reports_goalkeeper_xp_on_the_non_acting_side() {
    use crate::roster::Value;
    for blocked in [false,true] {
        let (mut c,mut s)=crate::movement::tests::skill_progress_fixture("skill_cannon_kick",1.);
        s.actor=2;s.ball=2;s.action="precision".into();s.target=[11,3];
        for (id,at) in [(2,[9,3]),(101,[11,3]),(102,[9,5]),(103,[10,0])] {
            let p=s.players.iter_mut().find(|p|p.id==id).unwrap();p.x=at[0];p.y=at[1];
            c.players.get_mut(&id).unwrap().position=at;
        }
        c.ball_position=[9,3];c.ball_reflect=None;c.game.duration=43.;
        let fields=c.restarts[0].field_counters.as_mut().unwrap();
        for key in ["kick_count","strong_kick_count"] {fields.put(key,Value::Number(0.)).unwrap();}
        fields.put("bonus_kick",Value::Number(1.)).unwrap();
        let mut rng:Snapshot=serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        rng.balanced=false;rng.low_random=0;rng.generator.words=vec![0;624];rng.generator.cursor=0;
        if blocked {rng.generator.words[0]=u32::MAX;}
        let initial=State{scene:s,draw_snapshot:rng,contact_context:c,zero_time_passes:0,sides:[0,1],
            native_ai_snapshot:None,manager_motivation:None,cup:None};
        let report=run_with_first_decision(&initial,&rules(),&FirstDecision::Play{
            actor:2,action:"precision".into(),target:[11,3],receiver:None}).unwrap();
        assert!(report.failure.is_none(),"{}",report.stop);assert_eq!(report.events.len(),1);
        let keeper=&report.state.contact_context.restarts[1].roster.as_ref().unwrap().active[0];
        let xp=if blocked {8.}else{3.};assert_eq!(keeper.class_exp[0],xp);
        assert_eq!(report.metrics[1].positional_xp,xp as f64,"Defensive XP must count during the opponent's shot");
        assert_eq!(report.metrics[0].positional_xp,if blocked {2.}else{5.});
    }
}
fn rules()->Rules {
    let policy=Options {beam_width:1,max_actions:1,replay_budget:4,results:1,..Default::default()};
    Rules {max_decisions:1,opponent:Opponent::DiagnosticPlanner,policies:[policy.clone(),policy],..Default::default()}
}
fn comparable(report:&Report)->serde_json::Value {
    let mut v=serde_json::to_value(report).unwrap();
    v.as_object_mut().unwrap().remove("replays");v.as_object_mut().unwrap().remove("warnings");v
}
#[test]
fn requested_policy_choice_matches_normal_state_events_metrics_and_rng() {
    let initial=super::tests::fixture();let rules=rules();
    let before=serde_json::to_value(&initial).unwrap();let normal=run(&initial,&rules).unwrap();
    assert_eq!(normal.events.len(),1);
    let choice=FirstDecision::from_step(&normal.events[0].step).unwrap();
    let requested=run_with_first_decision(&initial,&rules,&choice).unwrap();
    assert_eq!(requested.replays,1);assert_eq!(comparable(&requested),comparable(&normal));
    assert_eq!(requested.events[0].step.native_logic,normal.events[0].step.native_logic);
    assert_eq!(serde_json::to_value(&initial).unwrap(),before);
    assert!(requested.warnings.last().unwrap().starts_with("Counterfactual"));
}
#[test]
fn illegal_or_foreign_requests_stop_without_a_draw_or_input_mutation() {
    let initial=super::tests::fixture();let before=serde_json::to_value(&initial).unwrap();let rules=rules();
    let own=initial.scene.players.iter().find(|p|p.team==0).unwrap().id;
    let other=initial.scene.players.iter().find(|p|p.team==1).unwrap().id;
    for choice in [
        FirstDecision::Play{actor:other,action:"move".into(),target:[5,3],receiver:None},
        FirstDecision::Play{actor:own,action:"move".into(),target:[999,999],receiver:None},
        FirstDecision::Play{actor:own,action:"move".into(),target:[i32::MAX,i32::MIN],receiver:None},
        FirstDecision::Play{actor:own,action:"pass".into(),target:[5,3],receiver:Some(other)},
        FirstDecision::Restart{choice:crate::restart_decisions::Choice::Skip},
    ] {
        let report=run_with_first_decision(&initial,&rules,&choice).unwrap();
        assert!(!report.complete);assert!(report.failure.is_some());assert!(report.events.is_empty());assert_eq!(report.replays,0);
        assert_eq!(serde_json::to_value(&report.state).unwrap(),before);
        assert_eq!(serde_json::to_value(&initial).unwrap(),before);
    }
}
#[test]
fn requests_cannot_take_over_an_opponent_turn_or_finished_period() {
    let mut initial=super::tests::fixture();let choice=FirstDecision::Play{actor:1,action:"end_turn".into(),target:[0,0],receiver:None};
    initial.contact_context.restarts[0].turns_remaining=0.;initial.contact_context.restarts[1].turns_remaining=3.;
    assert!(run_with_first_decision(&initial,&rules(),&choice).err().unwrap().contains("human planning turn"));
    initial.contact_context.turn_state.as_mut().unwrap().terminated=true;
    assert!(run_with_first_decision(&initial,&rules(),&choice).err().unwrap().contains("active period"));
}
#[test]
fn restart_request_matches_the_normal_placement_transition() {
    let mut initial=super::tests::fixture();
    crate::arrangements::begin_phase(&mut initial.scene,&mut initial.contact_context,"corner",0,[11,0]).unwrap();
    let normal=run(&initial,&rules()).unwrap();assert_eq!(normal.events.len(),1);
    let choice=FirstDecision::from_step(&normal.events[0].step).unwrap();assert!(matches!(choice,FirstDecision::Restart{..}));
    let requested=run_with_first_decision(&initial,&rules(),&choice).unwrap();
    assert_eq!(comparable(&normal),comparable(&requested));
}
#[test]
fn substitution_request_keeps_the_native_pending_change_and_rng_rules() {
    let mut initial=super::tests::fixture();initial.contact_context.manual_changes_allowed=Some(true);
    let choice=crate::substitution_decisions::Choice{team:0,outgoing:1,incoming:2};
    assert!(crate::substitution_decisions::choices(&initial.contact_context,0).unwrap().contains(&choice));
    let before=serde_json::to_value(&initial).unwrap();
    let report=run_with_first_decision(&initial,&rules(),&FirstDecision::Substitute{choice:choice.clone()}).unwrap();
    assert_eq!(report.events.len(),1,"{}",report.stop);
    assert_eq!(report.events[0].step.substitution_choice,Some(choice));
    assert_eq!(serde_json::to_value(&report.state.draw_snapshot).unwrap(),before["draw_snapshot"]);
    assert_eq!(serde_json::to_value(&report.state.contact_context.campaign_generator).unwrap(),before["contact_context"]["campaign_generator"]);
    assert_eq!(serde_json::to_value(&initial).unwrap(),before);
}
#[test]
fn first_decision_payload_does_not_accept_fabricated_outcome_or_rng_fields() {
    let request=serde_json::json!({"kind":"play","actor":1,"action":"power","target":[11,3],"outcome":"Goal","draws":[[99,0]]});
    assert!(serde_json::from_value::<FirstDecision>(request).is_err());
}

#[test]
fn late_full_state_forks_resolve_clock_xp_tackle_and_energy_tradeoffs() {
    let input:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/late-first-decision.json")).unwrap();
    let initial:State=serde_json::from_value(input["state"].clone()).unwrap();
    let strategy:crate::simulation_adversarial::Strategy=serde_json::from_value(input["strategy"].clone()).unwrap();
    let mut rules=Rules{max_decisions:128,..Default::default()};strategy.configure_rules(&mut rules);
    let cross:FirstDecision=serde_json::from_value(input["original_first_decision"].clone()).unwrap();
    let dribble:FirstDecision=serde_json::from_value(input["alternative_first_decision"].clone()).unwrap();
    let before=serde_json::to_value(&initial).unwrap();
    let a=run_with_first_decision(&initial,&rules,&cross).unwrap();
    let b=run_with_first_decision(&initial,&rules,&dribble).unwrap();
    assert!(a.complete && b.complete,"{} / {}",a.stop,b.stop);
    assert!(a.failure.is_none() && b.failure.is_none());assert_eq!(a.score,[3.,3.]);assert_eq!(a.score,b.score);
    assert_eq!(a.cup_result.as_ref().unwrap().qualified,Some(0));assert_eq!(b.cup_result.as_ref().unwrap().qualified,Some(0));
    assert_eq!(a.metrics[0].tackles,b.metrics[0].tackles+1.);
    // Human club 0 is physical side 1 after halftime. Its passive XP on
    // native actions closes the apparent five-XP advantage of dribbling.
    assert_eq!(initial.sides,[1,0]);
    assert_eq!(a.metrics[0].positional_xp,44.);
    assert_eq!(a.metrics[0].positional_xp,b.metrics[0].positional_xp);
    assert_eq!(a.metrics[0].energy_spent+2.,b.metrics[0].energy_spent);
    let value=|r:&Report,w:&Objectives|r.metrics[0].utility(w,crate::cup_match::result_points(r.score,r.cup_result.as_ref(),0));
    assert!((value(&a,&Objectives::default())-value(&b,&Objectives::default())-2.2).abs()<1e-6);
    let xp=Objectives{positional_xp:50.,..Default::default()};
    assert!(value(&a,&xp)>value(&b,&xp),"Counting passive XP removes the spurious XP-heavy preference for dribbling");
    assert_eq!(serde_json::to_value(&initial).unwrap(),before);
}
