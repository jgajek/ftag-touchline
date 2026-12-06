//! Graphical restart placement decisions. These do not run an ordinary action,
//! spend match time/energy, roll dice, or choose an opponent response.
use crate::{
    discipline::Captured,
    format::Result,
    play_calculator::{point, Scene},
};
use serde::{Deserialize, Serialize};
#[path = "free_kick_decisions.rs"]
mod free_kick;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Choice {
    Place {
        player: u32,
        position: [i32; 2],
    },
    Cover {
        player: u32,
        position: [i32; 2],
        target: u32,
    },
    Skip,
    PenaltyCell {
        cell: u8,
    },
}
/// Numeric field slots, not stable roster links. Native load_replace leaves
/// these references scalar, just like pressing/support records.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoverRecord {
    pub source: u32,
    pub target: u32,
    pub p0: [i32; 2],
    pub p1: [i32; 2],
}
#[derive(Serialize)]
pub struct Preview {
    pub scene: Scene,
    pub contact_context: Captured,
    pub active_team: u8,
    pub ready_for_play: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draw_snapshot: Option<crate::draw_forecast::Snapshot>,
    pub raw: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub penalty_result: Option<crate::penalties::Resolution>,
}
fn playable([x, y]: [i32; 2]) -> bool {
    crate::play_calculator::playable_point([x, y])
}
fn occupant(s: &Scene, at: [i32; 2]) -> Option<usize> {
    s.players.iter().position(|p| !p.wall && point(p) == at)
}
/// execute_corner_escape after a non-reset corner/out action. range_rect
/// excludes both goal columns. Strict distance comparison retains x/y scan
/// order on ties; no random choice, energy cost or possession setter occurs.
pub(crate) fn return_taker(
    s: &mut Scene,
    c: &mut Captured,
    actor: u32,
    origin: [i32; 2],
    ball: [i32; 2],
) -> Result<[i32; 2]> {
    let index = s
        .players
        .iter()
        .position(|p| p.id == actor)
        .ok_or("Missing returning restart taker")?;
    let reject = c
        .players
        .get(&actor)
        .ok_or("Missing restart taker state")?
        .reject_ball;
    let mut best = None;
    let mut distance = 400;
    for x in (origin[0] - 7).max(1)..=(origin[0] + 7).min(10) {
        for y in (origin[1] - 7).max(0)..=(origin[1] + 7).min(6) {
            let at = [x, y];
            if reject && at == ball || s.players.iter().any(|p| point(p) == at) {
                continue;
            }
            let d = (x - origin[0]).pow(2) + (y - origin[1]).pow(2);
            if d < distance {
                distance = d;
                best = Some(at);
            }
        }
    }
    let at = best.ok_or("No native return square for the restart taker")?;
    s.players[index].x = at[0];
    s.players[index].y = at[1];
    c.players.get_mut(&actor).unwrap().position = at;
    Ok(at)
}
fn cover_targets(s: &Scene, kick_team: u8, at: [i32; 2]) -> Vec<u32> {
    let front = if kick_team == 0 { 10 } else { 1 };
    s.players
        .iter()
        .filter(|p| {
            p.team == kick_team && p.x == front && (p.x - at[0]).abs().max((p.y - at[1]).abs()) <= 1
        })
        .map(|p| p.id)
        .collect()
}
fn selected(s: &Scene, c: &Captured, player: u32, side: usize) -> Result<usize> {
    let i = s
        .players
        .iter()
        .position(|p| p.id == player)
        .ok_or("Missing placement player")?;
    let n = c
        .players
        .get(&player)
        .ok_or("Missing placement player state")?;
    if s.players[i].team as usize != side
        || n.unavailable
        || n.role.is_none()
        || n.role.as_deref() == Some("gk")
        || !(0..=11).contains(&s.players[i].x)
        || !(0..=6).contains(&s.players[i].y)
    {
        return Err("Choose an available outfield player on the active team".into());
    }
    Ok(i)
}
/// corner_mode_escape's tail call stops at the first free legal square.
fn escape(s: &mut Scene, at: [i32; 2]) {
    let Some(i) = occupant(s, at) else {
        return;
    };
    let direction = if s.players[i].team == 0 { 1 } else { -1 };
    for radius in [1, 2] {
        for [dx, dy] in [
            [-1, 0],
            [-1, -1],
            [-1, 1],
            [0, -1],
            [0, 1],
            [1, 0],
            [1, -1],
            [1, 1],
        ] {
            let p = [at[0] + direction * radius * dx, at[1] + radius * dy];
            if playable(p) && occupant(s, p).is_none() {
                s.players[i].x = p[0];
                s.players[i].y = p[1];
                return;
            }
        }
    }
}
fn active_phase(context: &Captured) -> Result<(usize, &crate::arrangements::Phase)> {
    let phases: Vec<_> = context
        .restarts
        .iter()
        .enumerate()
        .filter_map(|(i, r)| r.phase.as_ref().map(|p| (i, p)))
        .collect();
    let [(slot, original)] = phases.as_slice() else {
        return Err("Select one active restart placement phase".into());
    };
    original.validate()?;
    if context.turn_state.as_ref().is_some_and(|t| t.terminated) {
        return Err("The captured period has ended".into());
    }
    Ok((*slot, *original))
}
/// Every native placement queues advance_logic -> update_team(d=0).
/// Ownership/turn-dependent effects refresh without aging action patches.
fn advance_setup(s: &mut Scene, c: &mut Captured) -> Result<()> {
    let ball = c
        .restarts
        .iter()
        .any(|r| r.ball_slot >= 0)
        .then_some(s.ball);
    crate::turn_patches::update_action(s, c, ball, 0, None)?;
    Ok(())
}
fn placement_phase(context: &Captured) -> Result<(usize, &crate::arrangements::Phase)> {
    let (slot, original) = active_phase(context)?;
    if !matches!(original.kind.as_str(), "throw_in" | "corner") {
        return Err("This restart placement type is not implemented yet".into());
    }
    let phase = original;
    if slot != phase.kick_team as usize {
        return Err("Restart phase is stored on the wrong team".into());
    }
    let quota = if phase.kind == "throw_in" { 2 } else { 3 };
    let end = quota * 2 - 1;
    let expected_side = if phase.move_count < quota {
        phase.kick_team
    } else {
        1 - phase.kick_team
    };
    if phase.move_count > end || phase.active_team != expected_side {
        return Err("Invalid restart placement phase counter".into());
    }
    let side = phase.active_team as usize;
    let points = context.restarts[side].turns_remaining;
    if !points.is_finite()
        || points != (quota - phase.move_count % quota) as f32
        || context.restarts[1 - side].turns_remaining != 0.
    {
        return Err("Restart placement points do not match its phase".into());
    }
    Ok((slot, original))
}
fn place_allowed(
    s: &Scene,
    c: &Captured,
    phase: &crate::arrangements::Phase,
    position: [i32; 2],
) -> Result<bool> {
    let side = phase.active_team as usize;
    Ok(if phase.kind == "corner" {
        if phase.move_count == 0 {
            position == phase.ball
        } else if phase.active_team == phase.kick_team {
            playable(position)
                && occupant(&s, position).is_none_or(|j| {
                    s.players[j].team as usize != side
                        && c.players
                            .get(&s.players[j].id)
                            .is_some_and(|n| n.role.as_deref() != Some("gk"))
                })
        } else {
            playable(position)
                && occupant(&s, position).is_none()
                && cover_targets(&s, phase.kick_team, position).is_empty()
        }
    } else {
        match phase.move_count {
            0 => position == phase.ball,
            1 => {
                playable(position)
                    && occupant(&s, position).is_none_or(|j| s.players[j].team as usize != side)
                    && (position[0] - phase.ball[0])
                        .abs()
                        .max((position[1] - phase.ball[1]).abs()) as f32
                        <= phase.throw_range.ok_or("Throw-in range was not captured")?
            }
            _ => playable(position) && occupant(&s, position).is_none(),
        }
    })
}
fn cover_allowed(
    s: &Scene,
    phase: &crate::arrangements::Phase,
    player: usize,
    position: [i32; 2],
    target: u32,
) -> bool {
    phase.kind == "corner"
        && phase.active_team != phase.kick_team
        && playable(position)
        && occupant(s, position).is_none_or(|j| j == player)
        && cover_targets(s, phase.kick_team, position).contains(&target)
}
/// Enumerate the native input choices without cloning a whole campaign per
/// rejected square. The same predicates validate manual previews and search.
pub fn choices(scene: &Scene, context: &Captured) -> Result<Vec<Choice>> {
    if active_phase(context)?.1.kind == "penalty" {
        return crate::penalties::choices(scene, context);
    }
    if active_phase(context)?.1.kind == "free_kick" {
        return free_kick::choices(scene, context);
    }
    let (_, phase) = placement_phase(context)?;
    let mut out = vec![];
    if phase.move_count > 0 {
        out.push(Choice::Skip);
    }
    for p in &scene.players {
        let Ok(i) = selected(scene, context, p.id, phase.active_team as usize) else {
            continue;
        };
        if phase.move_count == 0 {
            out.push(Choice::Place {
                player: p.id,
                position: phase.ball,
            });
            continue;
        }
        for x in 0..12 {
            for y in 0..7 {
                let position = [x, y];
                if place_allowed(scene, context, phase, position)? {
                    out.push(Choice::Place {
                        player: p.id,
                        position,
                    });
                }
                for target in cover_targets(scene, phase.kick_team, position) {
                    if cover_allowed(scene, phase, i, position, target) {
                        out.push(Choice::Cover {
                            player: p.id,
                            position,
                            target,
                        });
                    }
                }
            }
        }
    }
    Ok(out)
}
pub fn preview(scene: &Scene, context: &Captured, choice: &Choice) -> Result<Preview> {
    preview_with_snapshot(scene, context, choice, None)
}
pub fn preview_with_snapshot(
    scene: &Scene,
    context: &Captured,
    choice: &Choice,
    snapshot: Option<&crate::draw_forecast::Snapshot>,
) -> Result<Preview> {
    preview_impl(scene, context, choice, snapshot, false)
}
/// input_logic calls the native placement callback directly, after the AI
/// chooses a plan. Manual UI square/marking filters are not invoked there.
pub(crate) fn preview_native_with_snapshot(
    scene: &Scene, context: &Captured, choice: &Choice,
    snapshot: Option<&crate::draw_forecast::Snapshot>,
) -> Result<Preview> {
    preview_impl(scene, context, choice, snapshot, true)
}
fn preview_impl(
    scene: &Scene, context: &Captured, choice: &Choice,
    snapshot: Option<&crate::draw_forecast::Snapshot>, native: bool,
) -> Result<Preview> {
    if active_phase(context)?.1.kind == "penalty" {
        return crate::penalties::preview(scene, context, choice, snapshot);
    }
    if active_phase(context)?.1.kind == "free_kick" {
        return free_kick::preview(scene, context, choice);
    }
    let (slot, original) = placement_phase(context)?;
    let mut phase = original.clone();
    let quota = if phase.kind == "throw_in" { 2 } else { 3 };
    let end = quota * 2 - 1;
    let side = phase.active_team as usize;
    let points = context.restarts[side].turns_remaining;
    let mut s = scene.clone();
    let mut c = context.clone();
    match choice {
        Choice::PenaltyCell { .. } => return Err("Penalty cells require an active penalty".into()),
        Choice::Place { player, position } => {
            let i = selected(&s, &c, *player, side)?;
            let from = point(&s.players[i]);
            let valid = if native {
                playable(*position) || phase.move_count == 0 && *position == phase.ball
            } else {place_allowed(&s, &c, &phase, *position)?};
            if !valid {
                return Err(
                    "That square is unavailable, or requires choosing a corner marking target"
                        .into(),
                );
            }
            if *position != from {
                escape(&mut s, *position);
            }
            s.players[i].x = position[0];
            s.players[i].y = position[1];
            if phase.move_count == 0 {
                crate::turns::sync_ball_slots(&s, &mut c, Some(*player));
                s.ball = *player;
                if phase.kind == "throw_in" {
                    phase.throw_range = Some(
                        1. + s.players[i]
                            .abilities
                            .get("skill_throw_in")
                            .copied()
                            .unwrap_or(0) as f32,
                    );
                }
            }
            c.players.get_mut(player).unwrap().unavailable = true;
            c.restarts[side].turns_remaining -= 1.;
        }
        Choice::Cover {
            player,
            position,
            target,
        } => {
            if phase.kind != "corner" || phase.active_team == phase.kick_team {
                return Err("Marking is only available during defensive corner placements".into());
            }
            let i = selected(&s, &c, *player, side)?;
            let target_i = s
                .players
                .iter()
                .position(|p| p.id == *target)
                .ok_or("Missing corner marking target")?;
            let valid = if native {
                playable(*position) && s.players[target_i].team == phase.kick_team
            } else {cover_allowed(&s, &phase, i, *position, *target)};
            if !valid {
                return Err("Choose an adjacent attacking player on the front row".into());
            }
            let p1 = point(&s.players[target_i]);
            if native && *position != point(&s.players[i]) {escape(&mut s, *position);}
            c.restarts[side]
                .corner_cover
                .as_mut()
                .ok_or("Corner marking records were not captured")?
                .push(CoverRecord {
                    source: *player,
                    target: *target,
                    p0: *position,
                    p1,
                });
            s.players[i].x = position[0];
            s.players[i].y = position[1];
            c.players.get_mut(player).unwrap().unavailable = true;
            c.restarts[side].turns_remaining -= 1.;
        }
        Choice::Skip => {
            if phase.move_count == 0 {
                return Err("Select the restart taker before skipping placements".into());
            }
            // Native skip consumes every remaining placement point, then calls
            // the phase callback before incrementing its shared move counter.
            phase.move_count += points as u32 - 1;
            c.restarts[side].turns_remaining = 0.;
        }
    }
    let boundary = phase.move_count == quota - 1 || phase.move_count == end;
    let ready = phase.move_count == end;
    if boundary {
        for n in c.players.values_mut().filter(|n| n.team as usize == side) {
            n.unavailable = false;
        }
        c.restarts[side].turns_remaining = 0.;
        // Installed param.time.out_actions=3; corner_phase's final quota=2.
        c.restarts[1 - side].turns_remaining = if ready {
            if phase.kind == "throw_in" {
                3.
            } else {
                2.
            }
        } else {
            quota as f32
        };
        phase.active_team = 1 - side as u8;
        c.game.ball_team_turn = if c.restarts[0].ball_slot >= 0 {
            0
        } else if c.restarts[1].ball_slot >= 0 {
            1
        } else {
            -1
        };
    }
    phase.move_count += 1;
    if ready {
        c.restarts[slot].phase = None;
        if phase.kind == "throw_in" {
            c.restarts[slot].throw_in = true;
        } else {
            c.restarts[slot].corner = true;
        }
        if let Some(t) = c.turn_state.as_mut() {
            t.restart_active = false;
        }
    } else {
        c.restarts[slot].phase = Some(phase.clone());
    }
    for p in &s.players {
        c.players
            .get_mut(&p.id)
            .ok_or("Missing displaced player state")?
            .position = point(p);
    }
    advance_setup(&mut s, &mut c)?;
    c.synchronize_roster(&s)?;
    Ok(Preview {
        scene: s,
        contact_context: c,
        active_team: phase.active_team,
        ready_for_play: ready,
        draw_snapshot: None,
        raw: vec![],
        penalty_result: None,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::roster::Value;
    pub(crate) fn fixture() -> (Scene, Captured) {
        let (mut c, mut s) = crate::movement::tests::skill_progress_fixture("skill_throw_in", 2.);
        c.restarts[0].roster.as_mut().unwrap().players[2]
            .put("placement", Value::Vector(vec![1., 3.]))
            .unwrap();
        let mut rng = c.campaign_generator.clone();
        crate::arrangements::complete(
            &mut s,
            &mut c,
            false,
            [5, -1],
            1,
            true,
            Some((&mut rng, &mut vec![])),
        )
        .unwrap()
        .unwrap();
        (s, c)
    }
    #[test]
    fn enumeration_matches_every_accepted_placement_mark_and_skip_at_each_counter() {
        use std::collections::BTreeSet;
        let (mut s, mut c, _) = crate::turn_patches::tests::fixture();
        let mut extra = s.players[0].clone();
        extra.id = 2;
        extra.class = "F".into();
        extra.x = 10;
        extra.y = 3;
        s.players.push(extra.clone());
        extra.id = 4;
        extra.y = 4;
        s.players.push(extra.clone());
        extra.id = 3;
        extra.class = "GK".into();
        extra.x = 0;
        extra.y = 3;
        s.players.push(extra.clone());
        extra.id = 102;
        extra.team = 1;
        extra.class = "D".into();
        extra.x = 9;
        extra.y = 3;
        s.players.push(extra.clone());
        extra.id = 103;
        extra.class = "GK".into();
        extra.x = 11;
        s.players.push(extra);
        c.players.clear();
        for p in &s.players {
            c.players.insert(
                p.id,
                crate::discipline::Player {
                    id: p.id,
                    team: p.team,
                    position: point(p),
                    role: Some(if p.is_goalkeeper() { "gk" } else { "mf" }.into()),
                    ..Default::default()
                },
            );
        }
        c.restarts[0].ball_slot = -1;
        c.restarts[1].ball_slot = -1;
        let key = |v: &Choice| serde_json::to_string(v).unwrap();
        for kind in ["throw_in", "corner"] {
            let quota = if kind == "throw_in" { 2 } else { 3 };
            for count in 0..quota * 2 {
                let mut c = c.clone();
                let active = if count < quota { 0 } else { 1 };
                let ball = if kind == "throw_in" { [5, -1] } else { [11, 0] };
                c.restarts[0].corner_cover = Some(vec![]);
                c.restarts[1].corner_cover = Some(vec![]);
                c.restarts[active as usize].turns_remaining = (quota - count % quota) as f32;
                c.restarts[1 - active as usize].turns_remaining = 0.;
                c.restarts[0].phase = Some(crate::arrangements::Phase {
                    kind: kind.into(),
                    kick_team: 0,
                    active_team: active,
                    move_count: count,
                    throw_range: if kind == "throw_in" && count > 0 {
                        Some(3.)
                    } else {
                        None
                    },
                    ball,
                    wall_position: None,
                    penalty: None,
                    victim_link_id: None,
                });
                let offered = choices(&s, &c).unwrap();
                let actual: BTreeSet<_> = offered.iter().map(key).collect();
                assert_eq!(actual.len(), offered.len(), "no duplicate choices");
                let mut expected = BTreeSet::new();
                let mut consider = |choice| {
                    if preview(&s, &c, &choice).is_ok() {
                        expected.insert(key(&choice));
                    }
                };
                consider(Choice::Skip);
                for p in &s.players {
                    let mut tiles: Vec<_> =
                        (0..12).flat_map(|x| (0..7).map(move |y| [x, y])).collect();
                    tiles.push(ball);
                    for position in tiles {
                        consider(Choice::Place {
                            player: p.id,
                            position,
                        });
                        for target in &s.players {
                            consider(Choice::Cover {
                                player: p.id,
                                position,
                                target: target.id,
                            });
                        }
                    }
                }
                assert_eq!(actual, expected, "{kind} counter {count}");
                assert_eq!(offered.contains(&Choice::Skip), count > 0);
                if kind == "corner" && active == 1 {
                    assert!(offered.contains(&Choice::Cover {
                        player: 102,
                        position: [9, 3],
                        target: 2
                    }));
                    assert!(offered.contains(&Choice::Cover {
                        player: 102,
                        position: [9, 3],
                        target: 4
                    }));
                    assert!(!offered.contains(&Choice::Place {
                        player: 102,
                        position: [9, 2]
                    }));
                }
            }
        }
    }
    #[test]
    fn native_restart_ui_gates_skip_until_taker_selection_and_disallows_ended_periods() {
        for kind in ["throw_in", "corner"] {
            let (mut s, mut c) = fixture();
            if kind == "corner" {
                crate::arrangements::begin_phase(&mut s, &mut c, kind, 0, [11, 0]).unwrap();
            }
            let before = serde_json::to_value(&c).unwrap();
            assert!(preview(&s, &c, &Choice::Skip)
                .err()
                .unwrap()
                .contains("taker"));
            assert_eq!(serde_json::to_value(&c).unwrap(), before);
            c.turn_state.as_mut().unwrap().terminated = true;
            assert!(preview(
                &s,
                &c,
                &Choice::Place {
                    player: 3,
                    position: c.restarts[0].phase.as_ref().unwrap().ball
                }
            )
            .is_err());
        }
    }
    #[test]
    fn native_corner_attack_and_defensive_marking_feed_the_final_corner_state() {
        let (mut s, mut c) = fixture();
        for r in &mut c.restarts {
            r.corner_cover = Some(vec![]);
        }
        crate::arrangements::begin_phase(&mut s, &mut c, "corner", 0, [11, 0]).unwrap();
        let before = serde_json::to_value(&c).unwrap();
        let kicker = preview(
            &s,
            &c,
            &Choice::Place {
                player: 3,
                position: [11, 0],
            },
        )
        .unwrap();
        assert_eq!(kicker.contact_context.restarts[0].ball_slot, 2);
        assert!(kicker.contact_context.restarts[0]
            .phase
            .as_ref()
            .unwrap()
            .throw_range
            .is_none());
        assert!(
            preview(
                &kicker.scene,
                &kicker.contact_context,
                &Choice::Place {
                    player: 2,
                    position: [11, 3]
                }
            )
            .is_err(),
            "cannot displace opposing goalkeeper"
        );
        let attack = preview(
            &kicker.scene,
            &kicker.contact_context,
            &Choice::Place {
                player: 2,
                position: [10, 3],
            },
        )
        .unwrap();
        let defence = preview(&attack.scene, &attack.contact_context, &Choice::Skip).unwrap();
        assert_eq!(defence.active_team, 1);
        assert!(
            preview(
                &defence.scene,
                &defence.contact_context,
                &Choice::Place {
                    player: 103,
                    position: [9, 2]
                }
            )
            .is_err(),
            "adjacent attacker requires explicit marking confirmation"
        );
        assert!(
            preview(
                &defence.scene,
                &defence.contact_context,
                &Choice::Cover {
                    player: 103,
                    position: [8, 3],
                    target: 2
                }
            )
            .is_err(),
            "marking target must be adjacent"
        );
        let marked = preview(
            &defence.scene,
            &defence.contact_context,
            &Choice::Cover {
                player: 103,
                position: [9, 2],
                target: 2,
            },
        )
        .unwrap();
        assert_eq!(
            marked.contact_context.restarts[1].corner_cover.as_deref(),
            Some(
                [CoverRecord {
                    source: 103,
                    target: 2,
                    p0: [9, 2],
                    p1: [10, 3]
                }]
                .as_slice()
            )
        );
        assert!(marked.contact_context.players[&103].unavailable);
        let placed = preview(
            &marked.scene,
            &marked.contact_context,
            &Choice::Place {
                player: 102,
                position: [8, 5],
            },
        )
        .unwrap();
        let ready = preview(&placed.scene, &placed.contact_context, &Choice::Skip).unwrap();
        assert!(ready.ready_for_play);
        assert_eq!(ready.active_team, 0);
        assert_eq!(ready.contact_context.restarts[0].turns_remaining, 2.);
        assert!(ready.contact_context.restarts[0].corner);
        assert_eq!(
            ready.contact_context.restarts[1]
                .corner_cover
                .as_ref()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            ready.contact_context.restarts[0]
                .field_counters
                .as_ref()
                .unwrap()
                .required("corner_count")
                .unwrap(),
            &Value::Number(1.)
        );
        assert_eq!(ready.contact_context.game.duration, c.game.duration);
        assert_eq!(
            ready
                .scene
                .players
                .iter()
                .map(|p| p.energy)
                .collect::<Vec<_>>(),
            s.players.iter().map(|p| p.energy).collect::<Vec<_>>()
        );
        assert_eq!(
            serde_json::to_value(&ready.contact_context.campaign_generator).unwrap(),
            serde_json::to_value(&c.campaign_generator).unwrap()
        );
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn native_throw_placements_switch_control_without_advancing_clock_energy_or_rng() {
        let (s, c) = fixture();
        let before = serde_json::to_value(&c).unwrap();
        let first = preview(
            &s,
            &c,
            &Choice::Place {
                player: 3,
                position: [5, -1],
            },
        )
        .unwrap();
        let p = first.contact_context.restarts[0].phase.as_ref().unwrap();
        assert_eq!((p.move_count, p.throw_range), (1, Some(3.)));
        assert_eq!(
            first.contact_context.game.ball_team_turn, -1,
            "set_ball_team_turn runs at phase handoff, not thrower selection"
        );
        assert!(first.contact_context.players[&3].unavailable);
        assert!(
            preview(
                &first.scene,
                &first.contact_context,
                &Choice::Place {
                    player: 1,
                    position: [5, 0]
                }
            )
            .is_err(),
            "keeper cannot place"
        );
        assert!(
            preview(
                &first.scene,
                &first.contact_context,
                &Choice::Place {
                    player: 2,
                    position: [5, 3]
                }
            )
            .is_err(),
            "receiver beyond captured throw range"
        );
        let second = preview(
            &first.scene,
            &first.contact_context,
            &Choice::Place {
                player: 2,
                position: [5, 1],
            },
        )
        .unwrap();
        assert_eq!(second.active_team, 1);
        assert_eq!(second.contact_context.restarts[1].turns_remaining, 2.);
        assert_eq!(second.contact_context.game.ball_team_turn, 0);
        assert!(!second.contact_context.players[&3].unavailable);
        let third = preview(
            &second.scene,
            &second.contact_context,
            &Choice::Place {
                player: 103,
                position: [5, 2],
            },
        )
        .unwrap();
        assert!(third.contact_context.players[&103].unavailable);
        assert!(
            preview(
                &third.scene,
                &third.contact_context,
                &Choice::Place {
                    player: 103,
                    position: [6, 2]
                }
            )
            .is_err(),
            "one placement per player per phase"
        );
        let ready = preview(&third.scene, &third.contact_context, &Choice::Skip).unwrap();
        assert!(ready.ready_for_play);
        assert_eq!(ready.active_team, 0);
        assert_eq!(ready.contact_context.restarts[0].turns_remaining, 3.);
        assert!(ready.contact_context.restarts[0].throw_in);
        assert!(ready.contact_context.restarts[0].phase.is_none());
        assert!(ready
            .contact_context
            .players
            .values()
            .all(|p| !p.unavailable));
        assert!(
            !ready
                .contact_context
                .turn_state
                .as_ref()
                .unwrap()
                .restart_active
        );
        assert_eq!(ready.contact_context.game.duration, c.game.duration);
        assert_eq!(
            serde_json::to_value(&ready.contact_context.campaign_generator).unwrap(),
            serde_json::to_value(&c.campaign_generator).unwrap()
        );
        assert_eq!(
            ready
                .scene
                .players
                .iter()
                .map(|p| p.energy)
                .collect::<Vec<_>>(),
            s.players.iter().map(|p| p.energy).collect::<Vec<_>>()
        );
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
        let mut next_scene = ready.scene;
        next_scene.actor = 3;
        next_scene.ball = 3;
        next_scene.action = "throwin".into();
        next_scene.target = [5, 1];
        let mut snapshot: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.generator.words.fill(0);
        snapshot.generator.cursor = 0;
        snapshot.balanced = false;
        let played =
            crate::movement::forecast(&next_scene, &snapshot, &ready.contact_context).unwrap();
        assert_eq!(
            point(played.players.iter().find(|p| p.id == 3).unwrap()),
            [5, 0],
            "completed placements feed the throw-in and taker return"
        );
    }
    #[test]
    fn native_taker_return_uses_euclidean_distance_scan_order_and_rejected_ball_exclusion() {
        for reject in [false, true] {
            let (mut s, mut c) = fixture();
            for (id, at) in [(3, [5, -1]), (2, [5, 0]), (102, [4, 0]), (103, [6, 0])] {
                let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
                p.x = at[0];
                p.y = at[1];
                c.players.get_mut(&id).unwrap().position = at;
            }
            c.players.get_mut(&3).unwrap().reject_ball = reject;
            let before = c.campaign_generator.clone();
            let energies = s.players.iter().map(|p| p.energy).collect::<Vec<_>>();
            let at = return_taker(&mut s, &mut c, 3, [5, -1], [5, 1]).unwrap();
            assert_eq!(
                at,
                if reject { [3, 0] } else { [5, 1] },
                "strict Euclidean distance, x then y ties"
            );
            assert_eq!(c.players[&3].position, at);
            assert_eq!(
                s.players.iter().map(|p| p.energy).collect::<Vec<_>>(),
                energies
            );
            assert_eq!(
                serde_json::to_value(&c.campaign_generator).unwrap(),
                serde_json::to_value(&before).unwrap()
            );
        }
    }
    #[test]
    fn native_receiver_placement_displaces_opponent_using_the_first_escape_square() {
        let (s, c) = fixture();
        let mut first = preview(
            &s,
            &c,
            &Choice::Place {
                player: 3,
                position: [5, -1],
            },
        )
        .unwrap();
        let opponent = first
            .scene
            .players
            .iter_mut()
            .find(|p| p.id == 103)
            .unwrap();
        opponent.x = 5;
        opponent.y = 1;
        first
            .contact_context
            .players
            .get_mut(&103)
            .unwrap()
            .position = [5, 1];
        let placed = preview(
            &first.scene,
            &first.contact_context,
            &Choice::Place {
                player: 2,
                position: [5, 1],
            },
        )
        .unwrap();
        assert_eq!(
            point(placed.scene.players.iter().find(|p| p.id == 103).unwrap()),
            [6, 1]
        );
        assert_eq!(
            point(placed.scene.players.iter().find(|p| p.id == 2).unwrap()),
            [5, 1]
        );
        assert_eq!(placed.contact_context.players[&103].position, [6, 1]);
    }
    #[test]
    fn native_corner_skip_restores_three_defending_placements_then_two_corner_actions() {
        let (mut s, mut c) = fixture();
        crate::arrangements::begin_phase(&mut s, &mut c, "corner", 0, [11, 0]).unwrap();
        c.restarts[0].phase.as_mut().unwrap().move_count = 1;
        c.restarts[0].turns_remaining = 2.;
        c.restarts[0].ball_slot = 2;
        let defended = preview(&s, &c, &Choice::Skip).unwrap();
        assert_eq!(defended.active_team, 1);
        assert_eq!(defended.contact_context.restarts[1].turns_remaining, 3.);
        assert_eq!(
            defended.contact_context.restarts[0]
                .phase
                .as_ref()
                .unwrap()
                .move_count,
            3
        );
        let ready = preview(&defended.scene, &defended.contact_context, &Choice::Skip).unwrap();
        assert!(ready.ready_for_play);
        assert_eq!(ready.contact_context.restarts[0].turns_remaining, 2.);
        assert!(ready.contact_context.restarts[0].corner);
    }
}
