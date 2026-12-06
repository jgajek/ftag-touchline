use super::*;
use crate::play_calculator::{energy_factor, weather_factor};
use crate::{
    discipline::{Context, TurnState},
    draw_forecast::Snapshot,
    match_attributes::NativeAttributes,
};
pub(crate) fn fixture() -> (Scene, Captured, Snapshot) {
    let s:Scene=serde_json::from_value(serde_json::json!({
        "players":[
            {"id":1,"name":"LM","team":0,"class":"LM","x":4,"y":0,"attributes":[10,20,30,40],"giftedness":2,"energy":55,"skill_modifiers":{"base":11,"before_weather":0,"after_weather":0}},
            {"id":101,"name":"Carrier","team":1,"class":"M","x":5,"y":1,"attributes":[10,20,30,40],"giftedness":2,"energy":25,"skill_modifiers":{"base":11,"before_weather":0,"after_weather":0}}
        ],"actor":1,"ball":101,"target":[5,1],"action":"tackle","rng":"normal","weather":"normal","genius_factor":3
    })).unwrap();
    let rng: Snapshot =
        serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
    let mut c = Captured {
        use_wait: None,
        penalty_manager_dispatch: None,
        manual_changes_allowed: None,
        turn_state: Some(TurnState {
            duration_base: 0.,
            max_duration: 45.,
            duration_extra: 0.,
            duration_extra_locked: false,
            period: 1,
            actions_per_turn: 3,
            ball_age: 1,
            skip: [false; 2],
            extra_points: [0; 2],
            restart_active: false,
            terminated: false,
        }),
        campaign_generator: rng.generator.clone(),
        game: Context {
            duration: 20.,
            ..Default::default()
        },
        players: Default::default(),
        restarts: Default::default(),
        ball_hand: false,
        ball_head: false,
        ball_reflect: None,
        ball_position: [5, 1],
        walls: Default::default(),
        wall_members: Default::default(),
    };
    c.restarts[0].turns_remaining = 1.;
    for p in &s.players {
        c.players.insert(
            p.id,
            Player {
                id: p.id,
                team: p.team,
                position: point(p),
                energy: p.energy as f32,
                base_attributes: Some([10., 20., 30., 40.]),
                native_patches: Some(vec![]),
                attribute_model: Some(NativeAttributes {
                    base: [10., 20., 30., 40.],
                    class: if p.id == 1 { "lm" } else { "mf" }.into(),
                    tier: if p.id == 1 { 2 } else { 1 },
                    team: p.team,
                    position: point(p),
                    team_turn: p.team == 0,
                    has_ball: p.id == 101,
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
    }
    (s, c, rng)
}
fn effective(s: &Scene, id: u32, a: usize) -> f64 {
    let p = s.players.iter().find(|p| p.id == id).unwrap();
    p.attributes[a] * energy_factor(p.energy) * weather_factor(&s.weather, a)
        + p.post_condition_attributes[a]
}
#[test]
fn full_two_turn_press_expiry_restores_unclamped_stats_without_rng() {
    for mirror in [false, true] {
        let (mut s, mut c, mut rng) = fixture();
        if mirror {
            for p in &mut s.players {
                p.team = 1 - p.team;
                p.x = 11 - p.x;
                p.y = 6 - p.y;
            }
            for n in c.players.values_mut() {
                n.team = 1 - n.team;
                n.position = [11 - n.position[0], 6 - n.position[1]];
                let m = n.attribute_model.as_mut().unwrap();
                m.team = n.team;
                m.position = n.position;
            }
            c.game.ball_team_turn = 1;
            c.restarts[0].turns_remaining = 0.;
            c.restarts[1].turns_remaining = 1.;
        }
        let team = u8::from(mirror);
        let original = serde_json::to_value(&rng).unwrap();
        let mut raw = vec![];
        let mut pos = point(&s.players[1]);
        let first = crate::turns::advance(
            &mut s,
            &mut c,
            &mut rng,
            &mut raw,
            Some(101),
            &mut pos,
            team,
            1,
        )
        .unwrap();
        assert!(first.switched);
        assert_eq!(
            first.effects.iter().filter(|e| e.target == Some(1)).count(),
            1
        );
        assert_eq!(s.players[0].energy, 46.);
        assert!(c.players[&1].is_presser);
        assert!(!c.players[&1].unavailable);
        assert_eq!(
            c.players[&101].native_patches.as_ref().unwrap()[0].turn_age,
            Some(0)
        );
        assert!((effective(&s, 101, 0) - 1.).abs() < 0.00001);
        assert!((effective(&s, 101, 2) - 15.).abs() < 0.00001);
        assert_eq!(crate::crossing::skill_potential(&s, &s.players[1]), 1.);
        c.restarts[(1 - team) as usize].turns_remaining = 1.;
        let second = crate::turns::advance(
            &mut s,
            &mut c,
            &mut rng,
            &mut raw,
            Some(101),
            &mut pos,
            1 - team,
            1,
        )
        .unwrap();
        assert!(second.switched);
        assert!(second.effects.iter().any(|e| e.detail.contains("expires")));
        assert!(c.players[&101].native_patches.as_ref().unwrap().is_empty());
        assert!(!c.players[&1].is_presser);
        assert!((effective(&s, 101, 0) - 5.).abs() < 0.00001);
        assert_eq!(crate::crossing::skill_potential(&s, &s.players[1]), 3.);
        assert!(raw.is_empty());
        assert_eq!(serde_json::to_value(&rng).unwrap(), original);
    }
}
#[test]
fn pressing_stacks_native_penalties_and_applies_heat_duration_and_discount() {
    let (mut s, mut c, _) = fixture();
    let mut cm = s.players[0].clone();
    cm.id = 2;
    cm.name = "CM".into();
    cm.class = "CM".into();
    cm.y = 2;
    let mut n = c.players[&1].clone();
    n.id = 2;
    n.position = [4, 2];
    n.attribute_model.as_mut().unwrap().class = "cm".into();
    n.enhanced_pressing = true;
    c.players.insert(2, n);
    s.players.push(cm);
    s.weather = "hot".into();
    c.game.action_duration = 1.;
    for id in [1, 2] {
        c.players.get_mut(&id).unwrap().energy_bonus = 1.;
    }
    let effects = press(&mut s, &mut c, Some(101), 0).unwrap();
    assert_eq!(effects.len(), 2);
    for id in [1, 2] {
        assert_eq!(s.players.iter().find(|p| p.id == id).unwrap().energy, 50.);
        assert_eq!(c.players[&id].weak_skill, 1);
    }
    let patches = c.players[&101].native_patches.as_ref().unwrap();
    assert_eq!(patches[0].source, Some(1));
    assert_eq!(patches[1].source, Some(2));
    assert_eq!(sums(patches), (-9., -9.));
    assert!((effective(&s, 101, 3) - 1.).abs() < 0.00001);
}
#[test]
fn pressing_requires_opponent_possession_availability_zone_and_no_restart() {
    for case in 0..6 {
        let (mut s, mut c, _) = fixture();
        let mut ball = Some(101);
        match case {
            0 => c.players.get_mut(&1).unwrap().unavailable = true,
            1 => s.players[0].y = 2,
            2 => c.restarts[0].corner = true,
            3 => c.restarts[0].free_kick = true,
            4 => ball = Some(1),
            _ => s.players[1].x = 7,
        }
        assert!(
            press(&mut s, &mut c, ball, 0).unwrap().is_empty(),
            "case {case}"
        );
        assert_eq!(s.players[0].energy, 55.);
    }
}
#[test]
fn control_expiry_grants_nice_pass_after_the_age_loop_and_preserves_rain_order() {
    let (mut s, mut c, _) = fixture();
    s.weather = "rain".into();
    let n = c.players.get_mut(&101).unwrap();
    n.nice_pass_nation = true;
    n.control_patch = true;
    n.native_patches = Some(vec![Patch {
        id: "control".into(),
        turn_age: Some(0),
        attribute_delta: [0., 0., 0., 20.],
        initial_skill_delta: 3.,
        passive_skill_delta: 3.,
        modeled: true,
        ..Default::default()
    }]);
    s.players[1].skill_modifiers.as_mut().unwrap().after_weather = 3.;
    expire(&mut s, &mut c, Some(101)).unwrap();
    assert!(!c.players[&101].control_patch);
    assert_eq!(
        c.players[&101].native_patches.as_ref().unwrap()[0].turn_age,
        Some(1)
    );
    assert!((effective(&s, 101, 1) - 36.).abs() < 0.00001);
    assert_eq!(
        s.players[1].skill_modifiers.as_ref().unwrap().after_weather,
        0.
    );
    expire(&mut s, &mut c, Some(101)).unwrap();
    assert_eq!(
        c.players[&101].native_patches.as_ref().unwrap()[0].turn_age,
        Some(0)
    );
    expire(&mut s, &mut c, Some(101)).unwrap();
    assert!((effective(&s, 101, 1) - 6.).abs() < 0.00001);
}
#[test]
fn aggressive_press_expiry_clears_movement_and_passive_only_penalty() {
    let (mut s, mut c, _) = fixture();
    let n = c.players.get_mut(&101).unwrap();
    n.movement_blocked = true;
    n.pressing_move_energy = 3.;
    n.native_patches = Some(vec![Patch {
        id: "pressing_target".into(),
        turn_age: Some(0),
        source: Some(1),
        attribute_delta: [-15.; 4],
        passive_skill_delta: -3.,
        blocks_movement: true,
        pressing_move_energy: 3.,
        modeled: true,
        ..Default::default()
    }]);
    let m = s.players[1].skill_modifiers.as_mut().unwrap();
    m.after_weather = -3.;
    m.initial_only = 3.;
    c.players.get_mut(&1).unwrap().is_presser = true;
    expire(&mut s, &mut c, Some(101)).unwrap();
    assert!(!c.players[&1].is_presser);
    assert!(!c.players[&101].movement_blocked);
    assert_eq!(c.players[&101].pressing_move_energy, 0.);
    let m = s.players[1].skill_modifiers.as_ref().unwrap();
    assert_eq!(m.after_weather, 0.);
    assert_eq!(m.initial_only, 0.);
}

#[test]
fn failed_tackle_blocks_automatic_pressing_unless_sporting_anger_survives() {
    let (mut s, mut c, mut rng) = fixture();
    s.players[0].attributes[2] = 1.;
    c.players
        .get_mut(&1)
        .unwrap()
        .attribute_model
        .as_mut()
        .unwrap()
        .base[2] = 1.;
    rng.balanced = false;
    rng.low_random = 0;
    rng.generator.words.fill(u32::MAX);
    rng.generator.cursor = 0;
    c.game.tutorial_foul = -1;
    let before = serde_json::to_value(&c).unwrap();
    let mut without_turn = c.clone();
    without_turn.turn_state = None;
    let baseline = crate::movement::forecast(&s, &rng, &without_turn).unwrap();
    let replay = crate::movement::forecast(&s, &rng, &c).unwrap();
    assert_eq!(replay.outcome, "Tackle failed");
    assert!(!replay
        .stages
        .iter()
        .any(|s| s.kind == "turn-effect" && s.detail.contains("Automatic pressing")));
    assert_eq!(replay.players[0].energy, 49.);
    assert_eq!(replay.players[1].energy, 22.);
    assert_eq!(replay.contact_context.game.ball_team_turn, 1);
    assert!(!replay.contact_context.players[&1].is_presser);
    assert!(replay.contact_context.players[&101]
        .native_patches
        .as_ref()
        .unwrap()
        .is_empty());
    assert_eq!(replay.raw, baseline.raw);
    assert_eq!(
        serde_json::to_value(&replay.snapshot).unwrap(),
        serde_json::to_value(&baseline.snapshot).unwrap()
    );
    assert_eq!(serde_json::to_value(&c).unwrap(), before);
    // Remaining action points cannot be spent by this player after failure.
    let mut partial = c.clone();
    partial.restarts[0].turns_remaining = 2.;
    let failed = crate::movement::forecast(&s, &rng, &partial).unwrap();
    assert!(failed.unavailable.contains(&1));
    assert!(failed.stages.iter().any(|s| s.kind == "availability"));
    // A retained native luck patch exempts him from failure-based on=0, so he
    // can perform the automatic class press when the point counter reaches0.
    c.players
        .get_mut(&1)
        .unwrap()
        .native_patches
        .as_mut()
        .unwrap()
        .push(Patch {
            id: "luck".into(),
            action_age: Some(2),
            modeled: true,
            ..Default::default()
        });
    let anger = crate::movement::forecast(&s, &rng, &c).unwrap();
    assert!(anger
        .stages
        .iter()
        .any(|s| s.detail.contains("Automatic pressing")));
    assert_eq!(anger.players[0].energy, 40.);
    assert!(anger.contact_context.players[&1].is_presser);
    assert_eq!(anger.raw, replay.raw);
}
#[test]
fn pre_action_clock_controls_foul_cutoff_and_terminal_branches_spend_the_point() {
    let (mut s, mut c, mut rng) = fixture();
    s.players[0].attributes[2] = 1.;
    c.players
        .get_mut(&1)
        .unwrap()
        .attribute_model
        .as_mut()
        .unwrap()
        .base[2] = 1.;
    rng.balanced = false;
    rng.low_random = 0;
    rng.generator.words.fill(u32::MAX);
    rng.generator.cursor = 0;
    c.game.duration = 49.;
    c.game.force_foul = true;
    c.restarts[0].turns_remaining = 2.;
    c.turn_state.as_mut().unwrap().duration_extra_locked = true;
    c.turn_state.as_mut().unwrap().max_duration = 60.;
    let mut independent = c.clone();
    independent.turn_state = None;
    let old = crate::movement::forecast(&s, &rng, &independent).unwrap();
    assert!(
        old.stages
            .iter()
            .find_map(|s| s.contact.as_ref())
            .unwrap()
            .foul
    );
    let f = crate::movement::forecast(&s, &rng, &c).unwrap();
    assert!(
        !f.stages
            .iter()
            .find_map(|s| s.contact.as_ref())
            .unwrap()
            .foul
    );
    assert_eq!(f.contact_context.game.duration, 51.);
    assert_eq!(f.contact_context.restarts[0].turns_remaining, 1.);
    c.game.duration = 20.;
    let f = crate::movement::forecast(&s, &rng, &c).unwrap();
    assert!(
        f.stages
            .iter()
            .find_map(|s| s.contact.as_ref())
            .unwrap()
            .foul
    );
    assert_eq!(
        f.contact_context.game.duration, 22.,
        "foul branch also spends clock before contact"
    );
    assert_eq!(
        f.contact_context.restarts[0].turns_remaining, 1.,
        "foul branch also spends point before contact"
    );
    assert_eq!(c.game.duration, 20.);
    assert_eq!(c.restarts[0].turns_remaining, 2.);
}
#[test]
fn deferred_energy_updates_attributes_even_when_an_action_point_remains() {
    let (mut s, mut c, mut rng) = fixture();
    s.players[0].attributes[2] = 1.;
    c.players
        .get_mut(&1)
        .unwrap()
        .attribute_model
        .as_mut()
        .unwrap()
        .base[2] = 1.;
    rng.balanced = false;
    rng.low_random = 0;
    rng.generator.words.fill(u32::MAX);
    rng.generator.cursor = 0;
    c.game.tutorial_foul = -1;
    c.restarts[0].turns_remaining = 2.;
    let replay = crate::movement::forecast(&s, &rng, &c).unwrap();
    assert_eq!(replay.outcome, "Tackle failed");
    assert!(!replay
        .stages
        .iter()
        .any(|s| s.detail.contains("Automatic pressing")));
    assert_eq!(replay.players[0].energy, 49.);
    assert_eq!(replay.contact_context.restarts[0].turns_remaining, 1.);
    let p = &replay.players[1];
    let control = p.attributes[3] * energy_factor(p.energy) + p.post_condition_attributes[3];
    assert!((control - 17.6).abs() < 0.00001);
    assert_eq!(replay.contact_context.players[&101].weak_skill, 1);
}
#[test]
fn pressing_cancels_on_ball_movement_but_not_possession_identity_alone() {
    let (mut s, mut c, _) = fixture();
    press(&mut s, &mut c, Some(101), 0).unwrap();
    assert!(cancel_moved_ball(&mut s, &mut c, Some(101), [5, 1])
        .unwrap()
        .is_empty());
    assert!(c.players[&1].is_presser);
    s.players[1].x = 6;
    let effects = cancel_moved_ball(&mut s, &mut c, Some(101), [6, 1]).unwrap();
    assert_eq!(effects.len(), 1);
    assert!(c.players[&101].native_patches.as_ref().unwrap().is_empty());
    assert!(!c.players[&1].is_presser);
    assert_eq!(
        s.players[1].skill_modifiers.as_ref().unwrap().after_weather,
        0.
    );
    assert!((effective(&s, 101, 0) - 5.).abs() < 0.00001);
}
#[test]
fn incoming_keeper_ball_return_cancels_new_press_without_consuming_draws() {
    let (mut s, mut c, mut rng) = fixture();
    s.players[0].x = 10;
    s.players[0].y = 1;
    s.players[1].x = 10;
    s.players[1].y = 2;
    s.players[1].class = "GK".into();
    s.players[1].goalkeeper = Some(true);
    for p in &s.players {
        let n = c.players.get_mut(&p.id).unwrap();
        n.position = point(p);
        let m = n.attribute_model.as_mut().unwrap();
        m.position = point(p);
        if p.id == 101 {
            m.class = "gk".into();
            m.goalkeeper = true;
            m.tier = 2;
        }
    }
    let mut raw = vec![];
    let mut tile = [10, 2];
    let result = crate::turns::advance(
        &mut s,
        &mut c,
        &mut rng,
        &mut raw,
        Some(101),
        &mut tile,
        0,
        1,
    )
    .unwrap();
    assert_eq!(tile, [11, 3]);
    assert!(result
        .effects
        .iter()
        .any(|e| e.detail.contains("Automatic pressing")));
    assert!(result
        .effects
        .iter()
        .any(|e| e.detail.starts_with("Pressing ends")));
    assert!(!c.players[&1].is_presser);
    assert!(c.players[&101].native_patches.as_ref().unwrap().is_empty());
    assert_eq!(s.players[0].energy, 46.);
    assert!(raw.is_empty());
}
#[test]
fn active_turn_uses_action_points_independently_of_starting_possession() {
    for possession in [-1, 0] {
        let (mut s, mut c, mut rng) = fixture();
        c.game.ball_team_turn = possession;
        c.restarts[0].turns_remaining = 0.;
        c.restarts[1].turns_remaining = 1.;
        assert_eq!(c.active_team(), 1);
        let mut raw = vec![];
        let mut pos = [5, 1];
        let r = crate::turns::advance(
            &mut s,
            &mut c,
            &mut rng,
            &mut raw,
            Some(101),
            &mut pos,
            1,
            1,
        )
        .unwrap();
        assert!(r.switched);
        assert_eq!(c.active_team(), 0);
        // Possession remains with team1 while team0 receives its next turn.
        assert_eq!(c.game.ball_team_turn, 1);
        assert!(c.players[&1].attribute_model.as_ref().unwrap().team_turn);
        assert!(!c.players[&101].attribute_model.as_ref().unwrap().team_turn);
    }
    let (mut s, mut c, mut rng) = fixture();
    let mut raw = vec![];
    let mut tile = [5, 1];
    crate::turns::advance(&mut s, &mut c, &mut rng, &mut raw, None, &mut tile, 0, 1).unwrap();
    assert_eq!(c.game.ball_team_turn, -1);
    assert_eq!(c.active_team(), 1);
}
#[test]
fn automatic_press_rebuild_uses_outgoing_turn_before_incoming_points_are_assigned() {
    let (mut s, mut c, _) = fixture();
    for p in &mut s.players {
        p.team = 1 - p.team;
        p.x = 11 - p.x;
        p.y = 6 - p.y;
    }
    s.players[1].class = "FW".into();
    for p in &s.players {
        let n = c.players.get_mut(&p.id).unwrap();
        n.team = p.team;
        n.position = point(p);
        let m = n.attribute_model.as_mut().unwrap();
        m.team = p.team;
        m.position = point(p);
        if p.id == 101 {
            m.class = "fw".into();
            m.tier = 2;
        }
    }
    c.restarts[0].turns_remaining = 0.;
    c.restarts[1].turns_remaining = 0.;
    c.game.ball_team_turn = 0;
    press(&mut s, &mut c, Some(101), 1).unwrap();
    // Incoming team0 has not received its points yet. FW's off-turn possession
    // gives 40*.5*1.3 -15 =11 before incoming team0 is refreshed.
    assert!((effective(&s, 101, 3) - 11.).abs() < 0.00001);
}
#[test]
fn sporting_anger_expiry_removes_stats_skills_and_next_action_energy_cost() {
    let (mut s, mut c, mut rng) = fixture();
    s.players[0].attributes = [13., 26., 1.3, 52.];
    let n = c.players.get_mut(&1).unwrap();
    n.attribute_model.as_mut().unwrap().base = [10., 20., 1., 40.];
    n.luck_bonus = 1;
    n.action_energy = Some(2.);
    n.native_patches = Some(vec![Patch {
        id: "luck".into(),
        action_age: Some(1),
        attribute_delta: [3., 6., 0.3, 12.],
        initial_skill_delta: 6.,
        passive_skill_delta: 6.,
        luck_delta: 1,
        action_energy_delta: 2.,
        modeled: true,
        ..Default::default()
    }]);
    s.players[0].skill_modifiers.as_mut().unwrap().after_weather = 6.;
    c.game.tutorial_foul = -1;
    c.restarts[0].turns_remaining = 2.;
    rng.balanced = false;
    rng.low_random = 0;
    rng.generator.words.fill(u32::MAX);
    rng.generator.cursor = 0;
    let original = serde_json::to_value(&c).unwrap();
    let f = crate::movement::forecast(&s, &rng, &c).unwrap();
    assert_eq!(f.outcome, "Tackle failed");
    // The current action pays its old Motivation cost before expiry.
    assert_eq!(f.players[0].energy, 47.);
    let n = &f.contact_context.players[&1];
    assert_eq!(n.action_energy, Some(0.));
    assert_eq!(n.luck_bonus, 0);
    assert!(
        n.unavailable,
        "anger expiring on this action no longer exempts failure"
    );
    assert_eq!(n.weak_skill, 1);
    assert!(n.native_patches.as_ref().unwrap().is_empty());
    assert_eq!(
        f.players[0].skill_modifiers.as_ref().unwrap().after_weather,
        0.
    );
    assert!(f
        .stages
        .iter()
        .any(|s| s.detail == "Motivation effect expires"));
    let p = &f.players[0];
    assert!(
        (p.attributes[0] * energy_factor(p.energy) + p.post_condition_attributes[0] - 9.4).abs()
            < 0.00001
    );
    assert_eq!(serde_json::to_value(&c).unwrap(), original);
}
#[test]
fn native_zero_and_negative_action_ages_keep_the_script_equality_semantics() {
    let (mut s, mut c, _) = fixture();
    c.players.get_mut(&1).unwrap().native_patches = Some(vec![Patch {
        id: "kick_forward".into(),
        action_age: Some(0),
        modeled: true,
        ..Default::default()
    }]);
    c.players.get_mut(&101).unwrap().native_patches = Some(vec![Patch {
        id: "lofted_pass".into(),
        action_age: Some(-1),
        modeled: true,
        ..Default::default()
    }]);
    update_action(&mut s, &mut c, Some(101), 0, None).unwrap();
    assert!(c.players[&1].native_patches.as_ref().unwrap().is_empty());
    assert_eq!(
        c.players[&101].native_patches.as_ref().unwrap()[0].action_age,
        Some(-1)
    );
    update_action(&mut s, &mut c, Some(101), -1, Some(0)).unwrap();
    assert_eq!(
        c.players[&101].native_patches.as_ref().unwrap()[0].action_age,
        Some(-2)
    );
}
#[test]
fn action_age_ticks_both_teams_once_and_zero_refresh_does_not_tick() {
    let (mut s, mut c, _) = fixture();
    c.players.get_mut(&1).unwrap().native_patches = Some(vec![Patch {
        id: "kick_forward".into(),
        action_age: Some(2),
        attribute_delta: [5., 10., 0., 20.],
        modeled: true,
        ..Default::default()
    }]);
    c.players.get_mut(&101).unwrap().native_patches = Some(vec![Patch {
        id: "lofted_pass".into(),
        action_age: Some(2),
        attribute_delta: [0., 0., 0., -10.],
        modeled: true,
        ..Default::default()
    }]);
    update_action(&mut s, &mut c, Some(101), -1, Some(0)).unwrap();
    for id in [1, 101] {
        assert_eq!(
            c.players[&id].native_patches.as_ref().unwrap()[0].action_age,
            Some(1)
        );
    }
    update_action(&mut s, &mut c, Some(101), 0, None).unwrap();
    for id in [1, 101] {
        assert_eq!(
            c.players[&id].native_patches.as_ref().unwrap()[0].action_age,
            Some(1)
        );
    }
    update_action(&mut s, &mut c, Some(101), -1, Some(0)).unwrap();
    for id in [1, 101] {
        assert!(c.players[&id].native_patches.as_ref().unwrap().is_empty());
    }
    assert_eq!(c.players[&1].nutmeg_actions, 0);
    assert!((effective(&s, 101, 3) - 20.).abs() < 0.00001);
}
#[test]
fn possession_loss_removes_control_without_granting_nice_pass() {
    let (mut s, mut c, _) = fixture();
    let n = c.players.get_mut(&101).unwrap();
    n.control_patch = true;
    n.nice_pass_nation = true;
    n.native_patches = Some(vec![Patch {
        id: "control".into(),
        turn_age: Some(0),
        attribute_delta: [0., 0., 0., 20.],
        initial_skill_delta: 3.,
        passive_skill_delta: 3.,
        modeled: true,
        ..Default::default()
    }]);
    s.players[1].skill_modifiers.as_mut().unwrap().after_weather = 3.;
    update_action(&mut s, &mut c, Some(1), -1, Some(0)).unwrap();
    expire(&mut s, &mut c, Some(1)).unwrap();
    let n = &c.players[&101];
    assert!(!n.control_patch);
    assert!(n.native_patches.as_ref().unwrap().is_empty());
    assert_eq!(
        s.players[1].skill_modifiers.as_ref().unwrap().after_weather,
        0.
    );
}
#[test]
fn native_nutmeg_patch_reaches_one_on_current_play_and_expires_on_next_play() {
    for (class, tier, points) in [("F", 1, 2.), ("FW", 2, 1.)] {
        let (mut s, mut c, mut rng) = fixture();
        s.players[0].x = 5;
        s.players[0].y = 3;
        s.players[0].class = class.into();
        s.players[0].energy = 100.;
        s.players[0]
            .abilities
            .insert("skill_kick_forward".into(), 1);
        s.players[1].x = 6;
        s.players[1].y = 3;
        s.players[1].class = "D".into();
        s.players[1].energy = 100.;
        s.actor = 1;
        s.ball = 1;
        s.target = [7, 3];
        s.action = "nutmeg".into();
        for p in &s.players {
            let n = c.players.get_mut(&p.id).unwrap();
            n.energy = 100.;
            n.position = point(p);
            let m = n.attribute_model.as_mut().unwrap();
            m.position = point(p);
            m.class = if p.id == 1 { "fw" } else { "df" }.into();
            m.tier = if p.id == 1 { tier } else { 1 };
            m.has_ball = p.id == 1;
        }
        c.restarts[0].turns_remaining = points;
        rng.balanced = false;
        rng.low_random = 0;
        rng.generator.words.fill(0);
        rng.generator.cursor = 0;
        let f = crate::movement::forecast(&s, &rng, &c).unwrap();
        assert_eq!(f.outcome, "Nutmeg completed");
        assert_eq!(f.contact_context.restarts[0].turns_remaining, points);
        let mut projected = s.clone();
        projected.players = f.players;
        let mut c = f.contact_context;
        let n = &c.players[&1];
        assert_eq!(n.native_patches.as_ref().unwrap()[0].action_age, Some(1));
        assert_eq!(n.nutmeg_actions, 1);
        assert_eq!(n.attribute_additions, [0.; 4]);
        assert!((effective(&projected, 1, 1) - 30.).abs() < 0.00001);
        assert!(
            (effective(&projected, 1, 3) - 60.).abs() < 0.00001,
            "FW Control must refresh after the extra action point"
        );
        update_action(&mut projected, &mut c, Some(1), -1, Some(0)).unwrap();
        assert!(c.players[&1].native_patches.as_ref().unwrap().is_empty());
        assert!((effective(&projected, 1, 1) - 20.).abs() < 0.00001);
    }
}

#[test]
fn losing_roll_generates_anger_after_energy_before_availability_without_an_extra_draw() {
    let (mut s, mut c, mut rng) = fixture();
    s.players[0].attributes[2] = 4.;
    let n = c.players.get_mut(&1).unwrap();
    n.attribute_model.as_mut().unwrap().base[2] = 4.;
    n.action_energy = Some(0.);
    n.sporting_anger = Some(crate::sporting_anger::State {
        progress: 80.,
        factor: 1.,
        rate: 100.,
        duration_bonus: 1,
        energy_loss: 2.,
    });
    rng.balanced = false;
    rng.low_random = 0;
    rng.generator.words.fill(u32::MAX);
    rng.generator.cursor = 0;
    c.game.tutorial_foul = -1;
    c.restarts[0].turns_remaining = 2.;
    let original = serde_json::to_value(&c).unwrap();
    let f = crate::movement::forecast(&s, &rng, &c).unwrap();
    assert_eq!(f.stages[0].rolls, Some([2, 9]));
    let n = &f.contact_context.players[&1];
    assert_eq!(n.sporting_anger.as_ref().unwrap().progress, 0.);
    assert_eq!(n.luck_bonus, 1);
    assert_eq!(n.weak_skill, 0);
    assert!(!n.unavailable);
    assert_eq!(n.native_patches.as_ref().unwrap()[0].action_age, Some(7));
    assert_eq!(
        f.players[0].energy, 49.,
        "new anger energy cost begins on the next action"
    );
    assert_eq!(n.action_energy, Some(2.));
    assert_eq!(
        f.players[0].skill_modifiers.as_ref().unwrap().after_weather,
        6.
    );
    assert_eq!(f.contact_context.restarts[0].turns_remaining, 1.);
    assert!(f
        .stages
        .iter()
        .any(|s| s.detail == "Motivation begins for 7 actions"));
    let mut baseline = c.clone();
    baseline.players.get_mut(&1).unwrap().sporting_anger = None;
    let plain = crate::movement::forecast(&s, &rng, &baseline).unwrap();
    assert_eq!(f.raw, plain.raw);
    assert!(plain.unavailable.contains(&1));
    assert_eq!(serde_json::to_value(&c).unwrap(), original);
}
#[test]
fn weak_skill_defender_can_gain_anger_without_dice_and_gets_full_new_duration() {
    let (mut s, mut c, rng) = fixture();
    s.action = "feint".into();
    s.ball = 1;
    s.players[0].abilities.insert("skill_avoid_trick".into(), 1);
    s.players[1].energy = 50.;
    let n = c.players.get_mut(&101).unwrap();
    n.weak_skill = 1;
    n.action_energy = Some(0.);
    n.sporting_anger = Some(crate::sporting_anger::State {
        progress: 70.,
        factor: 0.,
        rate: 50.,
        duration_bonus: 0,
        energy_loss: 0.,
    });
    c.turn_state = None;
    let f = crate::movement::forecast(&s, &rng, &c).unwrap();
    assert!(f.success);
    assert!(f.raw.is_empty());
    let n = &f.contact_context.players[&101];
    assert_eq!(n.luck_bonus, 1);
    assert_eq!(n.weak_skill, 0);
    assert_eq!(n.sporting_anger.as_ref().unwrap().progress, 0.);
    assert_eq!(n.native_patches.as_ref().unwrap()[0].action_age, Some(6));
    assert_eq!(f.players[1].energy, 48.);
    assert!(
        (effective(
            &Scene {
                players: f.players.clone(),
                ..s
            },
            101,
            2
        ) - 37.8)
            .abs()
            < 0.00001
    );
}
#[test]
fn anger_gained_after_a_weak_skill_defeat_stops_the_next_feint_without_rng() {
    let (mut s, mut c, rng) = fixture();
    s.action = "feint".into();
    s.ball = 1;
    s.players[0].abilities.insert("skill_avoid_trick".into(), 1);
    s.players[1].energy = 50.;
    s.players[1].x = 4;
    s.target = [4, 1];
    c.restarts[0].ball_slot = 0;
    c.restarts[1].ball_slot = -1;
    c.restarts[0].turns_remaining = 2.;
    let n = c.players.get_mut(&101).unwrap();
    n.position = [4, 1];
    n.attribute_model.as_mut().unwrap().position = [4, 1];
    n.weak_skill = 1;
    n.action_energy = Some(0.);
    n.sporting_anger = Some(crate::sporting_anger::State {
        progress: 70.,
        factor: 0.,
        rate: 50.,
        duration_bonus: 0,
        energy_loss: 0.,
    });
    let original = serde_json::to_value((&s, &c, &rng)).unwrap();
    let first = crate::movement::forecast(&s, &rng, &c).unwrap();
    assert!(first.success);
    assert_eq!(first.ball_owner, Some(1));
    assert!(first.raw.is_empty());
    assert!(!first.contact_context.players[&1].unavailable);
    assert_eq!(first.contact_context.players[&101].luck_bonus, 1);
    assert_eq!(first.contact_context.players[&101].weak_skill, 0);
    s.players = first.players;
    s.target = point(s.players.iter().find(|p| p.id == 101).unwrap());
    let second = crate::movement::forecast(&s, &first.snapshot, &first.contact_context).unwrap();
    assert!(!second.success);
    assert_eq!(second.ball_owner, Some(101));
    assert_eq!(second.outcome, "Rainbow Feint failed");
    assert!(second.raw.is_empty());
    assert!(second.campaign_raw.is_empty());
    assert!(second
        .stages
        .iter()
        .any(|s| s.kind == "counter" && s.detail.contains("Motivation")));
    let defender = &second.contact_context.players[&101];
    assert_eq!(defender.luck_bonus, 1);
    let luck = defender
        .native_patches
        .as_ref()
        .unwrap()
        .iter()
        .find(|p| p.id == "luck")
        .unwrap();
    assert_eq!(luck.action_age, Some(5));
    assert_eq!(
        second.players.iter().find(|p| p.id == 101).unwrap().energy,
        46.
    );
    assert_eq!(
        serde_json::to_value(&second.snapshot).unwrap(),
        serde_json::to_value(&rng).unwrap()
    );
    assert_eq!(
        serde_json::to_value((&c, &rng)).unwrap(),
        serde_json::to_value((&original[1], &original[2])).unwrap()
    );
}
#[test]
fn generation_replaces_expiring_anger_instead_of_stacking_or_carrying_meter() {
    let (mut s, mut c, _) = fixture();
    s.players[0].post_condition_attributes = [3., 6., 9., 12.];
    s.players[0].skill_modifiers.as_mut().unwrap().after_weather = 6.;
    let n = c.players.get_mut(&1).unwrap();
    n.luck_bonus = 1;
    n.action_energy = Some(5.);
    n.native_patches = Some(vec![Patch {
        id: "luck".into(),
        action_age: Some(1),
        attribute_delta: [3., 6., 9., 12.],
        initial_skill_delta: 6.,
        passive_skill_delta: 6.,
        luck_delta: 1,
        action_energy_delta: 2.,
        modeled: true,
        ..Default::default()
    }]);
    n.sporting_anger = Some(crate::sporting_anger::State {
        progress: 140.,
        factor: 1.,
        rate: 100.,
        duration_bonus: 2,
        energy_loss: 2.,
    });
    let events = update_action(&mut s, &mut c, Some(101), -1, None).unwrap();
    let n = &c.players[&1];
    assert_eq!(n.native_patches.as_ref().unwrap().len(), 1);
    assert_eq!(n.native_patches.as_ref().unwrap()[0].action_age, Some(8));
    assert_eq!(n.sporting_anger.as_ref().unwrap().progress, 0.);
    assert_eq!(n.luck_bonus, 1);
    assert_eq!(n.action_energy, Some(5.));
    assert_eq!(
        s.players[0].skill_modifiers.as_ref().unwrap().after_weather,
        6.
    );
    assert!((effective(&s, 1, 2) - 39.).abs() < 0.00001);
    assert!(events
        .iter()
        .any(|e| e.detail == "Motivation effect expires"));
    assert!(events
        .iter()
        .any(|e| e.detail == "Motivation begins for 8 actions"));
    update_action(&mut s, &mut c, Some(101), 0, None).unwrap();
    assert_eq!(
        c.players[&1].native_patches.as_ref().unwrap()[0].action_age,
        Some(8)
    );
}

#[test]
fn deferred_native_refresh_recomputes_snow_but_passive_energy_does_not() {
    let (mut s, mut c, _) = fixture();
    s.weather = "snow".into();
    let p = &mut s.players[1];
    p.energy = 48.;
    let m = p.skill_modifiers.as_mut().unwrap();
    m.base = 9.;
    m.snow_penalty = Some(2.);
    assert_eq!(crate::crossing::skill_potential(&s, &s.players[1]), 2.);
    refresh_player(
        &mut s.players[1],
        c.players.get_mut(&101).unwrap(),
        "snow",
        Some(101),
        0,
        0,
        3.,
    )
    .unwrap();
    assert_eq!(
        s.players[1].skill_modifiers.as_ref().unwrap().snow_penalty,
        Some(1.)
    );
    assert_eq!(crate::crossing::skill_potential(&s, &s.players[1]), 3.);
}

#[test]
fn full_native_expiry_rebuilds_skill_baseline_instead_of_reversing_rounded_sum() {
    let (mut s, mut c, _) = fixture();
    let p = &mut s.players[0];
    p.energy = 100.;
    let m = p.skill_modifiers.as_mut().unwrap();
    m.base = 1.;
    m.after_weather = 6.5;
    let n = c.players.get_mut(&1).unwrap();
    n.luck_bonus = 1;
    n.skill_baseline = Some(crate::skill_state::Baseline {
        before_weather: 0.,
        potential_bonus: f32::from_bits(0x3efffff8),
    });
    n.native_patches = Some(vec![Patch {
        id: "luck".into(),
        action_age: Some(1),
        initial_skill_delta: 6.,
        passive_skill_delta: 6.,
        luck_delta: 1,
        modeled: true,
        ..Default::default()
    }]);
    update_action(&mut s, &mut c, Some(101), -1, None).unwrap();
    assert_eq!(crate::crossing::skill_potential(&s, &s.players[0]), 1.);
    assert_eq!(
        (s.players[0].skill_modifiers.as_ref().unwrap().after_weather as f32).to_bits(),
        0x3efffff8
    );
    assert_eq!(c.players[&1].luck_bonus, 0);
}
