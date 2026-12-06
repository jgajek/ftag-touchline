//! Synthetic unlocked talk inputs over retained real-save planning squads.
//! Generic rollout metrics remain continuation deltas; preparation adds kickoff.
use ftag_editor::{editor::Session,planning_capture::Snapshot,planning_preparation,roster::Value,
    simulation_save as save,simulation_context::{MatchContext,Competition},simulation::{self,Rules,Objectives},
    simulation_search,simulation_adversarial::{Strategy,Talks},manager_motivation::Kind,
    follow_search,follow_simulation,match_policy::Policy};
use std::{io::{self,Read},path::PathBuf};
fn put(v:&mut Value,key:&str,value:Value) {
    let entries=match v {Value::Object(v)|Value::Table(v)=>v,_=>panic!("Expected collection")};
    if let Some((_,v))=entries.iter_mut().find(|(k,_)|k==key) {*v=value;}else{entries.push((key.into(),value));}
}
fn main()->Result<(),String> {
    let source=Session::open(PathBuf::from(std::env::args().nth(1).ok_or("Save path required")?))?;
    let bytes=source.save.bytes.clone();let mut raw=String::new();io::stdin().read_to_string(&mut raw).map_err(|e|e.to_string())?;
    let mut planning:Snapshot=serde_json::from_str(&raw).map_err(|e|e.to_string())?;planning.decision_inputs_version=1;
    let manager=planning.manager.as_mut().ok_or("Missing manager")?;
    put(manager,"ability",Value::Object(vec![("yell".into(),Value::Number(2.))]));
    put(manager,"reputation",Value::Vector(vec![100.]));
    let binding=planning_preparation::bind(&source,&planning)?;let mut rows=vec![];
    for human_home in [true,false] {
        let initial=save::prepare_observed_oriented_seeded_match(&binding.session,binding.teams,
            save::OpponentPreparationSeeds{action_seed:55265,global_seed:77,tour:0},
            &MatchContext{competition:Competition::Amateur,..Default::default()},true,human_home)?;
        let strategy=Strategy{label:"Kickoff Yell energy audit".into(),policy:ftag_editor::turn_search::Options{
            beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()},objectives:Default::default(),
            management:Default::default(),lineup:None,edits:vec![],talks:Some(Talks{kickoff:Some(Kind::Yell),halftime:None})};
        let prepared=simulation_search::deploy(&initial,&strategy)?;let side=simulation_search::human_side(&prepared)?;
        let debit=prepared.manager_motivation.as_ref().unwrap().boundaries[0].effects[side].squad_energy_spent;
        assert!(debit>0.);let before=ftag_editor::match_checkpoint::state_digest(&initial)?;
        let mut rules=Rules::default();strategy.configure_rules(&mut rules);
        let raw=simulation::run(&prepared,&rules)?;
        let options=simulation_search::Options{generations:1,candidates_per_generation:1,elites:1,match_budget:1};
        let search=simulation_search::optimize(std::slice::from_ref(&initial),&strategy,&rules,Objectives::default(),&options)?;
        let outcome=&search.evaluations[0].outcomes[0];let mut expected=raw.metrics[0].clone();expected.energy_spent+=debit;
        assert_eq!(serde_json::to_vec(&expected).unwrap(),serde_json::to_vec(&outcome.metrics).unwrap());
        let points=ftag_editor::cup_match::result_points(raw.score,raw.cup_result.as_ref(),0);
        assert_eq!(outcome.utility,expected.utility(&Objectives::default(),points));
        assert_eq!(outcome.benefits,expected.benefits(points));
        let plan=Policy{label:"Follow preparation evaluation".into(),policy:strategy.policy.clone(),objectives:strategy.objectives,management:strategy.management};
        let direct=follow_simulation::run(&prepared,&rules,&plan,Objectives::default(),true)?;
        let mut evaluator=follow_search::Evaluator::default();let mut matches=0;
        let follow=evaluator.evaluate(std::slice::from_ref(&initial),strategy.clone(),0,&rules,&Objectives::default(),&mut matches,10)?;
        let follow_outcome=&follow.outcomes[0];let mut expected_follow=direct.game.metrics[0].clone();expected_follow.energy_spent+=debit;
        assert_eq!(serde_json::to_vec(&expected_follow).unwrap(),serde_json::to_vec(&follow_outcome.metrics).unwrap());
        let work=matches;
        let warm=evaluator.evaluate(std::slice::from_ref(&initial),strategy,0,&rules,&Objectives::default(),&mut matches,10)?;
        assert_eq!(serde_json::to_vec(&warm.outcomes[0].metrics).unwrap(),serde_json::to_vec(&follow_outcome.metrics).unwrap());
        assert_eq!(matches,work);assert_eq!(before,ftag_editor::match_checkpoint::state_digest(&initial)?);
        rows.push(serde_json::json!({"human_home":human_home,"kickoff_energy_debit":debit,
            "raw_rollout_energy":raw.metrics[0].energy_spent,"preparation_energy":outcome.metrics.energy_spent,
            "simulation_complete":raw.complete,"simulation_failure":raw.failure,"follow_complete":direct.game.complete,
            "follow_failure":direct.game.failure,"warm_reuse_no_double_charge":true,"work_units":work,
            "all_other_metrics_exact":true,"utility_and_benefits_recomputed":true}));
    }
    assert_eq!(source.save.bytes,bytes);
    assert!(rows.iter().any(|row|row["simulation_complete"]==true));
    assert!(rows.iter().any(|row|row["follow_complete"]==true));
    println!("{}",serde_json::json!({"rows":rows,"synthetic_unlocked_account":true,"source_save_unchanged":true,
        "new_native_paid_talk_parity_claimed":false}));Ok(())
}
