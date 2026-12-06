//! Opt-in save-context regression. Never writes or normalizes the source save.
use ftag_editor::{editor::Session, simulation::{self, Rules}, simulation_save::{self, Preparation}, turn_search};

#[test]
fn campaign_settings_reach_field_initialization_and_full_match_resume() {
    let Some(root) = std::env::var_os("FTAG_TEST_SAVES") else { return; };
    let mut paths = std::fs::read_dir(root).unwrap().flatten().map(|e| e.path())
        .filter(|p| { let n=p.file_name().unwrap().to_string_lossy(); n.contains("single_") && !n.contains('.') })
        .collect::<Vec<_>>();
    paths.sort();
    let fixture: serde_json::Value = serde_json::from_str(include_str!("../../tests/fixtures/kickoff-scoring-search.json")).unwrap();
    let draws: ftag_editor::draw_forecast::Snapshot = serde_json::from_value(fixture["snapshot"].clone()).unwrap();
    let campaign = serde_json::from_value(fixture["context"]["campaign_generator"].clone()).unwrap();
    let mut exercised = false;
    for path in paths {
        let bytes = std::fs::read(&path).unwrap();
        let session = Session::open(path.clone()).unwrap();
        if session.save.version < 15 { continue; }
        let clubs = simulation_save::clubs(&session).unwrap();
        let teams = [clubs[0].id, clubs[1].id];
        let settings = simulation_save::campaign_settings(&session).unwrap();
        let mut state = simulation_save::prepare_with_campaign_settings(&session, teams, &draws, &campaign, Preparation::OpponentAware).unwrap();
        assert_eq!(state.scene.genius_factor, settings.giftedness as f64);
        assert_eq!(state.contact_context.game.action_duration, settings.action_duration);
        assert_eq!(state.draw_snapshot.low_random, settings.low_random);
        assert_eq!(state.draw_snapshot.balanced, settings.even_rng);
        assert_eq!(serde_json::to_value(&state.draw_snapshot.generator).unwrap(), serde_json::to_value(&draws.generator).unwrap());
        assert_eq!(state.draw_snapshot.history, draws.history);
        assert_eq!(serde_json::to_value(&state.contact_context.campaign_generator).unwrap(), serde_json::to_value(&campaign).unwrap());
        let exhibition = simulation_save::prepare(&session, teams, &draws, &campaign, true).unwrap();
        assert_eq!(exhibition.scene.genius_factor, 3.);
        assert_eq!(exhibition.contact_context.game.action_duration, 2.);
        if settings.giftedness != 3. {
            assert_ne!(serde_json::to_value(&state.scene.players).unwrap(), serde_json::to_value(&exhibition.scene.players).unwrap(), "Giftedness must affect initialized attributes");
        }
        state.native_ai_snapshot = Some(ftag_editor::native_ai::Snapshot {
            generator: ftag_editor::draw_forecast::Generator::from_native_seed(42),
            teams: [Default::default(), ftag_editor::native_ai::TeamSnapshot { automatic: true, ..Default::default() }],
            continuation_complete: true, warnings: vec![],
        });
        let before = serde_json::to_value(&state).unwrap();
        let policy = turn_search::Options { beam_width: 1, max_actions: 1, replay_budget: 24, results: 1, ..Default::default() };
        let rules = Rules { max_decisions: 1500, policies: [policy.clone(), policy], ..Default::default() };
        let report = simulation::run(&state, &rules).unwrap();
        eprintln!("{} settings {:?}: {}, score {:?}, {} decisions", path.display(), settings, report.stop, report.score, report.decisions);
        assert!(report.complete, "{}", report.stop);
        let first = simulation::run(&state, &Rules { max_decisions: 17, ..rules.clone() }).unwrap();
        let resumed = simulation::run(&first.state, &rules).unwrap();
        assert!(resumed.complete, "{}", resumed.stop);
        assert_eq!(serde_json::to_value(&report.state).unwrap(), serde_json::to_value(&resumed.state).unwrap());
        assert_eq!(report.metrics[0].goals_scored, report.score[0] as f64);
        assert_eq!(report.metrics[1].goals_scored, report.score[1] as f64);
        assert_eq!(report.metrics[1].positional_xp, 0., "Native league XP belongs to the profile team");
        assert!(report.metrics[0].positional_xp > 0.);
        assert_eq!(serde_json::to_value(&state).unwrap(), before);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        exercised = true;
        break;
    }
    assert!(exercised, "No supported campaign found");
}

