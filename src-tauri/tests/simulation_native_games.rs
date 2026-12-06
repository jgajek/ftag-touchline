//! Opt-in save-derived native-opponent exhibitions. Original saves are read-only.
use ftag_editor::{editor::Session,simulation::{self,Rules},simulation_save,turn_search::Options};
#[test]
fn native_exhibitions_finish_and_resume_with_exact_rng_and_credited_goals(){
    let Some(root)=std::env::var_os("FTAG_TEST_SAVES") else{return;};
    let fixture:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/kickoff-scoring-search.json")).unwrap();
    let snapshot=serde_json::from_value(fixture["snapshot"].clone()).unwrap();
    let campaign=serde_json::from_value(fixture["context"]["campaign_generator"].clone()).unwrap();
    let policy=Options{beam_width:1,max_actions:1,replay_budget:24,results:1,..Default::default()};
    let rules=Rules{max_decisions:1500,policies:[policy.clone(),policy],..Default::default()};
    let mut games=0;
    let mut resumed=false;
    let mut incomplete=vec![];
    for entry in std::fs::read_dir(root).unwrap().flatten(){
        let name=entry.file_name().to_string_lossy().into_owned();
        if !name.contains("single_")||name.contains('.') {continue;}
        let path=entry.path();let original=std::fs::read(&path).unwrap();
        let session=Session::open(path.clone()).unwrap();
        if session.save.version<15 {continue;}
        let clubs=simulation_save::clubs(&session).unwrap();
        assert!(clubs.len()>=4);
        for (pair,adapt) in [([clubs[0].id,clubs[1].id],true),([clubs[clubs.len()-1].id,clubs[clubs.len()/2].id],false)]{
            let mut state=simulation_save::prepare(&session,pair,&snapshot,&campaign,adapt).unwrap();
            state.native_ai_snapshot=Some(ftag_editor::native_ai::Snapshot{
                generator:ftag_editor::draw_forecast::Generator::from_native_seed(42+games as u32),
                teams:[Default::default(),ftag_editor::native_ai::TeamSnapshot{automatic:true,..Default::default()}],
                continuation_complete:true,warnings:vec![],
            });
            for side in 0..2 {
                let roster = state.contact_context.restarts[side].roster.as_ref().unwrap();
                assert_eq!(roster.human, side == 0);
                assert_eq!(roster.automatic, side == 1);
                assert!(roster.local);
            }
            assert_eq!(state.contact_context.penalty_manager_dispatch, Some(false));
            let before=serde_json::to_value(&state).unwrap();
            let start=std::time::Instant::now();
            let report=simulation::run(&state,&rules).unwrap();
            eprintln!("{name} {pair:?}, adapt={adapt}, {} decisions in {} ms: {}, score {:?}",report.decisions,start.elapsed().as_millis(),report.stop,report.score);
            if report.complete {
                assert!(report.events.iter().any(|e|e.team==1&&!e.native_selection_draws.is_empty()));
                assert_eq!(report.state.contact_context.turn_state.as_ref().unwrap().period,2);
            } else {
                incomplete.push(format!("{name} {pair:?}: {} after {} decisions",report.stop,report.decisions));
            }
            for side in 0..2{
                assert_eq!(report.state.draw_snapshot.human[side],report.state.sides[side]==0);
                assert_eq!(report.metrics[side].goals_scored,report.score[side] as f64);
            }
            if report.complete && !resumed {
                let first=simulation::run(&state,&Rules{max_decisions:17,..rules.clone()}).unwrap();
                let second=simulation::run(&first.state,&rules).unwrap();
                assert!(second.complete,"{}",second.stop);
                assert_eq!(serde_json::to_value(&report.state).unwrap(),serde_json::to_value(&second.state).unwrap());
                resumed=true;
            }
            assert_eq!(serde_json::to_value(&state).unwrap(),before);
            assert_eq!(std::fs::read(&path).unwrap(),original);
            games+=1;
        }
    }
    assert!(games>0,"No modern campaigns found");
    assert!(incomplete.is_empty(),"{} of {games} exhibitions incomplete:\n{}",incomplete.len(),incomplete.join("\n"));
}
