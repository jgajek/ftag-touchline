//! setup_reset / begin_out / begin_corner, including native cohort reloads.
//! Placement choices belong to the restart's explicit input phase; period
//! reset/swap callbacks are a separate lifecycle transition.
use crate::{
    discipline::Captured,
    format::Result,
    play_calculator::{point, Scene},
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Setup {
    pub kickoff_slot: u8,
    pub initial_team: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Penalty {
    pub taker: u32,
    pub keeper: u32,
    pub kick_position: [i32; 2],
    pub keeper_position: [i32; 2],
    pub continue_mode: bool,
    /// Native panel caches survive earlier penalties. A stored value is the
    /// current choice only after this penalty's corresponding selection phase.
    #[serde(default)]
    pub fw_select: Option<u8>,
    #[serde(default)]
    pub gk_select: Option<u8>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Phase {
    pub kind: String,
    pub kick_team: u8,
    pub active_team: u8,
    pub move_count: u32,
    #[serde(default)]
    pub throw_range: Option<f32>,
    pub ball: [i32; 2],
    #[serde(default)]
    pub wall_position: Option<[i32; 2]>,
    #[serde(default)]
    pub penalty: Option<Penalty>,
    /// Stable native link, retained across substitutions and field-slot changes.
    #[serde(default)]
    pub victim_link_id: Option<u32>,
}
impl Phase {
    pub fn validate(&self) -> Result<()> {
        if !matches!(
            self.kind.as_str(),
            "throw_in" | "corner" | "free_kick" | "penalty"
        ) || self.kick_team > 1
            || self.active_team > 1
            || self.move_count > 1000000
            || !(-1..=12).contains(&self.ball[0])
            || !(-1..=7).contains(&self.ball[1])
            || self
                .wall_position
                .is_some_and(|[x, y]| !(0..=11).contains(&x) || !(0..=6).contains(&y))
        {
            return Err("Invalid captured restart arrangement".into());
        }
        if self.throw_range.is_some_and(|v| {
            self.kind != "throw_in" || !v.is_finite() || !(1. ..=1000.).contains(&v)
        }) {
            return Err("Invalid captured throw-in placement range".into());
        }
        if self.kind == "penalty" {
            let p = self
                .penalty
                .as_ref()
                .ok_or("Missing penalty setup metadata")?;
            let gate = if self.kick_team == 0 { 11 } else { 0 };
            if p.fw_select.is_some_and(|v| v >= 6) || p.gk_select.is_some_and(|v| v >= 6) {
                return Err("Invalid captured penalty cell".into());
            }
            if p.taker == 0
                || p.keeper == 0
                || p.taker == p.keeper
                || p.keeper_position != [gate, 3]
                || p.kick_position != [if self.kick_team == 0 { 10 } else { 1 }, 3]
            {
                return Err("Invalid penalty participants or positions".into());
            }
        } else if self.penalty.is_some() {
            return Err("Penalty data does not match the restart phase".into());
        }
        Ok(())
    }
}
pub(crate) struct Reset {
    pub ball: u32,
    pub moves: Vec<(usize, [i32; 2])>,
}
#[derive(Debug)]
pub(crate) struct Transition {
    pub owner: Option<u32>,
    pub ball: [i32; 2],
    pub moves: Vec<(usize, [i32; 2])>,
    pub detail: String,
}
/// setup_advance schedules setup_reset before begin_out/corner/gate_kick.
/// Goal kicks are allowed only when the action's reset_ball supplied that flag.
pub(crate) fn complete(
    s: &mut Scene,
    c: &mut Captured,
    goal: bool,
    mut ball: [i32; 2],
    last_touch: u8,
    allow_goal_kick: bool,
    rng: Option<(&mut crate::draw_forecast::Generator, &mut Vec<u32>)>,
) -> Result<Option<Transition>> {
    if !available(s, c) {
        return Ok(None);
    }
    let request = if goal {
        Some(("kickoff", if ball[0] == 11 { 1 } else { 0 }))
    } else if ball[1] < 0 || ball[1] > 6 {
        ball[0] = ball[0].clamp(1, 10);
        Some(("throw_in", 1 - last_touch))
    } else if (ball[0] == 0 || ball[0] == 11) && ball[1] != 3 {
        let defending = if ball[0] == 0 { 0 } else { 1 };
        if allow_goal_kick && last_touch != defending {
            Some(("goal_kick", defending))
        } else {
            Some(("corner", 1 - defending))
        }
    } else {
        None
    };
    let Some((kind, next)) = request else {
        return Ok(None);
    };
    if goal {
        if let Some(t) = c.turn_state.as_mut() {
            t.extra_points = [0; 2];
            if c.game.duration >= t.max_duration {
                c.game.duration = t.max_duration;
                t.terminated = true;
                let owner = (0..2u8)
                    .filter_map(|side| {
                        let local = c.restarts[side as usize].ball_slot;
                        if !(0..=10).contains(&local) {
                            return None;
                        }
                        slot(s, side, local as u8).map(|i| s.players[i].id)
                    })
                    .last();
                return Ok(Some(Transition {
                    owner,
                    ball: c.ball_position,
                    moves: vec![],
                    detail: "Goal recorded; period ends before another kickoff".into(),
                }));
            }
            t.ball_age = 0;
        }
    } else if let Some(t) = c.turn_state.as_mut() {
        t.ball_age += 1;
    }
    // setup_reset(arrange=1) invokes both native load_changes callbacks even
    // when no substitution is pending. These may repair/rebuild formations
    // and consume draws, before setup_arrange and reset_turn_p0.
    let native = c.restarts.iter().filter(|r| r.roster.is_some()).count();
    if native == 1 {
        return Err("Restart reload requires both native rosters".into());
    }
    if native == 2 {
        let (rng, raw) = rng.ok_or("Restart reload requires the captured generator")?;
        let mut next = c.clone();
        let mut scene = s.clone();
        let mut generator = rng.clone();
        let mut draws = vec![];
        for side in 0..2 {
            crate::field_match_reload::load(
                &mut next,
                &mut scene,
                side,
                crate::field_reload::LoadOptions {
                    reset: true,
                    ..Default::default()
                },
                &mut generator,
                &mut draws,
            )?;
        }
        *s = scene;
        *c = next;
        *rng = generator;
        raw.extend(draws);
    }
    // For out/corner, setup_reset's omitted ball argument chooses the opposite
    // current holder, or state.init_ball if neither side owns it. Both values
    // are captured separately from the subsequently awarded restart team.
    let reset_team = if kind == "kickoff" || kind == "goal_kick" {
        next
    } else {
        c.restarts[0].setup.as_ref().unwrap().initial_team
    };
    let result = reset(s, c, reset_team)?;
    let mut owner = Some(result.ball);
    let detail = match kind {
        "kickoff" => {
            c.restarts[next as usize].first_move = true;
            ball = c.ball_position;
            "Kickoff formation restored"
        }
        "goal_kick" => {
            let i = slot(s, next, 0).ok_or("Native goalkeeper slot is absent")?;
            owner = Some(s.players[i].id);
            ball = [if next == 0 { 0 } else { 11 }, 3];
            c.restarts[next as usize].goal_kick = true;
            crate::turns::sync_ball_slots(s, c, owner);
            c.ball_position = ball;
            "Goal-kick formation restored"
        }
        _ => {
            begin_phase(s, c, kind, next, ball)?;
            owner = None;
            ball = c.ball_position;
            if kind == "corner" {
                "Corner setup: choose attacking placements in the game"
            } else {
                "Throw-in setup: choose the thrower and placements in the game"
            }
        }
    };
    Ok(Some(Transition {
        owner,
        ball,
        moves: result.moves,
        detail: detail.into(),
    }))
}
/// A capture must include both kickoff selectors, formation positions and
/// native patch vectors before its formation can be rebuilt exactly.
pub(crate) fn available(s: &Scene, c: &Captured) -> bool {
    c.turn_state.is_some()
        && c.restarts.iter().all(|r| {
            r.setup
                .as_ref()
                .is_some_and(|v| v.kickoff_slot <= 10 && v.initial_team <= 1)
        })
        && s.players.iter().all(|p| {
            c.players.get(&p.id).is_some_and(|n| {
                n.start_position.is_some()
                    && n.attribute_model.is_some()
                    && n.native_patches.is_some()
            })
        })
}
fn slot(s: &Scene, team: u8, local: u8) -> Option<usize> {
    s.players
        .iter()
        .position(|p| p.id == team as u32 * 100 + local as u32 + 1 && p.team == team)
}
pub(crate) fn reset(s: &mut Scene, c: &mut Captured, next: u8) -> Result<Reset> {
    if next > 1 || !available(s, c) {
        return Err(
            "Missing native restart formation metadata; read the running game again".into(),
        );
    }
    let local = c.restarts[next as usize]
        .setup
        .as_ref()
        .unwrap()
        .kickoff_slot;
    if local > 10 {
        return Err("Invalid native kickoff selector".into());
    }
    let kicker =
        slot(s, next, local).ok_or("Native kickoff player is absent from the formation")?;
    let ball = s.players[kicker].id;
    let mut moves = vec![];
    for (i, p) in s.players.iter_mut().enumerate() {
        let n = c.players.get_mut(&p.id).unwrap();
        let at = n.start_position.unwrap();
        if point(p) != at {
            moves.push((i, at));
        }
        p.x = at[0];
        p.y = at[1];
        p.wall = false;
        n.wall = false;
        n.position = at;
        n.unavailable = false;
        let mut patches = n.native_patches.clone().unwrap();
        // setup_arrange invokes skill2.update_gk BEFORE clear_patch_age.
        let own = if p.team == 0 { 0 } else { 11 };
        let inner = if p.team == 0 { 1 } else { 10 };
        let zone =
            p.is_goalkeeper() && (at == [own, 3] || at[0] == inner && (2..=4).contains(&at[1]));
        if !zone {
            patches.retain(|p| p.id != "class_bonus_gk");
        } else if !patches.iter().any(|p| p.id == "class_bonus_gk") {
            if let Some(patch) = n.attribute_model.as_ref().unwrap().goalkeeper_patch() {
                patches.push(patch);
            }
        }
        patches.retain(|p| p.turn_age.is_none());
        crate::turn_patches::replace(p, n, patches, s.genius_factor)?;
    }
    let sources: std::collections::BTreeSet<_> = c
        .players
        .values()
        .flat_map(|n| n.native_patches.as_deref().unwrap_or(&[]))
        .filter(|p| p.id == "pressing_target")
        .filter_map(|p| p.source)
        .collect();
    for n in c.players.values_mut() {
        n.is_presser = sources.contains(&n.id);
    }
    for (side, r) in c.restarts.iter_mut().enumerate() {
        r.throw_in = false;
        r.corner = false;
        r.free_kick = false;
        r.goal_kick = false;
        r.first_move = false;
        r.trick_used = Some(0);
        r.capture_gk_used = Some(false);
        r.phase = None;
        if let Some(stats) = r.roster.as_mut().and_then(|r| r.statistics.as_mut()) {
            stats.trace.delete("last_pass")?;
            stats.trace.delete("last_action_pass")?;
        }
        r.turns_remaining = if side == next as usize {
            c.turn_state.as_ref().map_or(3, |t| t.actions_per_turn) as f32
        } else {
            0.
        };
    }
    if let Some(t) = c.turn_state.as_mut() {
        t.skip = [false; 2];
        t.extra_points = [0; 2];
        t.restart_active = false;
    }
    c.ball_hand = false;
    c.ball_head = false;
    c.ball_reflect = None;
    c.walls = Default::default();
    c.wall_members = Default::default();
    crate::possession::reset_offside(c);
    crate::turns::sync_ball_slots(s, c, Some(ball));
    c.game.ball_team_turn = next as i8;
    c.ball_position = point(&s.players[kicker]);
    crate::turn_patches::refresh(s, c, Some(ball))?;
    crate::turn_patches::cancel_moved_ball(s, c, Some(ball), c.ball_position)?;
    crate::turn_patches::update_action(s, c, Some(ball), 0, None)?;
    c.synchronize_roster(s)?;
    for restart in &mut c.restarts {
        if let Some(roster) = restart.roster.as_mut() {
            for man in &mut roster.active {
                let runtime = man.runtime.as_mut().ok_or("Missing native reset runtime")?;
                let turn_p0=runtime.values.required("p")?.clone();
                runtime.values.put("turn_p0",turn_p0)?;
                let player = s.players.iter_mut().find(|p| p.id == man.field_id)
                    .ok_or("Missing reset scene player")?;
                let (attributes, correction) = crate::field_projection::attribute_projection(
                    &runtime.values, player.energy, &s.weather)?;
                player.attributes = attributes;
                player.post_condition_attributes = correction;
            }
        }
    }
    Ok(Reset { ball, moves })
}
/// The native UI now asks for placement input; no automatic choice or random
/// placement is substituted for the human/AI arrangement phase.
pub(crate) fn begin_phase(
    s: &mut Scene,
    c: &mut Captured,
    kind: &str,
    team: u8,
    mut ball: [i32; 2],
) -> Result<()> {
    if team > 1 || !matches!(kind, "throw_in" | "corner") {
        return Err("Unsupported restart setup phase".into());
    }
    if kind == "corner" {
        ball[1] = if ball[1] < 3 { 0 } else { 6 };
        crate::action_progress::team_stat(c, team as usize, "corner_count", 1.)?;
    }
    let phase = Phase {
        kind: kind.into(),
        kick_team: team,
        active_team: team,
        move_count: 0,
        throw_range: None,
        ball,
        wall_position: None,
        penalty: None,
        victim_link_id: None,
    };
    phase.validate()?;
    for (side, r) in c.restarts.iter_mut().enumerate() {
        r.turns_remaining = if side == team as usize {
            if kind == "corner" {
                3.
            } else {
                2.
            }
        } else {
            0.
        };
    }
    c.restarts[team as usize].phase = Some(phase);
    c.ball_position = ball;
    crate::turns::sync_ball_slots(s, c, None);
    // set_ball_team_turn reads the now-empty team ball slots, not whose
    // placement turn it is.
    c.game.ball_team_turn = -1;
    if let Some(t) = c.turn_state.as_mut() {
        t.restart_active = true;
    }
    // setup_advance's queued advance_logic runs update_team(d=0) after
    // begin_out/corner, before entering the placement interaction.
    crate::turn_patches::update_action(s, c, None, 0, None)?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        discipline::{Context, Player, TurnState},
        match_attributes::{NativeAttributes, Patch},
        play_calculator::Footballer,
    };
    pub(crate) fn fixture() -> (Scene, Captured) {
        let player = |id, team, x, class: &str| -> Footballer {
            serde_json::from_value(serde_json::json!({"id":id,"name":class,"team":team,"x":x,"y":3,"class":class,"giftedness":0,"attributes":[10,20,30,40],"energy":37})).unwrap()
        };
        let s = Scene {
            players: vec![
                player(1, 0, 1, "GK"),
                player(2, 0, 6, "FW"),
                player(101, 1, 10, "GK"),
                player(102, 1, 9, "F"),
            ],
            actor: 2,
            ball: 2,
            target: [11, 3],
            action: "cannon".into(),
            rng: "normal".into(),
            weather: "normal".into(),
            genius_factor: 3.,
            receiver: None,
        };
        let rng: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        let c = Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            game: Context {
                duration: 20.,
                ..Default::default()
            },
            campaign_generator: rng.generator,
            players: s
                .players
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    (
                        p.id,
                        Player {
                            id: p.id,
                            team: p.team,
                            position: point(p),
                            energy: 37.,
                            unavailable: true,
                            offside: true,
                            reject_ball: true,
                            role: Some(["gk", "mf", "gk", "df"][i].into()),
                            card_risk: 12.,
                            action_energy: Some(0.),
                            start_position: Some([[0, 3], [4, 3], [11, 3], [7, 3]][i]),
                            attribute_model: Some(NativeAttributes {
                                base: [10., 20., 30., 40.],
                                class: if p.class == "GK" { "gk" } else { "fw" }.into(),
                                tier: 2,
                                team: p.team,
                                goalkeeper: p.is_goalkeeper(),
                                ..Default::default()
                            }),
                            native_patches: Some(vec![
                                Patch {
                                    id: "nice_pass".into(),
                                    turn_age: Some(1),
                                    attribute_delta: [0., 10., 0., 0.],
                                    modeled: true,
                                    ..Default::default()
                                },
                                Patch {
                                    id: "luck".into(),
                                    action_age: Some(2),
                                    attribute_delta: [3.; 4],
                                    modeled: true,
                                    ..Default::default()
                                },
                            ]),
                            skill_baseline: Some(crate::skill_state::Baseline {
                                before_weather: 0.,
                                potential_bonus: 0.,
                            }),
                            ..Default::default()
                        },
                    )
                })
                .collect(),
            restarts: std::array::from_fn(|_| crate::discipline::Restart {
                setup: Some(Setup {
                    kickoff_slot: 1,
                    initial_team: 0,
                }),
                ..Default::default()
            }),
            turn_state: Some(TurnState {
                duration_base: 0.,
                max_duration: 45.,
                duration_extra: 0.,
                duration_extra_locked: false,
                period: 1,
                actions_per_turn: 3,
                ball_age: 8,
                skip: [true, true],
                extra_points: [1, 1],
                restart_active: false,
                terminated: false,
            }),
            ball_hand: true,
            ball_head: true,
            ball_reflect: None,
            ball_position: [11, 3],
            walls: Default::default(),
            wall_members: Default::default(),
        };
        (s, c)
    }
    #[test]
    fn native_boundary_resets_reload_both_cohorts_before_entering_restart_phase() {
        use crate::roster::Value;
        for (kind, ball, last_touch) in [
            ("throw_in", [6, -1], 1),
            ("corner", [11, 1], 1),
            ("goal_kick", [11, 1], 0),
        ] {
            let (mut c, mut s, mut rng) = crate::field_match_reload::tests::fixture();
            for restart in &mut c.restarts {
                let roster = restart.roster.as_mut().unwrap();
                roster.players[2]
                    .put("placement", Value::Vector(vec![3., 1.]))
                    .unwrap();
                roster
                    .replacement
                    .put("required", Value::Number(1.))
                    .unwrap();
            }
            let out = complete(
                &mut s,
                &mut c,
                false,
                ball,
                last_touch,
                true,
                Some((&mut rng, &mut vec![])),
            )
            .unwrap()
            .unwrap();
            for restart in &c.restarts {
                let roster = restart.roster.as_ref().unwrap();
                assert_eq!(roster.active.len(), 3, "{kind}");
                assert_eq!(
                    roster.replacement.required("loaded").unwrap(),
                    &Value::Number(1.),
                    "{kind}"
                );
                for man in &roster.active {
                    let values = &man.runtime.as_ref().unwrap().values;
                    assert_eq!(
                        values.required("turn_p0").unwrap(),
                        values.required("p").unwrap(),
                        "{kind}"
                    );
                }
            }
            if kind == "goal_kick" {
                assert_eq!(out.owner, Some(101));
                assert_eq!(out.ball, [11, 3]);
                assert!(c.restarts[1].goal_kick);
            } else {
                assert_eq!(out.owner, None);
                assert_eq!(c.restarts[0].phase.as_ref().unwrap().kind, kind);
                assert!(c.turn_state.as_ref().unwrap().restart_active);
            }
        }
    }
    #[test]
    fn goal_resets_formation_availability_and_turn_effects_then_assigns_captured_kickoff_player() {
        let (mut s, mut c) = fixture();
        let out = complete(&mut s, &mut c, true, [11, 3], 0, false, None)
            .unwrap()
            .unwrap();
        assert_eq!(out.owner, Some(102));
        assert_eq!(out.ball, [7, 3]);
        assert_eq!(out.moves.len(), 4);
        assert_eq!(c.game.ball_team_turn, 1);
        assert_eq!(c.restarts[1].turns_remaining, 3.);
        assert!(c.restarts[1].first_move);
        assert!(!c.restarts[0].first_move);
        assert!(!c.ball_head && !c.ball_hand);
        let t = c.turn_state.as_ref().unwrap();
        assert_eq!(t.ball_age, 0);
        let mut after_pass=c.clone();after_pass.restarts[1].first_move=false;
        assert!(crate::turns::opening_skill_reason("feint", &after_pass, 1).is_some(), "post-goal kickoff protection survives the opening pass");
        assert_eq!(t.skip, [false, false]);
        assert_eq!(t.extra_points, [0, 0]);
        for p in &s.players {
            let n = &c.players[&p.id];
            assert!(!n.unavailable && !n.offside && !n.reject_ball);
            assert_eq!(p.energy, 37.);
            assert_eq!(n.card_risk, 12.);
            let patches = n.native_patches.as_ref().unwrap();
            assert!(!patches.iter().any(|p| p.id == "nice_pass"));
            assert_eq!(
                patches.iter().find(|p| p.id == "luck").unwrap().action_age,
                Some(2)
            );
        }
        let keeper = c.players[&101]
            .native_patches
            .as_ref()
            .unwrap()
            .iter()
            .find(|p| p.id == "class_bonus_gk")
            .unwrap();
        assert_eq!(
            keeper.attribute_delta,
            [
                0.,
                0.,
                (0.5f32 * 0.3f32) as f64 * 100.,
                (0.5f32 * 0.4f32) as f64 * 100.
            ]
        );
    }
    #[test]
    fn boundary_requests_use_native_goal_kick_flag_and_stop_at_the_placement_phase() {
        for (at, last, gk, kind, team, ball) in [
            ([12, 7], 0, true, "throw_in", 1, [10, 7]),
            ([0, 2], 0, true, "corner", 1, [0, 0]),
            ([0, 2], 1, false, "corner", 1, [0, 0]),
            ([0, 2], 1, true, "goal_kick", 0, [0, 3]),
        ] {
            let (mut s, mut c) = fixture();
            let f = complete(&mut s, &mut c, false, at, last, gk, None)
                .unwrap()
                .unwrap();
            assert_eq!(f.ball, ball);
            assert_eq!(c.turn_state.as_ref().unwrap().ball_age, 9);
            if kind == "goal_kick" {
                assert_eq!(f.owner, Some(1));
                assert!(c.restarts[team].goal_kick);
                assert!(c.restarts[team].phase.is_none());
            } else {
                assert_eq!(f.owner, None);
                let phase = c.restarts[team].phase.as_ref().unwrap();
                assert_eq!(phase.kind, kind);
                assert_eq!(phase.active_team, team as u8);
                assert_eq!(phase.move_count, 0);
                assert_eq!(c.game.ball_team_turn, -1);
                assert!(c.turn_state.as_ref().unwrap().restart_active);
                assert_eq!(
                    c.restarts[team].turns_remaining,
                    if kind == "corner" { 3. } else { 2. }
                );
                assert!(crate::turns::begin(&mut c, team as u8)
                    .unwrap_err()
                    .contains("placements"));
            }
        }
    }
    #[test]
    fn goal_at_period_limit_terminates_before_kickoff_and_preserves_field_positions() {
        let (mut s, mut c) = fixture();
        c.game.duration = 46.;
        let before: Vec<_> = s.players.iter().map(point).collect();
        let f = complete(&mut s, &mut c, true, [11, 3], 0, false, None)
            .unwrap()
            .unwrap();
        assert!(f.moves.is_empty());
        assert_eq!(c.game.duration, 45.);
        assert!(c.turn_state.unwrap().terminated);
        assert_eq!(s.players.iter().map(point).collect::<Vec<_>>(), before);
    }
    #[test]
    fn absent_native_formation_does_not_guess_a_restart_or_kickoff_player() {
        let (mut s, mut c) = fixture();
        c.restarts[1].setup = None;
        assert!(complete(&mut s, &mut c, true, [11, 3], 0, false, None)
            .unwrap()
            .is_none());
        let (mut s, mut c) = fixture();
        s.players.retain(|p| p.id != 102);
        assert!(complete(&mut s, &mut c, true, [11, 3], 0, false, None)
            .unwrap_err()
            .contains("absent"));
    }
}

