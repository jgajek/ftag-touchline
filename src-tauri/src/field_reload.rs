//! Native field reload driver and kickoff/role helpers. field_cohort implements
//! the player-list rebuild. Movement contact events use field_match_reload;
//! other lifecycle callbacks still require their own source-timed dispatch.
use crate::{
    discipline::Captured,
    draw_forecast::Generator,
    formation_repair,
    play_calculator::Scene,
    roster::{self, AutoFlags, AutoOptions},
};
use crate::{format::Result, formation_selection, roster::Value};
use serde::Serialize;
#[derive(Clone, Copy, Debug, Default)]
pub struct LoadOptions {
    pub immediate: bool,
    pub use_score: bool,
    pub reset: bool,
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ReloadEffect {
    pub changed: u32,
    pub removed_card: u32,
    pub removed_trauma: u32,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct ReloadRequest {
    pub remove_keeper: bool,
    pub touch_formation: bool,
    pub time: f32,
}
#[derive(Debug, Serialize)]
pub struct LoadResult {
    pub automatic: formation_repair::Automatic,
    pub effective_flags: AutoFlags,
    pub backup_added: bool,
    pub reloaded: bool,
    pub effect: ReloadEffect,
    pub formation_changed: bool,
}
/// Native load_changes driver. The required runtime callback must implement
/// full load_replace; it is never replaced with an identity/no-op approximation.
/// Projected state, both campaign saves, repair, and runtime callback form one
/// transaction, including both generators and every scene/context reference.
pub fn load_with<F>(
    context: &mut Captured,
    scene: &mut Scene,
    side: usize,
    options: LoadOptions,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
    reload: F,
) -> Result<LoadResult>
where
    F: FnOnce(
        &mut Captured,
        &mut Scene,
        usize,
        ReloadRequest,
        &mut Generator,
        &mut Vec<u32>,
    ) -> Result<ReloadEffect>,
{
    if side > 1 {
        return Err("Invalid native reload team".into());
    }
    let mut next = context.clone();
    let mut next_scene = scene.clone();
    let mut next_rng = rng.clone();
    let mut draws = vec![];
    next.synchronize_roster(&next_scene)?;
    let turn = next
        .turn_state
        .as_ref()
        .ok_or("Native reload clock was not captured")?;
    let period = turn.period;
    let time = roster::time_position(next.game.duration, turn.duration_base, 45.)?;
    let opponent = next.restarts[1 - side]
        .roster
        .clone()
        .ok_or("Missing native reload opponent")?;
    let own = next.restarts[side]
        .roster
        .as_mut()
        .ok_or("Missing native reload roster")?;
    own.save_team(false)?;
    let automatic = formation_repair::automatic(
        own,
        &opponent,
        AutoOptions {
            use_quota: own.automatic,
            use_energy: period == 2,
            use_score: options.use_score,
            period,
        },
        &mut next_rng,
        &mut draws,
    )?;
    let mut effective_flags = automatic.flags;
    if own.human || options.immediate {
        effective_flags.touch_formation = false;
    }
    let backup_added = own.save_replacement_backup(time)?;
    let needed = options.reset || own.changes_required()?;
    let mut effect = ReloadEffect::default();
    let mut formation_changed = false;
    if needed {
        let required = own.replacement.required("required")?.clone();
        own.replacement.put("loaded", required)?;
        let previous: Vec<_> = own.active.iter().map(|p| p.start_position).collect();
        own.save_team(true)?;
        effect = reload(
            &mut next,
            &mut next_scene,
            side,
            ReloadRequest {
                remove_keeper: effective_flags.remove_keeper,
                touch_formation: effective_flags.touch_formation,
                time,
            },
            &mut next_rng,
            &mut draws,
        )?;
        if effect.changed == 0 && effect.removed_card == 0 && effect.removed_trauma == 0 {
            let now = &next.restarts[side]
                .roster
                .as_ref()
                .ok_or("Reload removed native roster")?
                .active;
            // Native compares the new cohort against old p0 by FIELD SLOT.
            formation_changed = now
                .iter()
                .enumerate()
                .any(|(i, p)| previous.get(i).copied().flatten() != p.start_position);
        }
    }
    *context = next;
    *scene = next_scene;
    *rng = next_rng;
    raw.extend(draws);
    Ok(LoadResult {
        automatic,
        effective_flags,
        backup_added,
        reloaded: needed,
        effect,
        formation_changed,
    })
}
/// calculateFirstKicker returns a POSITION IN order, not a campaign player ID.
/// It scores every supplied position in native scan order and retains ties.
pub fn first_kicker(players: &[Value], order: &[usize]) -> Result<usize> {
    let mut result = 0;
    let mut quality = 1000_f32;
    for (slot, id) in order.iter().enumerate() {
        let p = players
            .get(*id)
            .ok_or("Invalid native kickoff roster index")?
            .placement()?;
        if p[1] < 0. {
            continue;
        }
        let y = p[0];
        let x = p[1];
        let distance = (y - 3.).abs();
        let mut q = 1000_f32;
        if x == 5. {
            q = (distance * 2.) - if y < 3. { 1. } else { 0. };
        }
        if x == 3. && distance == 3. {
            q = 8. + if y > 3. { 1. } else { 0. };
        }
        if x == 2. || x == 1. {
            q = ((10. + distance * 2.) - if y < 3. { 1. } else { 0. })
                + 7. * if x == 1. { 1. } else { 0. };
        }
        if x == 0. && y == 3. {
            q = 24.;
        }
        if x == 6. {
            q = 25.;
        }
        if x == 7. {
            q = (26. + distance * 2.) - if y < 3. { 1. } else { 0. };
        }
        if x == 8. && distance < 3. {
            q = (33. + distance * 2.) - if y < 3. { 1. } else { 0. };
        }
        if x == 4. && y == 3. {
            q = 7.;
        }
        if q < quality {
            quality = q;
            result = slot;
        }
    }
    Ok(result)
}
/// setup_role_1 takes a global p0 and flips ONLY x for team1. The underlying
/// role table is symmetric in y; adding another y flip would change the script.
pub fn role(side: usize, start: [i32; 2]) -> Result<&'static str> {
    if side > 1 {
        return Err("Invalid native reload team".into());
    }
    let x = if side == 1 { 11 - start[0] } else { start[0] };
    let index = formation_selection::placement_role([start[1] as f32, x as f32])?;
    Ok(["gk", "df", "mf", "fw"][index])
}
#[cfg(test)]
mod tests {
    use super::*;
    fn p(y: f32, x: f32) -> Value {
        Value::Object(vec![("placement".into(), Value::Vector(vec![y, x]))])
    }
    #[test]
    fn kickoff_prefers_center_then_upper_side_and_returns_order_slot() {
        let players = [p(3., 0.), p(3., 4.), p(4., 5.), p(2., 5.), p(3., 5.)];
        assert_eq!(first_kicker(&players, &[0, 1, 2, 3, 4]).unwrap(), 4);
        assert_eq!(first_kicker(&players, &[0, 1, 2, 3]).unwrap(), 3);
        assert_eq!(first_kicker(&players, &[4, 0, 1]).unwrap(), 0);
    }
    #[test]
    fn kickoff_default_and_all_depth_quality_bands_follow_source() {
        let positions = [
            (3., 0.),
            (3., 1.),
            (3., 2.),
            (0., 3.),
            (3., 4.),
            (3., 5.),
            (3., 6.),
            (3., 7.),
            (3., 8.),
            (3., 9.),
        ];
        let players: Vec<_> = positions.iter().map(|&(y, x)| p(y, x)).collect();
        let expected = [5, 4, 3, 2, 1, 0, 6, 7, 8, 9];
        let mut order: Vec<_> = (0..10).collect();
        for &expected_id in &expected {
            let best = first_kicker(&players, &order).unwrap();
            assert_eq!(order[best], expected_id);
            order.remove(best);
        }
        assert!(order.is_empty());
        assert_eq!(first_kicker(&[], &[]).unwrap(), 0);
        assert_eq!(first_kicker(&[p(0., -1.), p(3., 5.)], &[0, 1]).unwrap(), 1);
    }
    #[test]
    fn setup_role_uses_global_start_coordinates_and_side_x_transform() {
        for (p, expected) in [
            ([0, 3], "gk"),
            ([2, 0], "df"),
            ([5, 3], "mf"),
            ([8, 3], "fw"),
        ] {
            assert_eq!(role(0, p).unwrap(), expected);
            assert_eq!(role(1, [11 - p[0], 6 - p[1]]).unwrap(), expected);
        }
        assert!(role(2, [0, 3]).is_err());
        assert!(role(0, [0, 0]).is_err());
    }
    fn stage_fixture() -> (Captured, Scene, Generator) {
        let rng = Generator {
            seed: 1,
            index: 0,
            cursor: 0,
            words: vec![0; 624],
        };
        let mut player = p(3., 2.);
        for (key, value) in [
            ("class", Value::Number(1.)),
            ("class_star", Value::Number(1.)),
            ("energy", Value::Number(90.)),
            ("class_exp", Value::Vector(vec![0.; 4])),
        ] {
            player.put(key, value).unwrap();
        }
        let identity = crate::roster::Identity {
            field_id: 1,
            manage_id: 0,
            link_id: 7,
            card: 0,
            injured: false,
            energy: 90.,
            position: [2, 3],
            start_position: Some([2, 3]),
            class_exp: vec![0.5, 0., 0., 0.],
            success_count: 0.,
            fake_parameters: None,
            runtime: None,
        };
        let own = crate::roster::Capture {
            reload: None,
            human: false,
            profile: false,
            local: false,
            automatic: false,
            top_club: false,
            limited_formation: Some(false),
            score: 0.,
            match_id: Some("amateur".into()),
            team_fields: vec![
                ("country".into(), Value::Text("pl".into())),
                ("order".into(), Value::Vector(vec![0.])),
            ],
            players: vec![player],
            replacement: Value::Object(vec![
                ("loaded".into(), Value::Number(0.)),
                ("required".into(), Value::Number(0.)),
                ("change_left".into(), Value::Number(0.)),
                ("link".into(), Value::Vector(vec![])),
                ("backup".into(), Value::Object(vec![])),
            ]),
            active: vec![identity],
            changed: vec![],
            disabled: vec![],
            statistics: None,
            nationality: None,
            formation_context: None,
        };
        let mut opponent = own.clone();
        opponent.active.clear();
        let native = crate::discipline::Player {
            id: 1,
            team: 0,
            energy: 90.,
            position: [2, 3],
            start_position: Some([2, 3]),
            ..Default::default()
        };
        let context = Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            turn_state: Some(crate::discipline::TurnState {
                duration_base: 0.,
                max_duration: 45.,
                duration_extra: 0.,
                duration_extra_locked: false,
                period: 1,
                actions_per_turn: 3,
                ball_age: 0,
                skip: [false; 2],
                extra_points: [0; 2],
                restart_active: false,
                terminated: false,
            }),
            campaign_generator: rng.clone(),
            game: crate::discipline::Context {
                duration: 20.,
                ..Default::default()
            },
            players: std::collections::BTreeMap::from([(1, native)]),
            restarts: [
                crate::discipline::Restart {
                    roster: Some(own),
                    ..Default::default()
                },
                crate::discipline::Restart {
                    roster: Some(opponent),
                    ..Default::default()
                },
            ],
            ball_hand: false,
            ball_head: false,
            ball_reflect: None,
            ball_position: [2, 3],
            walls: Default::default(),
            wall_members: Default::default(),
        };
        let scene=serde_json::from_value(serde_json::json!({"players":[{"id":1,"name":"Defender","team":0,"x":2,"y":3,"class":"D","attributes":[1,1,1,1],"giftedness":0,"energy":73}],"actor":1,"ball":1,"target":[2,3],"action":"move"})).unwrap();
        (context, scene, rng)
    }
    #[test]
    fn synchronization_updates_retained_ball_slot_from_the_live_restart_model() {
        let (mut c, scene, _) = stage_fixture();
        c.restarts[0].roster.as_mut().unwrap().reload = Some(crate::roster::ReloadState {
            display_names: None,
            next_link_id: 8,
            ball_slot: 7,
            first_kicker_slot: 0,
            license_game: false,
            anger_rate: 50.,
            motivation: None,
            nation_definitions: Value::Object(vec![]),
        });
        c.restarts[0].ball_slot = -1;
        c.synchronize_roster(&scene).unwrap();
        assert_eq!(
            c.restarts[0]
                .roster
                .as_ref()
                .unwrap()
                .reload
                .as_ref()
                .unwrap()
                .ball_slot,
            -1
        );
        let before = serde_json::to_value(&c).unwrap();
        c.restarts[0].ball_slot = 12;
        let invalid_before = serde_json::to_value(&c).unwrap();
        assert!(c.synchronize_roster(&scene).is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(), invalid_before);
        assert_ne!(before, invalid_before);
    }
    #[test]
    fn load_gate_synchronizes_before_save_and_saves_backup_even_without_reload() {
        let (mut c, mut scene, mut rng) = stage_fixture();
        let mut raw = vec![];
        let done = load_with(
            &mut c,
            &mut scene,
            0,
            LoadOptions::default(),
            &mut rng,
            &mut raw,
            |_, _, _, _, _, _| panic!("no reload required"),
        )
        .unwrap();
        assert!(!done.reloaded);
        assert!(done.backup_added);
        assert!(raw.is_empty());
        let r = c.restarts[0].roster.as_ref().unwrap();
        assert_eq!(
            r.players[0].required("energy").unwrap().number().unwrap(),
            73.
        );
        assert_eq!(r.active[0].class_exp, vec![0.; 4]);
        let Value::Vector(xp) = r.players[0].required("class_exp2").unwrap() else {
            panic!()
        };
        assert_eq!(xp, &vec![0.5, 0., 0., 0.]);
    }
    #[test]
    fn required_counter_is_loaded_before_callback_and_second_save_does_not_double_xp() {
        let (mut c, mut scene, mut rng) = stage_fixture();
        let r = c.restarts[0].roster.as_mut().unwrap();
        r.replacement.put("required", Value::Number(7.)).unwrap();
        let done = load_with(
            &mut c,
            &mut scene,
            0,
            LoadOptions::default(),
            &mut rng,
            &mut vec![],
            |c, _, side, request, _, _| {
                let r = c.restarts[side].roster.as_mut().unwrap();
                assert_eq!(r.replacement.required("loaded")?.number()?, 7.);
                let Value::Vector(xp) = r.players[0].required("class_exp2")? else {
                    panic!()
                };
                assert_eq!(xp, &vec![0.5, 0., 0., 0.]);
                assert_eq!(request.time, 20_f32 / 90.);
                r.active[0].start_position = Some([3, 4]);
                Ok(ReloadEffect::default())
            },
        )
        .unwrap();
        assert!(done.reloaded);
        assert!(done.formation_changed);
    }
    #[test]
    fn reset_forces_callback_and_real_change_suppresses_formation_only_notification() {
        let (mut c, mut scene, mut rng) = stage_fixture();
        let done = load_with(
            &mut c,
            &mut scene,
            0,
            LoadOptions {
                reset: true,
                ..Default::default()
            },
            &mut rng,
            &mut vec![],
            |c, _, side, _, _, _| {
                c.restarts[side].roster.as_mut().unwrap().active[0].start_position = Some([3, 4]);
                Ok(ReloadEffect {
                    changed: 1,
                    ..Default::default()
                })
            },
        )
        .unwrap();
        assert!(done.reloaded);
        assert!(!done.formation_changed);
        assert_eq!(done.effect.changed, 1);
    }
    #[test]
    fn human_and_immediate_suppress_effective_formation_flag_after_automatic_phase() {
        for (human, immediate) in [(true, false), (false, true), (false, false)] {
            let (mut c, mut scene, mut rng) = stage_fixture();
            let r = c.restarts[0].roster.as_mut().unwrap();
            r.human = human;
            r.top_club = true;
            r.limited_formation = Some(true);
            let done = load_with(
                &mut c,
                &mut scene,
                0,
                LoadOptions {
                    immediate,
                    use_score: true,
                    reset: false,
                },
                &mut rng,
                &mut vec![],
                |_, _, _, _, _, _| panic!("no reload required"),
            )
            .unwrap();
            assert!(done.automatic.flags.touch_formation);
            assert_eq!(done.effective_flags.touch_formation, !(human || immediate));
        }
    }
    #[test]
    fn callback_failure_rolls_back_sync_both_saves_backup_scene_and_rng() {
        let (mut c, mut scene, mut rng) = stage_fixture();
        let before = serde_json::to_string(&c).unwrap();
        let old_scene = serde_json::to_string(&scene).unwrap();
        let mut raw = vec![18];
        assert!(load_with(
            &mut c,
            &mut scene,
            0,
            LoadOptions {
                reset: true,
                ..Default::default()
            },
            &mut rng,
            &mut raw,
            |_, scene, _, _, rng, raw| {
                scene.players[0].x = 9;
                raw.push(rng.next());
                Err("runtime initialization failed".into())
            }
        )
        .is_err());
        assert_eq!(serde_json::to_string(&c).unwrap(), before);
        assert_eq!(serde_json::to_string(&scene).unwrap(), old_scene);
        assert_eq!(rng.index, 0);
        assert_eq!(raw, vec![18]);
    }
}