#[test]
fn league_weather_profiles_and_quotas_are_applied_before_initialization() {
    use ftag_editor::simulation_context::{self, MatchContext, Weather, Competition};
    let Some(root)=std::env::var_os("FTAG_TEST_SAVES") else{return;};
    let mut paths=std::fs::read_dir(root).unwrap().flatten().map(|e|e.path()).filter(|p|{
        let n=p.file_name().unwrap().to_string_lossy();n.contains("single_")&&!n.contains('.')
    }).collect::<Vec<_>>();
    paths.sort();
    let fixture:serde_json::Value=serde_json::from_str(include_str!("../../tests/fixtures/kickoff-scoring-search.json")).unwrap();
    let draws:ftag_editor::draw_forecast::Snapshot=serde_json::from_value(fixture["snapshot"].clone()).unwrap();
    let campaign=serde_json::from_value(fixture["context"]["campaign_generator"].clone()).unwrap();
    let mut tested=false;
    for path in paths {
        let original=std::fs::read(&path).unwrap();
        let session=Session::open(path.clone()).unwrap();
        if session.save.version<15 {continue;}
        let clubs=simulation_save::clubs(&session).unwrap();
        let own=session.team;
        let expected=session.domestic_league().unwrap().clubs.into_iter().find(|c|c.id==own).unwrap().level;
        assert_eq!(simulation_context::domestic_tier(&session.save,own).unwrap(),expected);
        let opponent=clubs.iter().find(|c|c.id!=own).unwrap().id;
        let mut states=vec![];
        for weather in [Weather::Normal,Weather::Rain,Weather::Snow,Weather::Hot] {
            let state=simulation_save::prepare_match(&session,[own,opponent],&draws,&campaign,
                Preparation::OpponentAware,&MatchContext{weather,competition:Competition::Auto,cup:None,league:None}).unwrap();
            assert_eq!(state.scene.weather,weather.as_str());
            assert_eq!(state.contact_context.game.gain_class_exp,Some(1.));
            for side in 0..2 {
                let r=state.contact_context.restarts[side].roster.as_ref().unwrap();
                assert_eq!(r.profile,side==0);
                assert_eq!(r.reload.as_ref().unwrap().anger_rate, if side==0 {100.} else {50.});
                assert_eq!(state.contact_context.game.teams[side].profile,side==0);
                assert_eq!(r.match_id.as_deref(),Some(expected.as_str()));
                assert!(r.nationality.as_ref().unwrap().formation_enabled.is_some());
            }
            assert_eq!(serde_json::to_value(&state.draw_snapshot.generator).unwrap(),serde_json::to_value(&draws.generator).unwrap());
            assert_eq!(state.draw_snapshot.history,draws.history);
            assert_eq!(serde_json::to_value(&state.contact_context.campaign_generator).unwrap(),serde_json::to_value(&campaign).unwrap());
            states.push(state);
        }
        let runtime=|index:usize|states[index].contact_context.restarts[0].roster.as_ref().unwrap().active[0].runtime.as_ref().unwrap();
        fn datum<'a>(v:&'a ftag_editor::roster::Value,key:&str)->&'a ftag_editor::roster::Value {
            let (ftag_editor::roster::Value::Object(fields)|ftag_editor::roster::Value::Table(fields))=v else {panic!("Expected runtime object")};
            &fields.iter().find(|(k,_)|k==key).unwrap().1
        }
        assert_ne!(datum(&runtime(0).values,"action_energy"),datum(&runtime(3).values,"action_energy"),"Heat must reach native runtime energy modifiers");
        assert_ne!(datum(&runtime(0).values,"action_skill_init"),datum(&runtime(2).values,"action_skill_init"),"Snow must reach initial native skill modifiers");
        let foreign=clubs.iter().rev().find(|c|c.country!=clubs.iter().find(|c|c.id==own).unwrap().country).unwrap();
        let state=simulation_save::prepare_match(&session,[foreign.id,own],&draws,&campaign,
            Preparation::OpponentAware,&MatchContext::default()).unwrap();
        assert_eq!(state.contact_context.restarts[0].roster.as_ref().unwrap().match_id.as_ref().unwrap(),
            &simulation_context::domestic_tier(&session.save,foreign.id).unwrap());
        assert_eq!(std::fs::read(&path).unwrap(),original);
        tested=true;
        break;
    }
    assert!(tested,"No supported campaign found");
}

#[test]
fn saved_domestic_tiers_support_every_available_campaign_layout() {
    let Some(root) = std::env::var_os("FTAG_TEST_SAVES") else { return; };
    let mut tested = 0;
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap().to_string_lossy();
        if !path.is_file() || !name.contains("single_") || name.contains('.') { continue; }
        let original = std::fs::read(&path).unwrap();
        let session = Session::open(path.clone()).unwrap();
        if session.save.version < 15 { continue; }
        for club in session.domestic_league().unwrap().clubs {
            assert_eq!(ftag_editor::simulation_context::domestic_tier(&session.save, club.id).unwrap(),
                club.level, "{} club {}", path.display(), club.id);
            tested += 1;
        }
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }
    assert!(tested > 0);
}
