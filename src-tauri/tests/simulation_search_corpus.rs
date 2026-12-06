//! Opt-in multi-opponent search regression; never writes campaign files.
use ftag_editor::{
    editor::Session,
    simulation::{Objectives, Rules},
    simulation_adversarial::Strategy,
    simulation_save,
    simulation_search::{self, Options},
    turn_search,
};
#[test]
fn bounded_search_uses_complete_common_checkpoint_results_and_preserves_saves() {
    let Some(root) = std::env::var_os("FTAG_TEST_SAVES") else {
        return;
    };
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/kickoff-scoring-search.json"
    ))
    .unwrap();
    let draws = serde_json::from_value(fixture["snapshot"].clone()).unwrap();
    let campaign =
        serde_json::from_value(fixture["context"]["campaign_generator"].clone()).unwrap();
    let mut paths = std::fs::read_dir(root)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy();
            n.contains("single_") && !n.contains('.')
        })
        .collect::<Vec<_>>();
    paths.sort();
    for path in paths {
        let original = std::fs::read(&path).unwrap();
        let session = Session::open(path.clone()).unwrap();
        if session.save.version < 15 {
            continue;
        }
        let clubs = simulation_save::clubs(&session).unwrap();
        assert!(clubs.len() >= 3);
        let mut states = vec![];
        for opponent in [1, 2] {
            let mut s = simulation_save::prepare(
                &session,
                [clubs[0].id, clubs[opponent].id],
                &draws,
                &campaign,
                true,
            )
            .unwrap();
            s.native_ai_snapshot = Some(ftag_editor::native_ai::Snapshot {
                generator: ftag_editor::draw_forecast::Generator::from_native_seed(42),
                teams: [
                    Default::default(),
                    ftag_editor::native_ai::TeamSnapshot {
                        automatic: true,
                        ..Default::default()
                    },
                ],
                continuation_complete: true,
                warnings: vec![],
            });
            states.push(s);
        }
        let initial = serde_json::to_value(&states).unwrap();
        let policy = turn_search::Options {
            beam_width: 1,
            max_actions: 1,
            replay_budget: 24,
            results: 1,
            ..Default::default()
        };
        let rules = Rules {
            policies: [policy.clone(), policy.clone()],
            ..Default::default()
        };
        let seed = Strategy {talks:None,
            label: "baseline".into(),
            policy,
            objectives: Default::default(),
            management: Default::default(), edits: vec![], lineup: None,
        };
        let result = simulation_search::optimize(
            &states,
            &seed,
            &rules,
            Objectives::default(),
            &Options {
                generations: 1,
                candidates_per_generation: 5,
                elites: 1,
                match_budget: 7,
            },
        )
        .unwrap();
        assert!(result.matches <= 7);
        assert_eq!(result.scenario_count, 2);
        let selected = result
            .selected
            .expect("At least one supplied deployment should finish both exhibitions");
        assert!(result.evaluations[selected].complete);
        assert_eq!(result.evaluations[selected].outcomes.len(), 2);
        let mut unique = std::collections::BTreeSet::new();
        for (index, e) in result.evaluations.iter().enumerate() {
            assert!(unique.insert(
                serde_json::to_vec(&(
                    &e.strategy.policy,
                    &e.strategy.objectives,
                    &e.strategy.lineup,
                    &e.strategy.management
                ))
                .unwrap()
            ));
            if !e.complete {
                assert!(e.worst_utility.is_none());
                assert!(!result.pareto_front.contains(&index));
            }
        }
        let repeated = simulation_search::optimize(
            &[states[0].clone(), states[0].clone()],
            &seed,
            &rules,
            Objectives::default(),
            &Options {
                generations: 1,
                candidates_per_generation: 1,
                elites: 1,
                match_budget: 1,
            },
        )
        .unwrap();
        assert_eq!(repeated.matches, 1);
        assert_eq!(repeated.reused_matches, 1);
        assert!(repeated.evaluations[repeated.selected.unwrap()].complete);
        assert_eq!(serde_json::to_value(&states).unwrap(), initial);
        assert_eq!(std::fs::read(&path).unwrap(), original);
        eprintln!(
            "{}: {} native games, {} deployments, selected {selected}, stop {}",
            path.file_name().unwrap().to_string_lossy(),
            result.matches,
            result.evaluations.len(),
            result.stop
        );
        return;
    }
    panic!("No modern campaign found");
}
