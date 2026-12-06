//! Opt-in read-only campaign adapter check. Never writes original saves.
use ftag_editor::{editor::Session, simulation_save};
#[test]
fn prepare_arbitrary_league_opponents_without_changing_original_saves() {
    let Some(root) = std::env::var_os("FTAG_TEST_SAVES") else {
        return;
    };
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../tests/fixtures/kickoff-scoring-search.json"
    ))
    .unwrap();
    let snapshot = serde_json::from_value(fixture["snapshot"].clone()).unwrap();
    let campaign =
        serde_json::from_value(fixture["context"]["campaign_generator"].clone()).unwrap();
    let mut checked = 0;
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.contains("single_") || name.contains('.') {
            continue;
        }
        let path = entry.path();
        let before = std::fs::read(&path).unwrap();
        let session = Session::open(path.clone()).unwrap();
        let clubs = simulation_save::clubs(&session).unwrap();
        assert!(clubs.len() >= 2, "{name}");
        let prepared = simulation_save::prepare(
            &session,
            [clubs[0].id, clubs[1].id],
            &snapshot,
            &campaign,
            true,
        );
        if session.save.version < 15 {
            assert!(prepared.err().unwrap().contains("Legacy base-game"));
            assert_eq!(std::fs::read(path).unwrap(), before);
            checked += 1;
            continue;
        }
        let state = prepared.unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(state.scene.players.iter().any(|p| p.team == 0));
        assert!(state.scene.players.iter().any(|p| p.team == 1));
        let unchanged = serde_json::to_value(&state).unwrap();
        for team in 0..2 {
            let mut map = ftag_editor::native_ai_map::Map::from_match(
                &state.scene,
                &state.contact_context,
                team,
            )
            .unwrap_or_else(|e| panic!("{name}: AI map team {team}: {e}"));
            assert_eq!(map.players.len(), state.scene.players.len());
            let before = serde_json::to_value(&map).unwrap();
            let player = map
                .players
                .iter()
                .position(|m| m.field_id / 100 == team as u32)
                .unwrap();
            let source = state
                .scene
                .players
                .iter()
                .find(|p| p.id == map.players[player].field_id)
                .unwrap();
            let p0 = [source.x, source.y];
            let p1 = (1..11)
                .flat_map(|x| (0..7).map(move |y| [x, y]))
                .find(|p| map.at(*p).is_none())
                .unwrap();
            map.queue(ftag_editor::native_ai_map::Move::new(player, p0, p1, true))
                .unwrap();
            map.update().unwrap();
            map.revert(None).unwrap();
            assert_eq!(
                serde_json::to_value(&map).unwrap(),
                before,
                "{name}: AI trace undo"
            );
            let mut traced = 0;
            for actor in 0..map.players.len() {
                if map.players[actor].field_id / 100 != team as u32 {
                    continue;
                }
                let candidates = ftag_editor::native_ai_movement::enumerate_basic(
                    &map,
                    actor,
                    ftag_editor::native_ai_movement::BasicAction::Move,
                    0,
                )
                .unwrap();
                if let Some(candidate) = candidates.first() {
                    let trace = ftag_editor::native_ai_movement::trace_basic_plan(
                        &mut map,
                        &[*candidate],
                        3.,
                        state.contact_context.ball_position,
                    )
                    .unwrap();
                    if !trace.failed {
                        traced += 1;
                    }
                    map.revert(None).unwrap();
                    assert_eq!(
                        serde_json::to_value(&map).unwrap(),
                        before,
                        "{name}: native movement candidate undo"
                    );
                }
            }
            assert!(traced > 0, "{name}: no native movement candidate traced");
            eprintln!("{name}: team {team}, {traced} native movement branches traced and reversed");
            let flight =
                ftag_editor::native_ai_flight::Context::from_match(&map, &state.contact_context)
                    .unwrap();
            let mut passes = 0;
            let mut shots = 0;
            let mut long_passes = 0;
            let mut cannons = 0;
            let mut captures = 0;
            let mut evasions = 0;
            let mut aerial_passes = 0;
            let mut forward_passes = 0;
            let skill_context = ftag_editor::native_ai_skill::LocalContext::from_match(
                &map,
                &state.contact_context,
                state.scene.genius_factor as f32,
            )
            .unwrap();
            let reach_actor =
                map.players
                    .iter()
                    .position(|m| {
                        m.field_id / 100 == team as u32
                            && state.scene.players.iter().any(|p| {
                                p.id == m.field_id && !matches!(p.class.as_str(), "GK" | "G")
                            })
                    })
                    .unwrap();
            for ball in [false, true] {
                let mut private = ftag_editor::draw_forecast::Generator::from_native_seed(71);
                let mut host = ftag_editor::native_ai_menu::MovementHost {
                    enable_skill: ftag_editor::native_ai::time_info(&state.contact_context, team)
                        .unwrap()
                        .enable_skill,
                    age: 0.,
                    local: Some(skill_context.clone()),
                };
                let reach = ftag_editor::native_ai_reach::find(
                    &map,
                    reach_actor,
                    ball,
                    2,
                    3.,
                    &mut private,
                    &mut host,
                )
                .unwrap();
                assert!(!reach.raw.is_empty(), "{name}: empty native movement reach");
                let paths = reach
                    .plans
                    .iter()
                    .flatten()
                    .filter_map(Option::as_ref)
                    .filter(|p| !p.commands.is_empty())
                    .count();
                assert!(paths > 0);
                assert_eq!(
                    serde_json::to_value(&map).unwrap(),
                    before,
                    "{name}: native movement reach changed board"
                );
                eprintln!("{name}: team {team}, ball={ball}, {paths} concrete native reach paths, {} private words",reach.raw.len());
            }
            let mut pass_host = ftag_editor::native_ai_menu::PassHost {
                movement: ftag_editor::native_ai_menu::MovementHost {
                    enable_skill: true,
                    age: 0.,
                    local: Some(skill_context.clone()),
                },
                flight: flight.clone(),
                thrower: None,
                wall: skill_context.wall[1 - team as usize],
            };
            let receiver = map
                .players
                .iter()
                .enumerate()
                .find(|(i, m)| *i != reach_actor && m.field_id / 100 == team as u32)
                .unwrap()
                .0;
            let mut private = ftag_editor::draw_forecast::Generator::from_native_seed(93);
            let reach = ftag_editor::native_ai_reach::find_pass(
                &map,
                ftag_editor::native_ai_reach::PassSearch {
                    source: reach_actor,
                    receiver,
                    depth: 2,
                    route_depth: 0,
                    points: 3.,
                    first_move: false,
                    out_kick: false,
                    corner_kick: false,
                    maximum: None,
                    force_move: false,
                },
                &mut private,
                &mut pass_host,
            )
            .unwrap();
            assert!(!reach.raw.is_empty());
            assert_eq!(
                serde_json::to_value(&map).unwrap(),
                before,
                "{name}: native pass reach changed board"
            );
            eprintln!(
                "{name}: team {team}, native pass reach consumed {} private words",
                reach.raw.len()
            );
            let attack_actor = state
                .scene
                .players
                .iter()
                .filter(|p| {
                    p.team == team
                        && !p
                            .goalkeeper
                            .unwrap_or(matches!(p.class.as_str(), "G" | "GK"))
                })
                .max_by_key(|p| p.x * if team == 0 { 1 } else { -1 })
                .and_then(|p| map.players.iter().position(|m| m.field_id == p.id))
                .unwrap();
            let keeper = map
                .players
                .iter()
                .position(|m| m.field_id / 100 != team as u32)
                .unwrap();
            assert!(ftag_editor::native_ai_crossing::keeper_potential(&map, keeper).unwrap() >= 1.);
            let crosses = ftag_editor::native_ai_crossing::find_kick(
                &map,
                attack_actor,
                ftag_editor::native_ai_crossing::Find {
                    state: ftag_editor::native_ai_crossing::State {
                        carrier: Some(attack_actor),
                        out_kick: false,
                        corner: false,
                    },
                    wall: skill_context.wall[1 - team as usize],
                    ..Default::default()
                },
            )
            .unwrap();
            for cross in &crosses {
                // These hypothetical origins exercise the native callback; no
                // claim is made that a complete legal delivery reaches them.
                let cross_context = ftag_editor::native_ai_plan::Context {
                    points: 3.,
                    initial_ball: cross.p0,
                    focal_player: attack_actor,
                    flight: flight.clone(),
                    skill: Some(skill_context.clone()),
                    capture: None,
                };
                let _ = ftag_editor::native_ai_plan::evaluate(
                    &mut map,
                    &[ftag_editor::native_ai_plan::Item::Crossing(*cross)],
                    &cross_context,
                )
                .unwrap();
                map.revert(None).unwrap();
            }
            assert_eq!(
                serde_json::to_value(&map).unwrap(),
                before,
                "{name}: native crossing callback changed board"
            );
            eprintln!("{name}: team {team}, {} native crossing origins traced, keeper rebuilt from own base", crosses.len());
            let mut attack_local = skill_context.clone();
            attack_local.ball[team as usize] = Some(attack_actor);
            attack_local.ball[1 - team as usize] = None;
            let attacking = ftag_editor::native_ai_attack::Context {
                actor: attack_actor,
                keeper,
                carrier: Some(attack_actor),
                out_kick: false,
                corner_kick: false,
                first_move: false,
                breach_kick: false,
                trick_used: false,
                enable_skill: true,
                use_kick: true,
                use_corner_kick: true,
                wall: skill_context.wall[1 - team as usize],
                walls: flight.walls.iter().map(|w| w.position).collect(),
                age: 0.,
                local: Some(attack_local.clone()),
            };
            let targets = ftag_editor::native_ai_attack::staged(&map, &attacking).unwrap();
            let started = std::time::Instant::now();
            let mut finder_rng = ftag_editor::draw_forecast::Generator::from_native_seed(42);
            let complete_attack = ftag_editor::native_ai_attack::find(
                &map,
                &attacking,
                ftag_editor::native_ai_attack::Finder {
                    points: 3.,
                    ball_position: [0, 0],
                    turn_left: 5.,
                    selected: None,
                    idea: None,
                    invert: false,
                    corner: false,
                },
                &flight,
                &mut finder_rng,
            )
            .unwrap();
            assert!(!complete_attack.reject);
            assert!(complete_attack
                .ranked
                .windows(2)
                .all(|p| p[0].value >= p[1].value));
            assert_eq!(
                serde_json::to_value(&map).unwrap(),
                before,
                "{name}: full native attacking finder changed board"
            );
            eprintln!("{name}: team {team}, full native attacking finder: {} ranked plans, {} private words, {} ms",
                complete_attack.ranked.len(), complete_attack.raw.len(), started.elapsed().as_millis());
            let mut controller_scene = state.scene.clone();
            let mut controller_context = state.contact_context.clone();
            controller_scene.actor = map.players[attack_actor].field_id;
            controller_scene.ball = controller_scene.actor;
            controller_context.ball_hand = false;
            controller_context.ball_head = false;
            controller_context.ball_reflect = None;
            controller_context.restarts[team as usize].ball_slot =
                (controller_scene.ball % 100) as i32 - 1;
            controller_context.restarts[team as usize].turns_remaining = 3.;
            controller_context.restarts[team as usize].first_move = false;
            controller_context.restarts[1 - team as usize].ball_slot = -1;
            controller_context.restarts[1 - team as usize].turns_remaining = 0.;
            let mut private_snapshot = ftag_editor::native_ai::Snapshot {
                generator: ftag_editor::draw_forecast::Generator::from_native_seed(42),
                teams: [Default::default(), Default::default()],
                continuation_complete: true,
                warnings: vec![],
            };
            private_snapshot.teams[team as usize].automatic = true;
            let before_selection = (
                serde_json::to_value(&controller_scene).unwrap(),
                serde_json::to_value(&controller_context).unwrap(),
                serde_json::to_value(&private_snapshot).unwrap(),
            );
            let controlled = ftag_editor::native_ai_controller::advance(
                &controller_scene,
                &controller_context,
                team,
                &private_snapshot,
            )
            .unwrap();
            let selected = &controlled.snapshot.teams[team as usize];
            assert!(
                selected.armed,
                "{name}: normal native controller did not arm a decision"
            );
            let operation = if let Some(action) = &selected.action {
                let ftag_editor::native_ai_runtime::Command::Play {
                    native_id,
                    origin,
                    target,
                    via,
                } = action.commands[0].clone()
                else {
                    panic!("Native normal controller selected a placement")
                };
                ftag_editor::native_ai_runtime::Operation::Play {
                    native_id,
                    origin,
                    target,
                    via,
                }
            } else {
                ftag_editor::native_ai_runtime::Operation::EndTurn
            };
            let (_, _, _, executed) = ftag_editor::native_ai_adapter::replay(
                &controller_scene,
                &state.draw_snapshot,
                &controller_context,
                team,
                &operation,
            )
            .unwrap();
            assert_eq!(
                serde_json::to_value(&controller_scene).unwrap(),
                before_selection.0
            );
            assert_eq!(
                serde_json::to_value(&controller_context).unwrap(),
                before_selection.1
            );
            assert_eq!(
                serde_json::to_value(&private_snapshot).unwrap(),
                before_selection.2
            );
            eprintln!("{name}: team {team}, native controller: {} finder attempts, {} private words, first command {} replayed", controlled.attempts.len(), controlled.raw.len(), executed.action);
            // Hypothetical free-kick setups exercise the complete restart
            // finders on each save-derived squad, without altering its save.
            let mut restart_context = controller_context.clone();
            restart_context.ball_position = [if team == 0 {9} else {2}, 3];
            for r in &mut restart_context.restarts {
                r.ball_slot = -1;
                r.turns_remaining = 3.;
                r.corner = false; r.free_kick = false; r.throw_in = false;
            }
            let restart_map = ftag_editor::native_ai_map::Map::from_match(
                &controller_scene, &restart_context, team).unwrap();
            let restart_before = serde_json::to_value((&restart_map, &restart_context)).unwrap();
            let env = ftag_editor::native_ai_environment::Environment {
                scene: &controller_scene, context: &restart_context,
            };
            let breach = ftag_editor::native_ai_breach::Breach {
                wall: [if team == 0 {8} else {3}, 3], move_count: 4,
            };
            let free_kicks = ftag_editor::native_ai_breach::find_kick(
                &restart_map, &env, breach, None, false).unwrap();
            assert!(!free_kicks.ranked.is_empty(), "{name}: no native free-kick setup plans");
            assert!(free_kicks.raw.is_empty());
            let defensive = ftag_editor::native_ai_breach::setup_defend(
                &restart_map, &env,
                ftag_editor::native_ai_breach::Breach {wall: breach.wall, move_count: 0},
                None, 3.).unwrap();
            assert!(!defensive.ranked.is_empty(), "{name}: no native defensive setup plans");
            assert!(defensive.raw.is_empty());
            assert_eq!(serde_json::to_value((&restart_map, &restart_context)).unwrap(), restart_before);
            eprintln!("{name}: team {team}, {} free-kick attack and {} defense placement plans", free_kicks.ranked.len(), defensive.ranked.len());
            restart_context.ball_position = [if team == 0 {9} else {2}, -1];
            let throw_map = ftag_editor::native_ai_map::Map::from_match(
                &controller_scene, &restart_context, team).unwrap();
            let env = ftag_editor::native_ai_environment::Environment {
                scene: &controller_scene, context: &restart_context,
            };
            let unchanged_throw = serde_json::to_value((&throw_map, &restart_context)).unwrap();
            let throws = ftag_editor::native_ai_out::setup_kick(&throw_map, &env, 0, 3., None).unwrap();
            assert!(!throws.is_empty(), "{name}: no native throw-in setup plans");
            assert!(throws.iter().all(|p|matches!(p.steps[0].payload, Some(ftag_editor::native_ai_plan::Item::Select {at:[_, -1],..}))));
            assert_eq!(serde_json::to_value((&throw_map, &restart_context)).unwrap(), unchanged_throw);
            eprintln!("{name}: team {team}, {} throw-in attacking placement plans", throws.len());
            let mut private = ftag_editor::draw_forecast::Generator::from_native_seed(42);
            let short = ftag_editor::native_ai_attack::same_player_short(
                &map,
                &attacking,
                &targets,
                3.,
                0,
                &mut private,
            )
            .unwrap();
            let routes = ftag_editor::native_ai_attack::three_step(
                &map,
                &attacking,
                &targets,
                3.,
                0,
                &mut private,
            )
            .unwrap();
            assert!(routes.plans.iter().all(|p| p.len() == 4));
            let combined = short
                .plans
                .iter()
                .chain(&routes.plans)
                .cloned()
                .collect::<Vec<_>>();
            let actor_position = state
                .scene
                .players
                .iter()
                .find(|p| p.id == map.players[attack_actor].field_id)
                .map(|p| [p.x, p.y])
                .unwrap();
            let mut wrapper_rng = ftag_editor::draw_forecast::Generator::from_native_seed(42);
            let mut crossing_rng = wrapper_rng.clone();
            let crossing_plans = ftag_editor::native_ai_crossing::process_man(
                &map,
                &attacking,
                ftag_editor::native_ai_attack::Process {
                    points: 3.,
                    ball_position: actor_position,
                    take_check_list: &[],
                    thrower: None,
                },
                false,
                &flight,
                &mut crossing_rng,
            )
            .unwrap();
            if !crossing_plans.plans.is_empty() {
                let rng_before = serde_json::to_value(&crossing_rng).unwrap();
                let ranked = ftag_editor::native_ai_plan::rank(
                    &mut map,
                    &crossing_plans.plans,
                    &ftag_editor::native_ai_plan::Context {
                        points: 3.,
                        initial_ball: actor_position,
                        focal_player: attack_actor,
                        flight: flight.clone(),
                        skill: attacking.local.clone(),
                        capture: None,
                    },
                    ftag_editor::native_ai_rank::Context {
                        category: ftag_editor::native_ai_values::Category::Kick,
                        turn_left: 5.,
                        own_goal: [if team == 0 { 0 } else { 11 }, 3],
                        restart: Default::default(),
                    },
                )
                .unwrap();
                assert_eq!(ranked.len(), crossing_plans.plans.len());
                assert_eq!(serde_json::to_value(&crossing_rng).unwrap(), rng_before);
            }
            assert_eq!(
                serde_json::to_value(&map).unwrap(),
                before,
                "{name}: crossing planner changed board"
            );
            eprintln!(
                "{name}: team {team}, {} native per-player crossing plans, {} private words",
                crossing_plans.plans.len(),
                crossing_plans.raw.len()
            );
            let wrapped = ftag_editor::native_ai_attack::process_man(
                &map,
                &attacking,
                ftag_editor::native_ai_attack::Process {
                    points: 3.,
                    ball_position: actor_position,
                    take_check_list: &[],
                    thrower: None,
                },
                &flight,
                &mut wrapper_rng,
            )
            .unwrap();
            assert_eq!(wrapped.routes.plans.len(), combined.len());
            assert_eq!(
                wrapped.routes.raw,
                short
                    .raw
                    .iter()
                    .chain(&routes.raw)
                    .copied()
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                serde_json::to_value(&wrapper_rng).unwrap(),
                serde_json::to_value(&private).unwrap()
            );
            if !combined.is_empty() {
                let player = state
                    .scene
                    .players
                    .iter()
                    .find(|p| p.id == map.players[attack_actor].field_id)
                    .unwrap();
                let context = ftag_editor::native_ai_plan::Context {
                    points: 3.,
                    initial_ball: [player.x, player.y],
                    focal_player: attack_actor,
                    flight: flight.clone(),
                    skill: Some(attack_local),
                    capture: None,
                };
                let rng_before = serde_json::to_value(&private).unwrap();
                let ranked = ftag_editor::native_ai_plan::rank(
                    &mut map,
                    &combined,
                    &context,
                    ftag_editor::native_ai_rank::Context {
                        category: ftag_editor::native_ai_values::Category::Kick,
                        turn_left: 5.,
                        own_goal: [if team == 0 { 0 } else { 11 }, 3],
                        restart: Default::default(),
                    },
                )
                .unwrap();
                assert_eq!(ranked.len(), combined.len());
                assert_eq!(serde_json::to_value(&private).unwrap(), rng_before);
                eprintln!(
                    "{name}: team {team}, {} positive native same-player attacking plans",
                    ranked.iter().filter(|p| p.value > 0.).count()
                );
            }
            assert_eq!(
                serde_json::to_value(&map).unwrap(),
                before,
                "{name}: native attacking branch changed board"
            );
            eprintln!("{name}: team {team}, {} native shooting origins, {} third-layer attacking plans, {} private words",targets.len(),routes.plans.len(),routes.raw.len());
            eprintln!(
                "{name}: team {team}, {} native short attacking plans, {} private words",
                short.plans.len(),
                short.raw.len()
            );
            // Hypothetical normal-play carrier, as above: this exercises native
            // candidate callbacks, not the save's actual kickoff policy.
            let sender = map
                .players
                .iter()
                .enumerate()
                .find(|(i, m)| *i != attack_actor && m.field_id / 100 == team as u32)
                .map(|(i, _)| i)
                .unwrap();
            let mut delivery_context = attacking.clone();
            delivery_context.carrier = Some(sender);
            delivery_context.local.as_mut().unwrap().ball[team as usize] = Some(sender);
            let mut delivery_rng = ftag_editor::draw_forecast::Generator::from_native_seed(42);
            let delivered = ftag_editor::native_ai_attack::process_man(
                &map,
                &delivery_context,
                ftag_editor::native_ai_attack::Process {
                    points: 3.,
                    ball_position: actor_position,
                    take_check_list: &[],
                    thrower: None,
                },
                &flight,
                &mut delivery_rng,
            )
            .unwrap()
            .routes;
            if !delivered.plans.is_empty() {
                let carrier = state
                    .scene
                    .players
                    .iter()
                    .find(|p| p.id == map.players[sender].field_id)
                    .unwrap();
                let rank_context = ftag_editor::native_ai_plan::Context {
                    points: 3.,
                    initial_ball: [carrier.x, carrier.y],
                    focal_player: attack_actor,
                    flight: flight.clone(),
                    skill: delivery_context.local.clone(),
                    capture: None,
                };
                let rng_before = serde_json::to_value(&delivery_rng).unwrap();
                let ranked = ftag_editor::native_ai_plan::rank(
                    &mut map,
                    &delivered.plans,
                    &rank_context,
                    ftag_editor::native_ai_rank::Context {
                        category: ftag_editor::native_ai_values::Category::Kick,
                        turn_left: 5.,
                        own_goal: [if team == 0 { 0 } else { 11 }, 3],
                        restart: Default::default(),
                    },
                )
                .unwrap();
                assert_eq!(ranked.len(), delivered.plans.len());
                assert_eq!(serde_json::to_value(&delivery_rng).unwrap(), rng_before);
            }
            assert_eq!(
                serde_json::to_value(&map).unwrap(),
                before,
                "{name}: native teammate attack changed board"
            );
            eprintln!(
                "{name}: team {team}, {} native teammate attacking plans, {} private words",
                delivered.plans.len(),
                delivered.raw.len()
            );
            // Give a nearby empty square a hypothetical loose ball. Native
            // checklists and process_man then test every available pickup
            // player, preserving the original no-possession marker.
            let ball = ((actor_position[0] - 1)..=(actor_position[0] + 1))
                .flat_map(|x| {
                    ((actor_position[1] - 1)..=(actor_position[1] + 1)).map(move |y| [x, y])
                })
                .find(|p| {
                    (1..11).contains(&p[0])
                        && (0..7).contains(&p[1])
                        && map.at(*p).is_none()
                        && !flight.walls.iter().any(|w| w.position == *p)
                })
                .unwrap();
            let mut loose_context = attacking.clone();
            loose_context.carrier = None;
            loose_context.local.as_mut().unwrap().ball = [None, None];
            let checks =
                ftag_editor::native_ai_attack::check_lists(&map, None, ball, None).unwrap();
            let mut loose_rng = ftag_editor::draw_forecast::Generator::from_native_seed(42);
            let loose = ftag_editor::native_ai_attack::process_man(
                &map,
                &loose_context,
                ftag_editor::native_ai_attack::Process {
                    points: 3.,
                    ball_position: ball,
                    take_check_list: &checks.take,
                    thrower: None,
                },
                &flight,
                &mut loose_rng,
            )
            .unwrap();
            if !loose.routes.plans.is_empty() {
                let rng_before = serde_json::to_value(&loose_rng).unwrap();
                let ranked = ftag_editor::native_ai_plan::rank(
                    &mut map,
                    &loose.routes.plans,
                    &ftag_editor::native_ai_plan::Context {
                        points: 3.,
                        initial_ball: ball,
                        focal_player: attack_actor,
                        flight: flight.clone(),
                        skill: loose_context.local.clone(),
                        capture: None,
                    },
                    ftag_editor::native_ai_rank::Context {
                        category: ftag_editor::native_ai_values::Category::Kick,
                        turn_left: 5.,
                        own_goal: [if team == 0 { 0 } else { 11 }, 3],
                        restart: Default::default(),
                    },
                )
                .unwrap();
                assert_eq!(ranked.len(), loose.routes.plans.len());
                assert_eq!(serde_json::to_value(&loose_rng).unwrap(), rng_before);
            }
            assert_eq!(
                serde_json::to_value(&map).unwrap(),
                before,
                "{name}: loose-ball attacking wrapper changed board"
            );
            eprintln!(
                "{name}: team {team}, {} native loose-ball attacking plans, {} private words",
                loose.routes.plans.len(),
                loose.routes.raw.len()
            );
            for actor in 0..map.players.len() {
                if map.players[actor].field_id / 100 != team as u32 {
                    continue;
                }
                let source = state
                    .scene
                    .players
                    .iter()
                    .find(|p| p.id == map.players[actor].field_id)
                    .unwrap();
                let p0 = [source.x, source.y];
                let context = ftag_editor::native_ai_plan::Context {
                    points: 3.,
                    initial_ball: p0,
                    focal_player: actor,
                    flight: flight.clone(),
                    skill: Some(skill_context.clone()),
                    capture: ftag_editor::native_ai_capture::Context::from_match(
                        &map,
                        &state.contact_context,
                    )
                    .unwrap(),
                };
                let mut rank_plans = vec![];
                for command in ftag_editor::native_ai_reach::PassHost::passes(
                    &mut pass_host,
                    &map,
                    actor,
                    0,
                    Default::default(),
                )
                .unwrap()
                {
                    match command.payload {
                        ftag_editor::native_ai_plan::Item::AerialPass(_) => aerial_passes += 1,
                        ftag_editor::native_ai_plan::Item::ForwardPass(_) => forward_passes += 1,
                        _ => continue,
                    }
                    rank_plans.push(vec![command.payload]);
                    let _ = ftag_editor::native_ai_plan::evaluate(
                        &mut map,
                        &[command.payload],
                        &context,
                    )
                    .unwrap();
                    map.update().unwrap();
                    map.revert(None).unwrap();
                    assert_eq!(
                        serde_json::to_value(&map).unwrap(),
                        before,
                        "{name}: aerial/layoff pass projection did not reverse"
                    );
                }
                for action in [
                    ftag_editor::native_ai_evade::Action::Dribble,
                    ftag_editor::native_ai_evade::Action::Feint,
                    ftag_editor::native_ai_evade::Action::KickForward,
                    ftag_editor::native_ai_evade::Action::Winger,
                ] {
                    let candidates = ftag_editor::native_ai_evade::enumerate(
                        &map,
                        actor,
                        action,
                        0,
                        0.,
                        Some(&skill_context),
                    )
                    .unwrap();
                    for candidate in candidates {
                        rank_plans.push(vec![ftag_editor::native_ai_plan::Item::Evade(candidate)]);
                        let _ = ftag_editor::native_ai_plan::evaluate(
                            &mut map,
                            &[ftag_editor::native_ai_plan::Item::Evade(candidate)],
                            &context,
                        )
                        .unwrap();
                        evasions += 1;
                        map.update().unwrap();
                        map.revert(None).unwrap();
                        assert_eq!(
                            serde_json::to_value(&map).unwrap(),
                            before,
                            "{name}: native evasion displacement did not reverse"
                        );
                    }
                }
                for ball in [false, true] {
                    for candidate in
                        ftag_editor::native_ai_movement_extra::enumerate_bonus(&map, actor, ball, 0)
                            .unwrap()
                    {
                        rank_plans.push(vec![ftag_editor::native_ai_plan::Item::SpecialMove(
                            candidate,
                        )]);
                        let _ = ftag_editor::native_ai_plan::evaluate(
                            &mut map,
                            &[ftag_editor::native_ai_plan::Item::SpecialMove(candidate)],
                            &context,
                        )
                        .unwrap();
                        map.update().unwrap();
                        map.revert(None).unwrap();
                        assert_eq!(
                            serde_json::to_value(&map).unwrap(),
                            before,
                            "{name}: native bonus movement did not reverse"
                        );
                    }
                }
                if let Some(capture) = context.capture {
                    let mut capture_context = context.clone();
                    capture_context.initial_ball = capture.ball_position;
                    for action in [
                        ftag_editor::native_ai_capture::Action::Capture,
                        ftag_editor::native_ai_capture::Action::Keeper,
                        ftag_editor::native_ai_capture::Action::HardTackle,
                        ftag_editor::native_ai_capture::Action::RollUp,
                    ] {
                        let candidates = ftag_editor::native_ai_capture::generate(
                            &map,
                            actor,
                            action,
                            0,
                            0.,
                            &capture,
                            Some(&skill_context),
                        )
                        .unwrap();
                        for candidate in candidates {
                            let _ = ftag_editor::native_ai_plan::evaluate(
                                &mut map,
                                &[ftag_editor::native_ai_plan::Item::Capture(candidate)],
                                &capture_context,
                            )
                            .unwrap();
                            captures += 1;
                            map.update().unwrap();
                            map.revert(None).unwrap();
                            assert_eq!(
                                serde_json::to_value(&map).unwrap(),
                                before,
                                "{name}: native capture displacement did not reverse"
                            );
                        }
                    }
                }
                if source
                    .abilities
                    .get("skill_cannon_kick")
                    .copied()
                    .unwrap_or(0)
                    > 0
                {
                    let keeper = map
                        .players
                        .iter()
                        .position(|m| m.field_id / 100 != team as u32)
                        .unwrap();
                    let walls = flight.walls.iter().map(|w| w.position).collect::<Vec<_>>();
                    let mut origins =
                        ftag_editor::native_ai_cannon::origins(&map, keeper, 0, &walls).unwrap();
                    origins.extend(
                        ftag_editor::native_ai_cannon::origins(&map, keeper, 1, &walls).unwrap(),
                    );
                    if origins.contains(&p0) {
                        let cannon = ftag_editor::native_ai_cannon::Candidate {
                            p0,
                            p1: [if team == 0 { 11 } else { 0 }, 3],
                            keeper,
                        };
                        let _ = ftag_editor::native_ai_plan::evaluate(
                            &mut map,
                            &[ftag_editor::native_ai_plan::Item::Cannon(cannon)],
                            &context,
                        )
                        .unwrap();
                        cannons += 1;
                        map.revert(None).unwrap();
                        assert_eq!(
                            serde_json::to_value(&map).unwrap(),
                            before,
                            "{name}: native cannon trace changed board"
                        );
                    }
                }
                for receiver in state
                    .scene
                    .players
                    .iter()
                    .filter(|p| p.team == team && p.id != source.id)
                {
                    let p1 = [receiver.x, receiver.y];
                    if source.abilities.get("skill_far_pass").copied().unwrap_or(0) > 0 {
                        if let Some(pass) = ftag_editor::native_ai_long_pass::join(
                            &map,
                            actor,
                            p1,
                            0.,
                            &flight,
                            Some(&skill_context),
                        )
                        .unwrap()
                        {
                            let out = ftag_editor::native_ai_plan::evaluate(
                                &mut map,
                                &[ftag_editor::native_ai_plan::Item::LongPass(pass)],
                                &context,
                            )
                            .unwrap();
                            assert!(!out.failed, "{name}: native long-pass estimate rejected");
                            long_passes += 1;
                            map.revert(None).unwrap();
                            assert_eq!(
                                serde_json::to_value(&map).unwrap(),
                                before,
                                "{name}: native long-pass trace changed board"
                            );
                        }
                    }
                    if let Some(pass) =
                        ftag_editor::native_ai_flight::join_pass(&map, actor, p1, &flight).unwrap()
                    {
                        rank_plans.push(vec![ftag_editor::native_ai_plan::Item::Pass(pass)]);
                        let out = ftag_editor::native_ai_plan::evaluate(
                            &mut map,
                            &[ftag_editor::native_ai_plan::Item::Pass(pass)],
                            &context,
                        )
                        .unwrap();
                        assert!(!out.failed, "{name}: ordinary native pass trace rejected");
                        passes += 1;
                        map.revert(None).unwrap();
                        assert_eq!(
                            serde_json::to_value(&map).unwrap(),
                            before,
                            "{name}: native pass projection did not reverse"
                        );
                    }
                }
                for action in [
                    ftag_editor::native_ai_flight::Action::Precision,
                    ftag_editor::native_ai_flight::Action::Power,
                ] {
                    if !ftag_editor::native_ai_flight::shot_origins(&map, actor, action, 0)
                        .unwrap()
                        .is_empty()
                    {
                        let shot = ftag_editor::native_ai_flight::Shot {
                            action,
                            p0,
                            p1: [if team == 0 { 11 } else { 0 }, 3],
                            free_kick: false,
                        };
                        rank_plans.push(vec![ftag_editor::native_ai_plan::Item::Shot(shot)]);
                        let out = ftag_editor::native_ai_plan::evaluate(
                            &mut map,
                            &[ftag_editor::native_ai_plan::Item::Shot(shot)],
                            &context,
                        )
                        .unwrap();
                        assert!(!out.failed, "{name}: ordinary native shot trace rejected");
                        shots += 1;
                        map.revert(None).unwrap();
                        assert_eq!(
                            serde_json::to_value(&map).unwrap(),
                            before,
                            "{name}: native shot projection did not reverse"
                        );
                    }
                }
                if !rank_plans.is_empty() {
                    let ranked = ftag_editor::native_ai_plan::rank(
                        &mut map,
                        &rank_plans,
                        &context,
                        ftag_editor::native_ai_rank::Context {
                            category: ftag_editor::native_ai_values::Category::Kick2,
                            turn_left: ftag_editor::native_ai::time_info(
                                &state.contact_context,
                                team,
                            )
                            .unwrap()
                            .turn_left,
                            own_goal: [if team == 0 { 0 } else { 11 }, 3],
                            restart: Default::default(),
                        },
                    )
                    .unwrap();
                    assert_eq!(ranked.len(), rank_plans.len());
                    assert!(ranked.windows(2).all(|p| p[0].value >= p[1].value));
                    assert_eq!(
                        serde_json::to_value(&map).unwrap(),
                        before,
                        "{name}: native ranking left a projected board change"
                    );
                }
            }
            assert!(passes > 0, "{name}: no native pass candidates traced");
            eprintln!(
                "{name}: team {team}, {passes} native passes, {long_passes} long passes, {aerial_passes} aerial passes, {forward_passes} layoffs, {shots} shots, {cannons} cannons, {captures} captures and {evasions} evasions traced and reversed"
            );
        }
        assert_eq!(
            serde_json::to_value(&state).unwrap(),
            unchanged,
            "{name}: AI import changed match/RNG"
        );
        assert_eq!(
            serde_json::to_value(&state.draw_snapshot).unwrap(),
            serde_json::to_value(&snapshot).unwrap()
        );
        assert_eq!(std::fs::read(path).unwrap(), before, "{name} changed");
        checked += 1;
    }
    assert!(checked > 0, "No campaign files found in FTAG_TEST_SAVES");
}