/// Penalty UI's setup_reset(other), followed by begin_first_move and optionally
/// begin_gate_kick. The UI already handled ball_age and end_turn; no second age.
pub(crate) fn penalty_reset(
    s: &mut Scene,
    c: &mut Captured,
    next: u8,
    goal_kick: bool,
    rng: &mut crate::draw_forecast::Snapshot,
    raw: &mut Vec<u32>,
) -> Result<Transition> {
    if !available(s, c) {
        return Err("Read the running game to capture penalty restart formations".into());
    }
    c.synchronize_roster(s)?;
    let count = c.restarts.iter().filter(|r| r.roster.is_some()).count();
    if count == 1 {
        return Err("Penalty restart requires both native rosters".into());
    }
    if count == 2 {
        for side in 0..2 {
            crate::field_match_reload::load(
                c,
                s,
                side,
                crate::field_reload::LoadOptions {
                    reset: true,
                    ..Default::default()
                },
                &mut rng.generator,
                raw,
            )?;
        }
    }
    let reset = reset(s, c, next)?;
    c.restarts[next as usize].first_move = true;
    let owner = if goal_kick {
        let i = slot(s, next, 0).ok_or("Missing penalty goal-kick goalkeeper")?;
        let id = s.players[i].id;
        c.restarts[next as usize].goal_kick = true;
        c.ball_position = point(&s.players[i]);
        crate::turns::sync_ball_slots(s, c, Some(id));
        id
    } else {
        reset.ball
    };
    s.ball = owner;
    Ok(Transition {
        owner: Some(owner),
        ball: c.ball_position,
        moves: reset.moves,
        detail: if goal_kick {
            "Penalty missed; goal-kick formation restored"
        } else {
            "Penalty scored; kickoff formation restored"
        }
        .into(),
    })
}
