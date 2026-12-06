//! Open-play crossing model from the installed action_crossing and bounce scripts.
use crate::play_calculator::{
    beat, invalid, max_roll, point, roll_range, Analysis, Contest, Footballer, Outcome, Scene,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct ReplayStage {
    pub label: String,
    pub potential: u32,
    pub roll: f64,
    pub against: Option<u32>,
}
#[derive(Serialize)]
pub struct Replay {
    pub native_logic: crate::native_ai_runtime::Resets,
    pub outcome: String,
    pub turn_summary: Option<String>,
    pub success: bool,
    pub stages: Vec<ReplayStage>,
    pub raw: Vec<u32>,
    pub start_index: u32,
    pub next_index: u32,
    pub history: Vec<i32>,
    pub warnings: Vec<String>,
    pub players: Vec<Footballer>,
    pub ball_owner: Option<u32>,
    pub ball_position: [i32; 2],
    pub last_touch: u8,
    pub snapshot: crate::draw_forecast::Snapshot,
    pub contact_context: Option<crate::discipline::Captured>,
}

/// Replays the crossing decision sequence against a clone of the captured generator.
pub fn forecast(
    scene: &Scene,
    snapshot: &crate::draw_forecast::Snapshot,
) -> crate::format::Result<Replay> {
    forecast_with_context(scene, snapshot, None)
}
/// Cross eligibility shared with search; does not consume RNG or mutate state.
pub(crate) fn validate_context(
    scene: &Scene,
    c: &crate::discipline::Captured,
) -> crate::format::Result<()> {
    if let Some(reason) = crate::turns::opening_actor_reason(scene, c) {
        return Err(reason.into());
    }
    if c.players
        .get(&scene.actor)
        .is_some_and(|n| n.unavailable || n.card == 2)
    {
        return Err("This player is unavailable for another action this turn".into());
    }
    if c.ball_head || c.ball_hand {
        return Err("A cross is unavailable while the ball is held or in aerial possession".into());
    }
    for p in scene.players.iter().filter(|p| p.wall) {
        if !c.wall_members[p.team as usize]
            .iter()
            .any(|m| m.player == p.id && m.position == point(p))
            || !c.walls[p.team as usize].contains(&point(p))
        {
            return Err(
                "The captured wall no longer matches the board; read the running game again".into(),
            );
        }
    }
    Ok(())
}
/// The native wall member order comes from the live restart context.
pub fn forecast_with_context(
    scene: &Scene,
    snapshot: &crate::draw_forecast::Snapshot,
    context: Option<&crate::discipline::Captured>,
) -> crate::format::Result<Replay> {
    let mut normalized = context.cloned();
    if let Some(c) = &mut normalized {
        crate::pressing::synchronize(c)?;
    }
    let context = normalized.as_ref();
    let progress = context.is_some_and(|c| c.restarts.iter().any(|r| r.roster.is_some()));
    snapshot.validate()?;
    let validation = crate::play_calculator::calculate(scene)?;
    if scene.action != "cross" || !validation.legal {
        return Err(validation.reason);
    }
    if let Some(c) = context {
        crate::sporting_anger::validate(c)?;
        crate::skill_state::validate(c)?;
        validate_context(scene, c)?;
    }
    let mut prepared_scene = scene.clone();
    let mut prepared_context = context.cloned();
    let mut rng = snapshot.clone();
    let mut raw = vec![];
    let corner_events = if let Some(c) = prepared_context.as_mut() {
        let team = prepared_scene
            .players
            .iter()
            .find(|p| p.id == prepared_scene.actor)
            .unwrap()
            .team;
        crate::turns::begin(c, team)?;
        crate::corner_cover::execute(&mut prepared_scene, c, &mut rng, &mut raw)?
    } else {
        vec![]
    };
    // action_crossing's allocation derives its flight from the crosser,
    // independently of the selected input player followed by corner pushes.
    let crosser = prepared_scene
        .players
        .iter()
        .find(|p| p.id == prepared_scene.actor)
        .unwrap();
    prepared_scene.target = flank(crosser)
        .ok_or("Corner contest displaced the crosser off the flank")?
        .0;
    let scene = &prepared_scene;
    let context = prepared_context.as_ref();
    let mut s = scene.clone();
    s.rng = match snapshot.low_random {
        1 => "reduced",
        3 => "reduced_plus",
        _ => "normal",
    }
    .into();
    for p in &mut s.players {
        p.attributes = std::array::from_fn(|i| {
            crate::native_math::effective_attribute(
                p.attributes[i],
                p.post_condition_attributes[i],
                p.energy,
                &s.weather,
                i,
            )
        });
    }
    let a = s.players.iter().find(|p| p.id == s.actor).unwrap();
    let mut contact_context = context.cloned();
    if let Some(c) = &mut contact_context {
        // execute_action deliberately suppresses a previous pass for a cross;
        // a headed goal credits the crosser through crossing's own callback.
        crate::action_progress::begin_pass_trace(c, a.team as usize, "cross")?;
    }
    let (_, factor) = flank(a).unwrap();
    let mut stages = vec![];
    for e in corner_events {
        let name = |id| {
            scene
                .players
                .iter()
                .find(|p| p.id == id)
                .unwrap()
                .name
                .as_str()
        };
        stages.push(ReplayStage {
            label: format!(
                "{} / {} · {}",
                name(e.target),
                name(e.marker),
                if e.rolls.is_none() {
                    "marking cancelled"
                } else if e.moved {
                    "attacker displaced"
                } else {
                    "attacker holds position"
                }
            ),
            potential: e.potentials.map_or(0, |v| v[0]),
            roll: e.rolls.map_or(0., |r| r[0] as f64),
            against: e.rolls.map(|r| r[1]),
        });
    }
    let pass = max_roll(a.attributes[1]);
    let pr = rng.roll(pass, a.giftedness, a.team, &mut raw);
    let cr = rng.neutral_roll(factor, &mut raw);
    stages.push(ReplayStage {
        label: format!("{} · delivery", a.name),
        potential: pass,
        roll: pr as f64,
        against: Some(cr),
    });
    stages.push(ReplayStage {
        label: "Cross factor · shared".into(),
        potential: factor,
        roll: cr as f64,
        against: None,
    });
    let mut outcome = "Cross passes all aerial contenders".to_string();
    let mut success = false;
    let mut turn_summary = None;
    let mut missing_keeper_refresh = false;
    let mut projected = scene.clone();
    let mut energy = BTreeMap::<u32, Vec<f64>>::from([(a.id, vec![8.])]);
    let mut ball_owner = None;
    let mut ball_position = s.target;
    let mut last_touch = a.team;
    let goal = [if a.team == 0 { 11 } else { 0 }, 3];
    let delivered = pr >= cr;
    let mut target = s.target;
    if !delivered {
        let forward = if a.team == 0 { 1 } else { -1 };
        let toward = if target[1] < 3 { -1 } else { 1 };
        let targets = [
            [target[0], target[1] + toward],
            [target[0] + forward, target[1] + toward],
            [target[0] + forward, target[1]],
            [target[0] + forward, target[1]],
        ];
        target = targets[rng.integer(4, &mut raw) as usize];
        ball_position = target;
        outcome = "Cross misses its flight".into();
    }
    if let Some(c) = contact_context.as_mut() {
        crate::possession::mark_forward(scene, c, a.team, point(a), target);
    }
    let mut wall_cleared = false;
    let mut last_header = None;
    let mut header_offside = None;
    if let Some((w, potential)) = flight_wall(&s, a, target) {
        let wr = rng.roll(potential, w.giftedness, w.team, &mut raw);
        stages.push(ReplayStage {
            label: format!("{} · wall header", w.name),
            potential,
            roll: wr as f64,
            against: Some(cr),
        });
        if wr >= cr {
            // The wall does not move to head the ball: crossing_intercept uses
            // its three ownward clearance choices, without an own-goal check.
            let n = rng.integer(3, &mut raw) as i32;
            ball_position = [
                (w.x + if a.team == 0 { -1 } else { 1 }).clamp(1, 10),
                (w.y - 1 + n).clamp(0, 6),
            ];
            last_touch = w.team;
            last_header = Some(w.id);
            wall_cleared = true;
            outcome = format!("Cleared by wall · {}", w.name);
        }
    }
    if delivered {
        let retreat = if a.team == 0 { -1 } else { 1 };
        for (tile, group) in headers(&s, a) {
            for h in &group {
                if group.len() == 1 {
                    energy
                        .entry(h.p.id)
                        .or_default()
                        .push(if h.depth == 0 { 7. } else { 9. });
                }
                let destination = if group.len() == 1 || h.depth == 0 {
                    tile
                } else if group.iter().any(|h| h.depth == 0) {
                    // A depth-two runner shifts to the middle only when its
                    // contest is actually reached while the flight is live.
                    point(h.p)
                } else if h.depth == 2 {
                    [tile[0] + retreat, tile[1]]
                } else {
                    tile
                };
                if let Some(p) = projected.players.iter_mut().find(|p| p.id == h.p.id) {
                    p.x = destination[0];
                    p.y = destination[1];
                }
            }
        }
    }
    if delivered && !wall_cleared {
        'flight: for (tile, mut group) in headers(&s, a) {
            // find_kick2 appends moving candidates before a stationary front-row player.
            group.sort_by_key(|h| std::cmp::Reverse(h.depth));
            let mut rolls = vec![];
            if group.iter().any(|h| h.depth == 0) {
                for h in group.iter().filter(|h| h.depth == 2) {
                    if let Some(p) = projected.players.iter_mut().find(|p| p.id == h.p.id) {
                        p.x = tile[0] + if a.team == 0 { -1 } else { 1 };
                        p.y = tile[1];
                    }
                }
            }
            for h in &group {
                if group.len() > 1 {
                    energy
                        .entry(h.p.id)
                        .or_default()
                        .push(if h.depth == 0 { 11. } else { 12. });
                }
                let r = rng.roll(h.potential, h.p.giftedness, h.p.team, &mut raw);
                stages.push(ReplayStage {
                    label: format!("{} · header", h.p.name),
                    potential: h.potential,
                    roll: r as f64,
                    against: Some(cr),
                });
                rolls.push(r);
            }
            let Some((i, &hr)) = rolls
                .iter()
                .enumerate()
                .max_by_key(|(i, r)| (**r, std::cmp::Reverse(group[*i].depth)))
            else {
                continue;
            };
            if let Some(c) = contact_context.as_mut().filter(|_| progress) {
                // A contested row awards struggle XP even if neither player
                // reaches the flight. Only its winner gets crossing XP.
                if group.len() > 1 {
                    crate::action_progress::success(
                        c,
                        group[i].p.id,
                        crate::action_progress::cross_score("struggle"),
                    )?;
                    for (j, h) in group.iter().enumerate() {
                        crate::action_progress::experience(
                            c,
                            h.p.id,
                            "struggle",
                            u8::from(j == i),
                            None,
                        )?;
                    }
                }
                crate::action_progress::experience(
                    c,
                    group[i].p.id,
                    "crossing",
                    u8::from(hr >= cr),
                    None,
                )?;
            }
            if hr < cr {
                continue;
            }
            let h = &group[i];
            last_header = Some(h.p.id);
            if h.p.team == a.team {
                if let Some(c) = contact_context.as_ref() {
                    let actor = s.players.iter().position(|p| p.id == a.id).unwrap();
                    let receiver = s.players.iter().position(|p| p.id == h.p.id).unwrap();
                    if crate::possession::pass_offside(&s, c, actor, receiver) {
                        header_offside = Some((h.p.id, point(h.p)));
                    }
                }
            }
            // Native interception moves the selected aerial player onto the front row.
            if let Some(p) = projected.players.iter_mut().find(|p| p.id == h.p.id) {
                p.x = tile[0];
                p.y = tile[1];
            }
            if group.len() > 1 {
                let retreat = if a.team == 0 { -1 } else { 1 };
                for other in group.iter().filter(|other| other.p.id != h.p.id) {
                    if let Some(p) = projected.players.iter_mut().find(|p| p.id == other.p.id) {
                        p.x = tile[0] + retreat;
                        p.y = tile[1];
                    }
                }
            }
            last_touch = h.p.team;
            if h.p.team != a.team {
                if h.depth > 0 {
                    let r = rng.unit(&mut raw);
                    stages.push(ReplayStage {
                        label: "Deflection check · own goal above 0.98".into(),
                        potential: 1,
                        roll: r,
                        against: None,
                    });
                    if r > 0.9800000190734863 {
                        outcome = format!("Own goal by {}", h.p.name);
                        success = true;
                        ball_position = goal;
                        break;
                    }
                    let ys = [4, 2, 5, 1];
                    ball_position = [goal[0], ys[rng.integer(4, &mut raw) as usize]];
                } else {
                    let n = rng.integer(3, &mut raw) as i32;
                    ball_position = [
                        (tile[0] + if a.team == 0 { -1 } else { 1 }).clamp(1, 10),
                        (tile[1] - 1 + n).clamp(0, 6),
                    ];
                }
                outcome = format!("Cleared by {}", h.p.name);
                break;
            }
            if let Some(c) = contact_context.as_mut() {
                crate::action_progress::kick(c, h.p.team as usize, false)?;
            }
            if h.depth > 0 {
                let r = rng.unit(&mut raw);
                stages.push(ReplayStage {
                    label: "Header accuracy · on target below 0.90".into(),
                    potential: 1,
                    roll: r,
                    against: None,
                });
                if r >= 0.8999999761581421 {
                    let ys = [4, 2, 5, 1];
                    ball_position = [goal[0], ys[rng.integer(4, &mut raw) as usize]];
                    outcome = format!("{} heads off target", h.p.name);
                    break;
                }
            }
            let goal = [if a.team == 0 { 11 } else { 0 }, 3];
            if let Some(k) = s
                .players
                .iter()
                .find(|p| p.team != a.team && point(p) == goal)
            {
                let original = scene.players.iter().find(|p| p.id == k.id).unwrap();
                let native = contact_context.as_ref().and_then(|c| c.players.get(&k.id));
                let (kp, refreshed) = cloned_keeper_potential(scene, original, native, k)?;
                missing_keeper_refresh |= !refreshed;
                // check_param queues the passive Control attribute's energy2.
                energy.entry(k.id).or_default().push(2.);
                let kr = rng.roll(kp, k.giftedness, k.team, &mut raw);
                if let Some(c) = contact_context.as_mut() {
                    crate::sporting_anger::duel(c, [h.p.id, k.id], [h.potential, kp], [hr, kr]);
                    if progress {
                        crate::action_progress::experience(
                            c,
                            k.id,
                            "protect",
                            u8::from(kr > hr),
                            None,
                        )?;
                        if kr > hr {
                            // Native crossing calls stat_save, without score_save.
                            crate::action_progress::save_stat(c, k.id, point(k))?;
                        }
                    }
                }
                stages.push(ReplayStage {
                    label: format!("{} · goalkeeper", k.name),
                    potential: kp,
                    roll: kr as f64,
                    against: Some(hr),
                });
                if kr > hr {
                    last_touch = k.team;
                    if kr < hr + 20 {
                        let direction = rng.unit(&mut raw);
                        let inward = if a.team == 0 { -1 } else { 1 };
                        let sign = (goal[1] - a.y).signum();
                        let near = [goal[0] + inward, goal[1] - sign];
                        let far = [
                            [goal[0] + inward, goal[1] - 2 * sign],
                            [goal[0] + 2 * inward, goal[1] - sign],
                            [goal[0] + 2 * inward, goal[1] - 2 * sign],
                            [goal[0], goal[1] - sign],
                            [goal[0], goal[1] - 2 * sign],
                        ];
                        ball_position = if direction < 0.75 {
                            rng.integer(1, &mut raw);
                            near
                        } else {
                            far[rng.integer(5, &mut raw) as usize]
                        };
                        outcome = format!("{} parries the header", k.name);
                    } else {
                        ball_position = point(k);
                        ball_owner = Some(k.id);
                        outcome = format!("{} catches the header", k.name);
                    }
                    break 'flight;
                }
            }
            outcome = format!("Goal · header by {}", h.p.name);
            success = true;
            ball_position = goal;
            break;
        }
    }
    // The native offside closure is evaluated after the complete aerial
    // sequence, including a header/keeper duel, and overrides any goal.
    if header_offside.is_some() {
        success = false;
    }
    if let Some(c) = contact_context.as_mut().filter(|_| progress) {
        crate::action_progress::experience(
            c,
            a.id,
            "action_crossing",
            if success { 2 } else { 0 },
            None,
        )?;
        if success {
            let id = last_header.ok_or("Missing native crossing goal last touch")?;
            crate::action_progress::goal_pass(c, a.id)?;
            if s.players.iter().find(|p| p.id == id).unwrap().team == a.team {
                crate::action_progress::goal(c, id, true)?;
                crate::action_progress::goal_stat(c, id)?;
                crate::action_progress::record_scorer(c, a.team as usize, id)?;
            } else {
                crate::action_progress::self_goal(c, id, true)?;
            }
        } else if header_offside.is_none() {
            if let Some(id) = last_header {
                let own = s.players.iter().find(|p| p.id == id).unwrap().team == a.team;
                crate::action_progress::success(
                    c,
                    id,
                    crate::action_progress::cross_score(if own { "kick" } else { "intercept" }),
                )?;
            }
        }
        crate::action_progress::clear_learning(c, None)?;
    }
    let mut pending_free_kick = None;
    if let Some((id, ball)) = header_offside {
        let c = contact_context.as_mut().unwrap();
        let target = projected.players.iter().position(|p| p.id == id).unwrap();
        let offside = crate::possession::execute_offside(
            &mut projected,
            c,
            &mut rng,
            &mut raw,
            target,
            ball,
            a.team,
        )?;
        ball_owner = if offside.reset_ball {
            None
        } else {
            Some(scene.ball)
        };
        ball_position = if offside.reset_ball {
            ball
        } else {
            context.unwrap().ball_position
        };
        if offside.reset_ball {
            pending_free_kick = Some(1 - a.team);
        }
        outcome = if offside.ended {
            "Half ends after offside"
        } else {
            "Offside · free kick"
        }
        .into();
        for e in offside.effects {
            stages.push(ReplayStage {
                label: format!("{} · {}", projected.players[e.player].name, e.detail),
                potential: 0,
                roll: 0.,
                against: None,
            });
        }
        for (i, tile) in offside.moves {
            stages.push(ReplayStage {
                label: format!(
                    "{} · offside reposition to {},{}",
                    projected.players[i].name, tile[0], tile[1]
                ),
                potential: 0,
                roll: 0.,
                against: None,
            });
        }
    }
    let completion_owner = if success {
        Some(scene.ball)
    } else {
        ball_owner
    };
    let completion_tile = if success {
        context.map_or(point(a), |c| c.ball_position)
    } else {
        ball_position
    };
    if let Some(c) = contact_context
        .as_mut()
        .filter(|_| header_offside.is_none())
    {
        let effects = if let Some(id) = ball_owner {
            let target = projected.players.iter().position(|p| p.id == id).unwrap();
            crate::possession::reset_offside(c);
            crate::possession::set_ball(&mut projected, c, target, true, a.team)?
        } else if !success {
            crate::possession::reset_ball(&projected, c)?
        } else {
            vec![]
        };
        for e in effects {
            stages.push(ReplayStage {
                label: format!("{} · {}", projected.players[e.player].name, e.detail),
                potential: 0,
                roll: 0.,
                against: None,
            });
        }
    }
    if let Some(c) = contact_context.as_mut() {
        if !success && header_offside.is_none() {
            let moves = crate::movement::disperse_wall(
                &mut projected,
                c,
                &mut rng,
                &mut raw,
                ball_position,
                a.team,
            )?;
            for (i, tile) in moves {
                stages.push(ReplayStage {
                    label: format!(
                        "{} · wall dispersal to {}{}",
                        projected.players[i].name,
                        (b'A' + tile[0] as u8) as char,
                        tile[1] + 1
                    ),
                    potential: 0,
                    roll: 0.,
                    against: None,
                });
            }
        }
        let boundary = ball_position[1] < 0
            || ball_position[1] > 6
            || ((ball_position[0] == 0 || ball_position[0] == 11) && ball_position[1] != 3);
        if !success && !boundary && header_offside.is_none() {
            if let Some((i, tile)) =
                crate::movement::sweeper_move(&mut projected, c, ball_position, a.team)
            {
                energy.entry(projected.players[i].id).or_default().push(2.);
                stages.push(ReplayStage {
                    label: format!(
                        "{} · sweeper shift to {}{}",
                        projected.players[i].name,
                        (b'A' + tile[0] as u8) as char,
                        tile[1] + 1
                    ),
                    potential: 0,
                    roll: 0.,
                    against: None,
                });
            }
        }
        c.ball_position = completion_tile;
        if !success && header_offside.is_none() {
            if ball_owner.is_none() {
                c.ball_hand = false;
            }
            c.ball_head = false;
        }
        for p in &projected.players {
            if let Some(n) = c.players.get_mut(&p.id) {
                n.position = point(p);
                n.energy = p.energy as f32;
            }
        }
    }
    for p in &mut projected.players {
        if let Some(entries) = energy.get(&p.id) {
            let native = context.and_then(|c| c.players.get(&p.id));
            let duration = context.map(|c| c.game.action_duration as f64).unwrap_or(2.);
            crate::movement::apply_action_energy(p, native, &scene.weather, duration, entries);
            if let Some(c) = contact_context.as_mut() {
                let active_team = a.team;
                if let Some(n) = c.players.get_mut(&p.id) {
                    crate::turn_patches::refresh_player(
                        p,
                        n,
                        &scene.weather,
                        completion_owner,
                        active_team,
                        c.game.teams[p.team as usize].red_cards,
                        scene.genius_factor,
                    )?;
                }
            }
        }
    }
    if let Some(c) = contact_context.as_mut() {
        if !success
            && context.is_some_and(|c| {
                c.restarts[a.team as usize].corner || c.restarts[a.team as usize].throw_in
            })
        {
            let at = crate::restart_decisions::return_taker(
                &mut projected,
                c,
                a.id,
                point(a),
                ball_position,
            )?;
            stages.push(ReplayStage {
                label: format!("{} · restart taker returns to {},{}", a.name, at[0], at[1]),
                potential: 0,
                roll: 0.,
                against: None,
            });
        }
        crate::turns::complete_action_fields(&projected, c, completion_owner, a.team);
        for e in crate::turn_patches::update_action(&mut projected, c, completion_owner, -1, None)?
        {
            stages.push(ReplayStage {
                label: format!("{} · {}", projected.players[e.player].name, e.detail),
                potential: 0,
                roll: 0.,
                against: None,
            });
        }
        for e in crate::turn_patches::cancel_moved_ball(
            &mut projected,
            c,
            completion_owner,
            completion_tile,
        )? {
            stages.push(ReplayStage {
                label: format!("{} · {}", projected.players[e.player].name, e.detail),
                potential: 0,
                roll: 0.,
                against: None,
            });
        }
        let actor = projected.players.iter().position(|p| p.id == a.id).unwrap();
        if crate::turns::complete_availability(&projected, c, actor, !success, false) {
            stages.push(ReplayStage {
                label: format!("{} · cannot act again this turn", a.name),
                potential: 0,
                roll: 0.,
                against: None,
            });
        }
        for p in &projected.players {
            if let Some(n) = c.players.get_mut(&p.id) {
                n.energy = p.energy as f32;
            }
        }
    }
    let mut acquisition_offside = header_offside.is_some();
    if !success
        && header_offside.is_none()
        && ball_owner.is_none()
        && (0..=11).contains(&ball_position[0])
        && ((1..=10).contains(&ball_position[0]) || ball_position[1] == 3)
        && (0..=6).contains(&ball_position[1])
    {
        if let Some(c) = contact_context.as_mut() {
            if let Some(take) = crate::possession::acquire(
                &mut projected,
                c,
                &mut rng,
                &mut raw,
                ball_position,
                a.team,
            )? {
                for e in take.effects {
                    stages.push(ReplayStage {
                        label: format!("{} · {}", projected.players[e.player].name, e.detail),
                        potential: 0,
                        roll: 0.,
                        against: None,
                    });
                }
                if let Some(offside) = take.offside {
                    for e in offside.effects {
                        stages.push(ReplayStage {
                            label: format!("{} · {}", projected.players[e.player].name, e.detail),
                            potential: 0,
                            roll: 0.,
                            against: None,
                        });
                    }
                    if offside.reset_ball {
                        pending_free_kick = Some(1 - projected.players[take.target].team);
                    }
                    acquisition_offside = true;
                    outcome = if offside.ended {
                        "Half ends after offside"
                    } else {
                        "Offside · free kick"
                    }
                    .into();
                    for (i, tile) in offside.moves {
                        stages.push(ReplayStage {
                            label: format!(
                                "{} · offside reposition to {},{}",
                                projected.players[i].name, tile[0], tile[1]
                            ),
                            potential: 0,
                            roll: 0.,
                            against: None,
                        });
                    }
                } else {
                    ball_owner = Some(projected.players[take.target].id);
                    stages.push(ReplayStage {
                        label: format!(
                            "{} · collects the loose ball",
                            projected.players[take.target].name
                        ),
                        potential: 0,
                        roll: 0.,
                        against: None,
                    });
                }
                crate::turns::sync_ball_slots(&projected, c, ball_owner);
            }
        }
    }
    if let Some(c) = contact_context.as_mut() {
        crate::action_progress::possession_tick(c)?;
    }
    let extra_point = contact_context
        .as_mut()
        .is_some_and(|c| crate::turns::prepare_advance(c, a.team, 1));
    if extra_point {
        stages.push(ReplayStage {
            label: "Extra action point granted before the next arrangement".into(),
            potential: 0,
            roll: 0.,
            against: None,
        });
    }
    let mut arranged = false;
    if let Some(c)=contact_context.as_mut() {
        if let Some(delay)=crate::match_delay::apply(&mut projected,c,&mut rng,&mut raw,
            &mut vec![],ball_owner,a.team)? {
            arranged=true;ball_owner=delay.owner;ball_position=delay.ball;
            outcome=delay.detail.clone();turn_summary=Some(delay.detail.clone());
            stages.push(ReplayStage{label:delay.detail,potential:0,roll:0.,against:None});
        }
    }
    if let Some(kick) = pending_free_kick {
        if let Some(c) = contact_context.as_mut() {
            if let Some(next) = crate::free_kicks::begin(
                &mut projected,
                c,
                &mut rng,
                &mut raw,
                kick,
                ball_position,
            )? {
                arranged = true;
                ball_owner = next.owner;
                ball_position = next.ball;
                for (i, tile) in next.moves {
                    stages.push(ReplayStage {
                        label: format!(
                            "{} · free-kick reposition at {},{}",
                            projected.players[i].name, tile[0], tile[1]
                        ),
                        potential: 0,
                        roll: 0.,
                        against: None,
                    });
                }
                turn_summary = Some(next.detail.clone());
                stages.push(ReplayStage {
                    label: next.detail,
                    potential: 0,
                    roll: 0.,
                    against: None,
                });
            }
        }
    }
    if !acquisition_offside && !arranged {
        if let Some(c) = contact_context.as_mut() {
            if let Some(next) = crate::arrangements::complete(
                &mut projected,
                c,
                success,
                ball_position,
                last_touch,
                true,
                Some((&mut rng.generator, &mut raw)),
            )? {
                arranged = true;
                ball_owner = next.owner;
                ball_position = next.ball;
                for (i, tile) in next.moves {
                    stages.push(ReplayStage {
                        label: format!(
                            "{} · restart formation at {},{}",
                            projected.players[i].name, tile[0], tile[1]
                        ),
                        potential: 0,
                        roll: 0.,
                        against: None,
                    });
                }
                turn_summary = Some(next.detail.clone());
                stages.push(ReplayStage {
                    label: next.detail,
                    potential: 0,
                    roll: 0.,
                    against: None,
                });
            }
        }
    }
    if success && !arranged && contact_context.is_some() {
        ball_owner = completion_owner;
        ball_position = completion_tile;
    }
    if !success && !acquisition_offside && !arranged {
        if let Some(c) = contact_context.as_mut() {
            let boundary = ball_position[1] < 0
                || ball_position[1] > 6
                || ((ball_position[0] == 0 || ball_position[0] == 11) && ball_position[1] != 3);
            if !boundary {
                let advance = crate::turns::finish(
                    &mut projected,
                    c,
                    &mut rng,
                    &mut raw,
                    ball_owner,
                    &mut ball_position,
                    a.team,
                    extra_point,
                )?;
                for m in advance.moves {
                    stages.push(ReplayStage {
                        label: format!("{} · {}", projected.players[m.player].name, m.reason),
                        potential: 0,
                        roll: 0.,
                        against: None,
                    });
                }
                for e in advance.effects {
                    stages.push(ReplayStage {
                        label: format!("{} · {}", projected.players[e.player].name, e.detail),
                        potential: 0,
                        roll: 0.,
                        against: None,
                    });
                }
                if advance.updated {
                    for e in
                        crate::turn_patches::update_action(&mut projected, c, ball_owner, 0, None)?
                    {
                        stages.push(ReplayStage {
                            label: format!("{} · {}", projected.players[e.player].name, e.detail),
                            potential: 0,
                            roll: 0.,
                            against: None,
                        });
                    }
                    turn_summary = Some(
                        if advance.period_end {
                            "Period ends"
                        } else if advance.switched {
                            "Turn switches"
                        } else if advance.extra_point {
                            "Extra action point granted"
                        } else {
                            "Action point spent"
                        }
                        .into(),
                    );
                }
            }
        }
    }
    if let Some(c) = contact_context.as_mut() {
        if progress { crate::action_progress::record_score_lead(c)?; }
        c.synchronize_roster(&projected)?;
    }
    let mut warnings=vec!["Cross replay includes ball placement, captured wall dispersal, ordinary end-turn pressing, Motivation accumulation and supported effect expiry. Final restart arrangement and offside overrides remain under audit.".into()];
    if s.players.iter().any(|p| {
        context
            .and_then(|c| c.players.get(&p.id))
            .and_then(|n| n.sporting_anger.as_ref())
            .is_none()
    }) {
        warnings.push("Motivation progress was not captured for every player; refresh the running game to include new grants.".into());
    }
    if context.is_some_and(|c| {
        c.restarts[a.team as usize].corner && c.restarts[1 - a.team as usize].corner_cover.is_none()
    }) {
        warnings.push("Corner marking records were not captured; refresh the running game to include pre-kick contests.".into());
    }
    if missing_keeper_refresh {
        warnings.push("Goalkeeper refresh used scenario values because native skill/base metadata was not captured. Read the running game for the full calculation.".into());
    }
    if s.players.iter().any(|p| p.wall) && context.is_none() {
        warnings.push("Wall heading and clearance draws are replayed. Subsequent wall dispersal requires captured wall context.".into());
    }
    Ok(Replay {
        // action_crossing marks every non-goal info.failed; a goal resets at restart.
        native_logic: crate::native_ai_runtime::Resets { state: true, memory: true },
        outcome,
        turn_summary,
        success,
        stages,
        raw,
        start_index: snapshot.generator.index,
        next_index: rng.generator.index,
        history: rng.history.clone(),
        players: projected.players,
        ball_owner,
        ball_position,
        last_touch,
        snapshot: rng,
        contact_context,
        warnings,
    })
}

/// calc_gk_param runs update_man on a copy. Keep its stat refresh local;
/// check_param still charges the real keeper after the entire play.
fn cloned_keeper_potential(
    s: &Scene,
    original: &Footballer,
    native: Option<&crate::discipline::Player>,
    conditioned: &Footballer,
) -> crate::format::Result<(u32, bool)> {
    let Some(n) = native.filter(|n| n.skill_baseline.is_some()) else {
        return Ok((
            keeper_potential(s, conditioned, conditioned.attributes[3]),
            false,
        ));
    };
    let mut p = original.clone();
    let mut n = n.clone();
    let model = n
        .attribute_model
        .as_mut()
        .ok_or("Missing native goalkeeper base attributes")?;
    // Installed head_action.action_crossing_kick.gk=1, applied to BASE Control
    // before nationality, fatigue, formation and patches are rebuilt.
    model.base[3] = ((model.base[3] / 100.) as f32 * 1f32) as f64 * 100.;
    let active = if model.team_turn { p.team } else { u8::MAX };
    let ball = if model.has_ball { Some(p.id) } else { None };
    let red = model.red_cards;
    crate::turn_patches::refresh_player(
        &mut p,
        &mut n,
        &s.weather,
        ball,
        active,
        red,
        s.genius_factor,
    )?;
    let control = crate::play_calculator::effective_attributes(&p, &s.weather)[3];
    Ok((keeper_potential(s, &p, control), true))
}
fn keeper_potential(s: &Scene, p: &Footballer, control: f64) -> u32 {
    // Native calc_gk_param rounds Control before adding the integer Out GK roll.
    let control = crate::native_math::attribute_roll(control, 1.);
    let bonus = 4f32
        * (*p.abilities.get("skill_out_gk").unwrap_or(&0)) as f32
        * goalkeeper_skill_potential(s, p) as f32;
    (control as f32 + bonus).max(1.) as u32
}

struct Header<'a> {
    p: &'a Footballer,
    depth: i32,
    potential: u32,
    upper: u32,
    lower: u32,
}

pub fn skill_potential(s: &Scene, p: &Footballer) -> f64 {
    skill_potential_for(s, p, true)
}
pub(crate) fn goalkeeper_skill_potential(s: &Scene, p: &Footballer) -> f64 {
    skill_potential_for(s, p, false)
}
pub fn skill_potential_for(s: &Scene, p: &Footballer, initial: bool) -> f64 {
    let (base, before, after) = p
        .skill_modifiers
        .as_ref()
        .map(|m| (m.base, m.before_weather, m.after_weather))
        .unwrap_or((5. + p.giftedness as f64 * s.genius_factor, 0., 0.));
    let snow = if initial && s.weather == "snow" {
        p.skill_modifiers
            .as_ref()
            .and_then(|m| m.snow_penalty)
            .unwrap_or_else(|| {
                crate::native_math::snow_penalty(
                    base,
                    before,
                    p.energy,
                    p.max_energy,
                    s.genius_factor,
                )
            })
    } else {
        0.
    };
    let initial_bonus = if initial {
        p.skill_modifiers
            .as_ref()
            .map(|m| m.initial_only)
            .unwrap_or(0.)
    } else {
        0.
    };
    // Collapse the decomposition into the native action_skill(_init) field
    // before adding it to the separately rounded multiply/divide result.
    let addition = (before + after + initial_bonus - snow) as f32;
    crate::native_math::round(
        crate::native_math::skill_base(base, p.energy, p.max_energy) + addition,
    )
    .max(1.) as f64
}
pub(crate) fn head_level(p: &Footballer) -> u8 {
    let rank = *p.abilities.get("skill_head_play").unwrap_or(&0);
    let active = p.class == "CF"
        && p.class_active
        && crate::match_attributes::class_zone("cf", p.team, point(p));
    if p.head_class_bonus_included {
        if active {
            rank
        } else {
            rank.saturating_sub(1)
        }
    } else {
        rank + u8::from(active)
    }
}
pub fn flank(p: &Footballer) -> Option<([i32; 2], u32)> {
    let front = if p.team == 0 { 10 } else { 1 };
    let back = if p.team == 0 { 9 } else { 2 };
    let outer = p.y == 0 || p.y == 6;
    if p.x == if p.team == 0 { 11 } else { 0 } && outer {
        return Some(([front, if p.y < 3 { 5 } else { 1 }], 25));
    }
    if ![0, 1, 5, 6].contains(&p.y) || ![front, back].contains(&p.x) {
        return None;
    }
    Some((
        [front, if p.y < 3 { 5 } else { 1 }],
        match (p.x == front, outer) {
            (true, false) => 5,
            (true, true) => 15,
            (false, false) => 30,
            (false, true) => 40,
        },
    ))
}
/// find_kick2 checks the wall along the flight, excluding its first and last tiles.
fn flight_wall<'a>(
    s: &'a Scene,
    a: &Footballer,
    target: [i32; 2],
) -> Option<(&'a Footballer, u32)> {
    let front = if a.team == 0 { 10 } else { 1 };
    let start = [front, a.y + if a.y < 3 { 1 } else { -1 }];
    let path = crate::movement::trace(start, target);
    let mut best = None;
    for p in s.players.iter().filter(|p| p.wall && p.team != a.team) {
        if !path
            .iter()
            .take(path.len().saturating_sub(1))
            .any(|t| *t == point(p))
        {
            continue;
        }
        let potential = max_roll(25. + 4. * head_level(p) as f64 * skill_potential(s, p));
        // Native strict comparison retains the first member on equal potential.
        if best.as_ref().is_none_or(|(_, v)| potential > *v) {
            best = Some((p, potential));
        }
    }
    best
}
fn headers<'a>(s: &'a Scene, a: &Footballer) -> Vec<([i32; 2], Vec<Header<'a>>)> {
    let front = if a.team == 0 { 10 } else { 1 };
    let retreat = if a.team == 0 { -1 } else { 1 };
    let mut rows = vec![];
    let ys: Vec<i32> = if a.y < 3 {
        (2..=4).collect()
    } else {
        (2..=4).rev().collect()
    };
    for y in ys {
        if (y - a.y).abs() < 2 {
            continue;
        }
        let at = |depth| {
            s.players
                .iter()
                .find(|p| !p.wall && p.id != a.id && p.x == front + depth * retreat && p.y == y)
        };
        let f = at(0);
        let m = at(1);
        let b = at(2);
        let mut participants = vec![];
        if let Some(p) = f {
            participants.push((p, 0));
        }
        if let Some(p) = m {
            if head_level(p) > 0
                && f.is_none_or(|f| f.team != p.team)
                && !s
                    .players
                    .iter()
                    .any(|w| w.wall && w.team != a.team && point(w) == [front, y])
            {
                participants.push((p, 1));
            }
        }
        if let Some(p) = b {
            if p.team == a.team
                && !s.players.iter().any(|w| {
                    w.wall
                        && w.team != a.team
                        && (point(w) == [front, y] || point(w) == [front + retreat, y])
                })
                && head_level(p) > 0
                && !f.is_some_and(|p| p.team == a.team)
                && !m.is_some_and(|p| p.team == a.team && head_level(p) > 0)
                && !(f.is_some() && m.is_some())
            {
                participants.push((p, 2));
            }
        }
        if participants.is_empty() {
            continue;
        }
        rows.push((
            [front, y],
            participants
                .into_iter()
                .map(|(p, depth)| {
                    let (base, level) = match depth {
                        0 => (25., 4.),
                        1 => (18., 3.),
                        _ => (12., 2.),
                    };
                    let potential =
                        max_roll(base + level * head_level(p) as f64 * skill_potential(s, p));
                    let (upper, lower) = roll_range(potential, &s.rng, p.giftedness);
                    Header {
                        p,
                        depth,
                        potential,
                        upper,
                        lower,
                    }
                })
                .collect(),
        ));
    }
    rows
}

/// Native receiving order, filtered to friendly participants. Geometry and
/// heading eligibility only; possession, actions and roll success are separate.
pub(crate) fn receiver_ids(s:&Scene,a:&Footballer)->Vec<u32> {
    headers(s,a).into_iter().flat_map(|(_,ps)|ps.into_iter().filter(|h|h.p.team==a.team).map(|h|h.p.id)).collect()
}
pub fn calculate(s: &Scene, a: &Footballer) -> Analysis {
    let Some((target, factor)) = flank(a) else {
        return invalid("Cross from an attacking flank tile or either attacking corner");
    };
    if s.target != target {
        return invalid("Select the opposite-flank crossing marker");
    }
    let rows = headers(s, a);
    if !rows
        .iter()
        .any(|(_, ps)| ps.iter().any(|h| h.p.team == a.team))
    {
        return invalid("A cross needs an eligible teammate: inside the penalty area, or with Head play in the next two columns, at least one clear tile from the crosser. Two occupied tiles ahead can block a run.");
    }
    let pass = max_roll(a.attributes[1]);
    let (pu, pl) = roll_range(pass, &s.rng, a.giftedness);
    let (fu, fl) = roll_range(factor, &s.rng, 0);
    let goal = [if a.team == 0 { 11 } else { 0 }, 3];
    let keeper = s
        .players
        .iter()
        .find(|p| p.team != a.team && point(p) == goal);
    let keeper_potential = keeper
        .map(|p| keeper_potential(s, p, p.attributes[3]))
        .unwrap_or(1);
    let (ku, kl) = keeper
        .map(|p| roll_range(keeper_potential, &s.rng, p.giftedness))
        .unwrap_or((1, 1));
    let mut goal_chance = 0.;
    let mut delivery_fail = 0.;
    let mut wall_clear = 0.;
    let wall = flight_wall(s, a, s.target);
    let mut off_target = 0.;
    let mut saved = 0.;
    let mut untouched = 0.;
    let mut clears = vec![0.; rows.len()];
    for c in fl..=fu {
        let weight = 1. / (fu - fl + 1) as f64;
        let mut reach = weight * (1. - if c <= pl { 0. } else { beat(c - 1, pu, pl) });
        delivery_fail += weight - reach;
        if let Some((p, potential)) = wall {
            let (upper, lower) = roll_range(potential, &s.rng, p.giftedness);
            let stopped = 1.
                - if c <= lower {
                    0.
                } else {
                    beat(c - 1, upper, lower)
                };
            wall_clear += reach * stopped;
            reach *= 1. - stopped;
        }
        for (i, (_, group)) in rows.iter().enumerate() {
            let mut contacted = 0.;
            for h in group {
                for r in h.lower.max(c)..=h.upper {
                    let mut chance = 1. / (h.upper - h.lower + 1) as f64;
                    for other in group {
                        if other.p.id == h.p.id {
                            continue;
                        }
                        // Native opposing-row contests favour the nearer-to-goal player on ties.
                        let ceiling = if h.depth < other.depth { r } else { r - 1 };
                        chance *= beat(ceiling, other.upper, other.lower);
                    }
                    contacted += chance;
                    let mass = reach * chance;
                    if h.p.team == a.team {
                        let on_target = if h.depth == 0 { 1. } else { 0.9 };
                        off_target += mass * (1. - on_target);
                        let score = if keeper.is_some() {
                            beat(r, ku, kl)
                        } else {
                            1.
                        };
                        goal_chance += mass * on_target * score;
                        saved += mass * on_target * (1. - score);
                    } else {
                        // A defender moving to meet the flight can deflect into their own goal.
                        let own_goal = if h.depth > 0 { 0.02 } else { 0. };
                        goal_chance += mass * own_goal;
                        clears[i] += mass * (1. - own_goal);
                    }
                }
            }
            reach *= (1. - contacted).clamp(0., 1.);
        }
        untouched += reach;
    }
    let mut contests = vec![Contest {
        label: "Cross delivery · Passing versus cross factor".into(),
        players: vec![a.id],
        attack: pu as f64,
        defence: fu as f64,
        attack_potential: pass,
        defence_potential: factor,
        attack_min: pl,
        defence_min: fl,
        tile: point(a),
        kind: "cross_delivery".into(),
    }];
    let mut outcomes = vec![
        Outcome {
            label: "Goal from cross".into(),
            probability: goal_chance,
            player: None,
        },
        Outcome {
            label: "Cross misses its flight".into(),
            probability: delivery_fail,
            player: Some(a.id),
        },
    ];
    if let Some((p, potential)) = wall {
        let (upper, lower) = roll_range(potential, &s.rng, p.giftedness);
        outcomes.push(Outcome {
            label: format!("Cleared by wall · {}", p.name),
            probability: wall_clear,
            player: Some(p.id),
        });
        contests.push(Contest {
            label: format!("Defensive wall · {}", p.name),
            players: vec![p.id],
            attack: fu as f64,
            defence: upper as f64,
            attack_potential: factor,
            defence_potential: potential,
            attack_min: fl,
            defence_min: lower,
            tile: point(p),
            kind: "cross_wall".into(),
        });
    }
    let mut notes=vec![format!("Cross factor {factor}. The opposite-flank marker selects the flight, not a receiving player. The tile next to the crosser is excluded."),"Crosses enumerate the shared cross-factor roll, successful delivery, aerial contenders in flight order, opposing-row contests, the retained heading roll versus goalkeeper Control plus Playing Out, and the 10% off-target branch for moving headers. Defender movement can cause a 2% own-goal deflection.".into(),"Head play uses this build's depth formulas: 25 + 4 × rank × skill potential, 18 + 3 × rank × potential, and 12 + 2 × rank × potential. CF adds one Head play rank while its class ability is active. Skill potential includes energy/max energy, giftedness, snow and imported skill bonuses.".into(),"Open-play crossing model: automatic positioning changes, final restart arrangements, wall dispersal, player patches, execution/Motivation overrides and subsequent rebound destinations are excluded. Percentages use independent rolls; balanced history and favourable rerolls are not included. The Draws tab separately replays the full modeled crossing sequence from a captured generator; refresh after every play.".into()];
    for (i, (tile, group)) in rows.iter().enumerate() {
        let friendly = group.iter().find(|h| h.p.team == a.team);
        let opposing = group.iter().find(|h| h.p.team != a.team);
        let first = &group[0];
        let attack = friendly.unwrap_or(first);
        let defence = opposing;
        let label = format!(
            "Aerial contest · {}",
            group
                .iter()
                .map(|h| h.p.name.as_str())
                .collect::<Vec<_>>()
                .join(" / ")
        );
        contests.push(Contest {
            label,
            players: group.iter().map(|h| h.p.id).collect(),
            attack: attack.upper as f64,
            defence: defence.map(|h| h.upper).unwrap_or(fu) as f64,
            attack_potential: attack.potential,
            defence_potential: defence.map(|h| h.potential).unwrap_or(factor),
            attack_min: attack.lower,
            defence_min: defence.map(|h| h.lower).unwrap_or(fl),
            tile: *tile,
            kind: "cross_header".into(),
        });
        outcomes.push(Outcome {
            label: format!(
                "Cleared at {}{}",
                (b'A' + tile[0] as u8) as char,
                tile[1] + 1
            ),
            probability: clears[i],
            player: opposing.map(|h| h.p.id),
        });
        for h in group {
            notes.push(format!(
                "{}: Head play {}, skill potential {}, heading potential {} at depth {}.",
                h.p.name,
                head_level(h.p),
                skill_potential(s, h.p),
                h.potential,
                h.depth + 1
            ));
        }
    }
    if let Some(k) = keeper {
        contests.push(Contest {
            label: format!("Header saved by {}", k.name),
            players: vec![k.id],
            attack: rows
                .iter()
                .flat_map(|(_, g)| g)
                .filter(|h| h.p.team == a.team)
                .map(|h| h.upper)
                .max()
                .unwrap_or(1) as f64,
            defence: ku as f64,
            attack_potential: rows
                .iter()
                .flat_map(|(_, g)| g)
                .filter(|h| h.p.team == a.team)
                .map(|h| h.potential)
                .max()
                .unwrap_or(1),
            defence_potential: keeper_potential,
            attack_min: 1,
            defence_min: kl,
            tile: goal,
            kind: "cross_keeper".into(),
        });
        outcomes.push(Outcome {
            label: format!("Saved by {}", k.name),
            probability: saved,
            player: Some(k.id),
        });
    }
    outcomes.push(Outcome {
        label: "Header off target".into(),
        probability: off_target,
        player: None,
    });
    outcomes.push(Outcome {
        label: "Cross passes all aerial contenders".into(),
        probability: untouched,
        player: None,
    });
    Analysis {
        legal: true,
        reason: "Legal open-play cross".into(),
        outcomes,
        contests,
        route: rows.iter().map(|(tile, _)| *tile).collect(),
        success: goal_chance,
        notes,
        effective_attributes: s.players.iter().map(|p| (p.id, p.attributes)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn native_crossing_offside_overrides_goal_then_starts_free_kick_unless_tutorial_disables_it() {
        for disabled in [false, true] {
            let (mut c, mut s) =
                crate::movement::tests::skill_progress_fixture("skill_head_play", 1.);
            s.actor = 1;
            s.ball = 1;
            s.action = "cross".into();
            s.target = [10, 5];
            for (id, at) in [(1, [9, 1]), (2, [10, 3]), (103, [8, 3]), (102, [7, 5])] {
                let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
                p.x = at[0];
                p.y = at[1];
                p.giftedness = 0;
                c.players.get_mut(&id).unwrap().position = at;
            }
            s.players.iter_mut().find(|p| p.id == 1).unwrap().attributes[1] = 90.;
            c.ball_position = [9, 1];
            c.restarts[0].ball_slot = 0;
            c.game.duration = if disabled { 43. } else { 20. };
            c.game.tutorial_offside = if disabled { -1 } else { 0 };
            let mut r: crate::draw_forecast::Snapshot =
                serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json"))
                    .unwrap();
            r.generator.words.fill(0);
            r.generator.cursor = 0;
            r.balanced = false;
            let before = serde_json::to_value(&c).unwrap();
            let f = forecast_with_context(&s, &r, Some(&c)).unwrap();
            let out = f.contact_context.as_ref().unwrap();
            assert_eq!(f.success, disabled);
            assert_eq!(
                out.restarts[0].roster.as_ref().unwrap().score,
                if disabled { 1. } else { 0. }
            );
            if !disabled {
                assert_eq!(f.outcome, "Offside · free kick");
                assert_eq!(out.game.ball_team_turn, 1);
                assert!(f.ball_owner.is_some_and(|id| out.players[&id].team == 1));
                assert!(!out.restarts[0]
                    .roster
                    .as_ref()
                    .unwrap()
                    .statistics
                    .as_ref()
                    .unwrap()
                    .players
                    .iter()
                    .any(|s| s.member("pass").is_some() || s.member("goal").is_some()));
            }
            assert_eq!(serde_json::to_value(&c).unwrap(), before);
        }
    }
    #[test]
    fn native_crossing_progress_distinguishes_struggle_flight_and_keeper_results() {
        for kind in [
            "goal",
            "own_goal",
            "missed_flight",
            "keeper_save",
            "offside",
        ] {
            let scored = matches!(kind, "goal" | "own_goal");
            let (mut c, mut s) =
                crate::movement::tests::skill_progress_fixture("skill_head_play", 1.);
            s.actor = 2;
            s.ball = 2;
            s.action = "cross".into();
            s.target = [10, 5];
            for (id, at) in [(2, [10, 1]), (1, [10, 3]), (103, [9, 3]), (102, [7, 5])] {
                let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
                p.x = at[0];
                p.y = at[1];
                p.giftedness = 0;
                if id == 103 {
                    p.abilities.insert("skill_head_play".into(), 1);
                }
                c.players.get_mut(&id).unwrap().position = at;
            }
            s.players.iter_mut().find(|p| p.id == 2).unwrap().attributes[1] = 90.;
            if kind == "offside" {
                s.players.iter_mut().find(|p| p.id == 2).unwrap().x = 9;
                c.players.get_mut(&2).unwrap().position = [9, 1];
            }
            c.ball_position = [10, 1];
            if kind == "offside" {
                c.ball_position = [9, 1];
            }
            c.restarts[0].ball_slot = 1;
            c.game.duration = 43.;
            let mut r: crate::draw_forecast::Snapshot =
                serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json"))
                    .unwrap();
            r.generator.words.fill(0);
            r.generator.index = 0;
            r.generator.cursor = 0;
            r.balanced = false;
            if kind == "missed_flight" {
                r.generator.words[0] = u32::MAX;
                r.generator.words[1] = u32::MAX;
            }
            if kind == "keeper_save" {
                r.generator.words[4] = u32::MAX;
            }
            if kind == "own_goal" {
                r.generator.words[2] = u32::MAX;
                // This stored MT word tempers to u32::MAX (FloatRnd == 1).
                r.generator.words[4] = 0x12dd9bb3;
            }
            c.restarts[0]
                .field_counters
                .as_mut()
                .unwrap()
                .put("kick_count", crate::roster::Value::Number(5.))
                .unwrap();
            c.restarts[1]
                .field_counters
                .as_mut()
                .unwrap()
                .put("kick_count", crate::roster::Value::Number(9.))
                .unwrap();
            c.restarts[0]
                .field_counters
                .as_mut()
                .unwrap()
                .put("own_ball_count", crate::roster::Value::Number(7.))
                .unwrap();
            c.restarts[1]
                .field_counters
                .as_mut()
                .unwrap()
                .put("own_ball_count", crate::roster::Value::Number(9.))
                .unwrap();
            c.restarts[0]
                .field_counters
                .as_mut()
                .unwrap()
                .put("violation_count", crate::roster::Value::Number(4.))
                .unwrap();
            c.restarts[1]
                .field_counters
                .as_mut()
                .unwrap()
                .put("violation_count", crate::roster::Value::Number(8.))
                .unwrap();
            let before = serde_json::to_value(&c).unwrap();
            let f = forecast_with_context(&s, &r, Some(&c)).unwrap();
            let out = f.contact_context.as_ref().unwrap();
            assert_eq!(
                out.restarts[0]
                    .field_counters
                    .as_ref()
                    .unwrap()
                    .required("kick_count")
                    .unwrap(),
                &crate::roster::Value::Number(
                    if matches!(kind, "goal" | "keeper_save" | "offside") {
                        6.
                    } else {
                        5.
                    }
                )
            );
            assert_eq!(
                out.restarts[1]
                    .field_counters
                    .as_ref()
                    .unwrap()
                    .required("kick_count")
                    .unwrap(),
                &crate::roster::Value::Number(9.)
            );
            assert_eq!(
                out.restarts[0]
                    .field_counters
                    .as_ref()
                    .unwrap()
                    .required("own_ball_count")
                    .unwrap(),
                &crate::roster::Value::Number(if matches!(kind, "goal" | "own_goal" | "offside") {
                    8.
                } else {
                    7.
                }),
                "{kind}"
            );
            assert_eq!(
                out.restarts[1]
                    .field_counters
                    .as_ref()
                    .unwrap()
                    .required("own_ball_count")
                    .unwrap(),
                &crate::roster::Value::Number(if kind == "keeper_save" { 10. } else { 9. }),
                "{kind}"
            );
            assert_eq!(
                out.restarts[0]
                    .field_counters
                    .as_ref()
                    .unwrap()
                    .required("violation_count")
                    .unwrap(),
                &crate::roster::Value::Number(if kind == "offside" { 5. } else { 4. }),
                "{kind}"
            );
            assert_eq!(
                out.restarts[1]
                    .field_counters
                    .as_ref()
                    .unwrap()
                    .required("violation_count")
                    .unwrap(),
                &crate::roster::Value::Number(8.)
            );
            let own = out.restarts[0].roster.as_ref().unwrap();
            let other = out.restarts[1].roster.as_ref().unwrap();
            if kind == "offside" {
                assert_eq!(f.outcome, "Half ends after offside");
                assert!(!f.success);
                assert_eq!(
                    f.raw.len(),
                    5,
                    "offside retains header and goalkeeper draws"
                );
                assert_eq!(f.ball_owner, Some(2));
                assert_eq!(f.ball_position, [9, 1]);
            }
            assert_eq!(
                own.active[0].class_exp[0],
                if kind == "own_goal" {
                    3.
                } else if kind == "missed_flight" {
                    11.
                } else {
                    16.
                },
                "{kind}"
            );
            assert_eq!(
                own.active[0].success_count,
                if kind == "own_goal" {
                    0.
                } else if kind == "goal" {
                    3.5
                } else if matches!(kind, "missed_flight" | "offside") {
                    0.5
                } else {
                    1.5
                },
                "{kind}"
            );
            assert_eq!(
                own.active[1].class_exp[6],
                if scored { 5. } else { 2. },
                "{kind}"
            );
            let defender = other.active.iter().find(|m| m.manage_id == 1).unwrap();
            if kind == "own_goal" {
                assert!(f.outcome.starts_with("Own goal by "));
                assert_eq!(f.raw.len(), 5);
                assert_eq!(f.raw[4], u32::MAX);
                assert!(other.statistics.as_ref().unwrap().players[1]
                    .member("goal")
                    .is_none());
            }
            assert_eq!(
                defender.class_exp[6],
                if kind == "own_goal" { 10. } else { 2. },
                "{kind}"
            );
            assert_eq!(
                defender.success_count,
                if kind == "own_goal" { -0.5 } else { 0. },
                "{kind}"
            );
            assert_eq!(
                own.active[1].success_count,
                if scored { 0.5 } else { 0. },
                "{kind}"
            );
            assert_eq!(
                other.active[0].class_exp[0],
                if matches!(kind, "missed_flight" | "own_goal") {
                    0.
                } else if kind == "keeper_save" {
                    8.
                } else {
                    3.
                },
                "{kind}"
            );
            assert_eq!(
                other.active[0].success_count,
                if scored { -1. } else { 0. },
                "save does not grant score_save: {kind}"
            );
            assert_eq!(
                (own.score, other.score),
                (if scored { 1. } else { 0. }, 0.),
                "{kind}"
            );
            for (index, key) in [(0, "goal"), (1, "pass")] {
                let value = own.statistics.as_ref().unwrap().players[index].member(key);
                assert_eq!(
                    value.and_then(|v| v.number().ok()),
                    if kind == "goal" || key == "pass" && scored {
                        Some(1.)
                    } else {
                        None
                    },
                    "{kind}: {key}"
                );
            }
            assert_eq!(
                out.restarts[1]
                    .field_counters
                    .as_ref()
                    .unwrap()
                    .required("save_count")
                    .unwrap()
                    .number()
                    .unwrap(),
                if kind == "keeper_save" { 1. } else { 0. },
                "{kind}"
            );
            assert!(own.active.iter().chain(other.active.iter()).all(|m| m
                .runtime
                .as_ref()
                .unwrap()
                .values
                .member("learning")
                .is_none()));
            assert_eq!(serde_json::to_value(&c).unwrap(), before);
        }
    }
    fn scene() -> Scene {
        serde_json::from_value(json!({"players":[
            {"id":1,"name":"Crosser","team":0,"x":10,"y":1,"class":"M","attributes":[1,90,1,1],"giftedness":1},
            {"id":2,"name":"Header","team":0,"x":10,"y":3,"class":"CF","attributes":[1,1,1,1],"giftedness":2,"abilities":{"skill_head_play":1}},
            {"id":3,"name":"Keeper","team":1,"x":11,"y":3,"class":"GK","attributes":[1,1,10,30],"giftedness":1}
        ],"actor":1,"ball":1,"target":[10,5],"action":"cross","rng":"normal","weather":"normal"})).unwrap()
    }
    #[test]
    fn cross_forecast_carries_projected_roster_energy_and_position_without_changing_capture() {
        let s = scene();
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/cross-live-header.json"))
                .unwrap();
        let snapshot: crate::draw_forecast::Snapshot =
            serde_json::from_value(fixture["snapshot"].clone()).unwrap();
        let mut c = crate::discipline::Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            turn_state: None,
            campaign_generator: snapshot.generator.clone(),
            game: Default::default(),
            players: s
                .players
                .iter()
                .map(|p| {
                    (
                        p.id,
                        crate::discipline::Player {
                            id: p.id,
                            team: p.team,
                            position: [p.x, p.y],
                            energy: p.energy as f32,
                            ..Default::default()
                        },
                    )
                })
                .collect(),
            restarts: Default::default(),
            ball_hand: false,
            ball_head: false,
            ball_reflect: None,
            ball_position: [10, 1],
            walls: Default::default(),
            wall_members: Default::default(),
        };
        c.restarts[0].roster = Some(crate::roster::tests::contact_fixture());
        let before = serde_json::to_value(&c).unwrap();
        let result = forecast_with_context(&s, &snapshot, Some(&c)).unwrap();
        let roster = result.contact_context.as_ref().unwrap().restarts[0]
            .roster
            .as_ref()
            .unwrap();
        for identity in &roster.active {
            let player = result
                .players
                .iter()
                .find(|p| p.id == identity.field_id)
                .unwrap();
            assert_eq!(identity.energy as f64, player.energy);
            assert_eq!(identity.position, [player.x, player.y]);
        }
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    fn result(s: &Scene) -> Analysis {
        crate::play_calculator::calculate(s).unwrap()
    }
    fn add(s: &mut Scene, id: u32, team: u8, x: i32, y: i32, rank: u8) {
        let mut p = s.players[1].clone();
        p.id = id;
        p.name = format!("Player {id}");
        p.team = team;
        p.x = x;
        p.y = y;
        p.class = "D".into();
        p.abilities.clear();
        if rank > 0 {
            p.abilities.insert("skill_head_play".into(), rank);
        }
        s.players.push(p);
    }
    #[test]
    fn goalkeeper_clone_rebuilds_stale_control_then_real_keeper_pays_deferred_energy() {
        let mut s = scene();
        s.genius_factor = 4.;
        let k = &mut s.players[2];
        k.energy = 48.;
        k.attributes = [1. / 0.96, 1. / 0.96, 15. / 0.96, 30. / 0.96];
        k.abilities.insert("skill_out_gk".into(), 1);
        k.skill_modifiers = Some(crate::play_calculator::SkillModifiers {
            base: 9.,
            before_weather: 0.,
            after_weather: f32::from_bits(0x3efffff8) as f64,
            initial_only: 0.,
            snow_penalty: Some(0.),
        });
        let native = crate::discipline::Player {
            id: 3,
            team: 1,
            position: [11, 3],
            energy: 48.,
            action_energy: Some(0.),
            base_attributes: Some([1., 1., 10., 20.]),
            attribute_model: Some(crate::match_attributes::NativeAttributes {
                base: [1., 1., 10., 20.],
                class: "gk".into(),
                tier: 2,
                goalkeeper: true,
                team: 1,
                position: [11, 3],
                ..Default::default()
            }),
            native_patches: Some(vec![crate::match_attributes::Patch {
                id: "class_bonus_gk".into(),
                attribute_delta: [0., 0., 5., 10.],
                modeled: true,
                ..Default::default()
            }]),
            skill_baseline: Some(crate::skill_state::Baseline {
                before_weather: 0.,
                potential_bonus: f32::from_bits(0x3efffff8),
            }),
            ..Default::default()
        };
        let mut conditioned = s.players[2].clone();
        conditioned.attributes =
            crate::play_calculator::effective_attributes(&conditioned, "normal");
        let before = serde_json::to_value(&native).unwrap();
        assert_eq!(
            keeper_potential(&s, &conditioned, conditioned.attributes[3]),
            50
        );
        assert_eq!(
            cloned_keeper_potential(&s, &s.players[2], Some(&native), &conditioned).unwrap(),
            (49, true)
        );
        assert_eq!(
            serde_json::to_value(&native).unwrap(),
            before,
            "clone does not refresh original fields"
        );
        let mut rng: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        rng.balanced = false;
        rng.generator.words.fill(0);
        rng.generator.cursor = 0;
        let c = crate::discipline::Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            campaign_generator: rng.generator.clone(),
            game: Default::default(),
            players: [(3, native)].into_iter().collect(),
            turn_state: None,
            restarts: Default::default(),
            ball_hand: false,
            ball_head: false,
            ball_reflect: None,
            ball_position: [10, 1],
            walls: Default::default(),
            wall_members: Default::default(),
        };
        let original = serde_json::to_value(&c).unwrap();
        let f = forecast_with_context(&s, &rng, Some(&c)).unwrap();
        let duel = f
            .stages
            .iter()
            .find(|t| t.label.ends_with(" · goalkeeper"))
            .unwrap();
        assert_eq!(duel.potential, 49);
        assert_eq!(f.players[2].energy, 46.);
        assert!(
            (crate::play_calculator::effective_attributes(&f.players[2], "normal")[3] - 28.4).abs()
                < 0.00001
        );
        assert_eq!(serde_json::to_value(&c).unwrap(), original);
        assert_eq!(s.players[2].energy, 48.);
    }
    #[test]
    fn crossing_origins_and_mirrors() {
        let mut s = scene();
        for team in 0..2 {
            for (x, y, factor) in [
                (10, 1, 5),
                (10, 0, 15),
                (9, 1, 30),
                (9, 0, 40),
                (10, 5, 5),
                (10, 6, 15),
                (9, 5, 30),
                (9, 6, 40),
                (11, 0, 25),
                (11, 6, 25),
            ] {
                s.players[0].team = team;
                s.players[0].x = if team == 0 { x } else { 11 - x };
                s.players[0].y = y;
                assert_eq!(
                    flank(&s.players[0]),
                    Some((
                        [if team == 0 { 10 } else { 1 }, if y < 3 { 5 } else { 1 }],
                        factor
                    ))
                );
            }
        }
        let original = scene();
        let mut mirrored = original.clone();
        for p in &mut mirrored.players {
            p.team = 1 - p.team;
            p.x = 11 - p.x;
            p.y = 6 - p.y;
        }
        mirrored.target = [1, 1];
        assert!((result(&original).success - result(&mirrored).success).abs() < 1e-12);
    }
    #[test]
    fn eligibility_gap_head_talent_and_blocked_runs() {
        let mut s = scene();
        s.players[1].class = "F".into();
        s.players[1].abilities.clear();
        s.players[1].y = 2;
        assert!(!result(&s).legal);
        s.players[1].y = 3;
        assert!(result(&s).legal);
        s.players[1].x = 9;
        assert!(!result(&s).legal);
        s.players[1].abilities.insert("skill_head_play".into(), 1);
        assert!(result(&s).legal);
        s.players[1].x = 8;
        assert!(result(&s).legal);
        add(&mut s, 4, 1, 9, 3, 0);
        add(&mut s, 5, 1, 10, 3, 0);
        assert!(!result(&s).legal);
        s.players.retain(|p| p.id != 4);
        assert!(result(&s).legal);
        s.target = [10, 3];
        assert!(!result(&s).legal);
        s.target = [10, 5];
        s.players[0].x = 8;
        assert!(!result(&s).legal);
    }
    #[test]
    fn probabilities_conditions_and_keeper_control() {
        let s = scene();
        let baseline = result(&s);
        assert!(baseline.legal && baseline.success > 0.);
        for mode in ["normal", "reduced", "reduced_plus"] {
            let mut s = s.clone();
            s.rng = mode.into();
            add(&mut s, 4, 1, 9, 3, 2);
            add(&mut s, 5, 1, 10, 4, 0);
            let a = result(&s);
            assert!(a.legal);
            assert!((a.outcomes.iter().map(|o| o.probability).sum::<f64>() - 1.).abs() < 1e-10);
        }
        let mut s = s.clone();
        s.players[2].attributes[2] = 1000.;
        assert_eq!(result(&s).success, baseline.success);
        s.players[2].attributes[3] = 1000.;
        assert!(result(&s).success < baseline.success);
        let mut s = scene();
        s.weather = "rain".into();
        assert!(result(&s).success < baseline.success);
        let mut s = scene();
        s.players[1].energy = 25.;
        assert!(result(&s).success < baseline.success);
        let mut s = scene();
        s.weather = "snow".into();
        assert!(result(&s).success < baseline.success);
        assert_eq!(skill_potential(&scene(), &scene().players[1]), 11.);
    }
    #[test]
    fn heading_order_and_adjacent_tile_exclusion() {
        let mut s = scene();
        let baseline = result(&s).success;
        add(&mut s, 4, 1, 10, 2, 3);
        assert_eq!(result(&s).success, baseline);
        s.players[3].y = 4;
        let after = result(&s).success;
        s.players[1].y = 4;
        s.players[3].y = 3;
        assert!(result(&s).success < after);
        let mut s = scene();
        s.players[1].y = 4;
        add(&mut s, 4, 1, 10, 3, 0);
        let near = result(&s).success;
        s.players[0].x = 9;
        assert!(result(&s).success > near);
    }
    #[test]
    fn native_skill_half_boundaries_and_stored_snow_match_the_bytecode_order() {
        let mut s = scene();
        let mut p = s.players[1].clone();
        p.energy = 58.33333206176758;
        p.skill_modifiers = Some(crate::play_calculator::SkillModifiers {
            base: 6.,
            before_weather: 0.,
            after_weather: 0.,
            initial_only: 0.,
            snow_penalty: None,
        });
        assert_eq!(skill_potential(&s, &p), 4.);
        s.weather = "snow".into();
        p.energy = 59.09090805053711;
        let m = p.skill_modifiers.as_mut().unwrap();
        m.base = 11.;
        m.after_weather = 0.25;
        assert_eq!(skill_potential(&s, &p), 3.);
        assert_eq!(goalkeeper_skill_potential(&s, &p), 7.);
        p.energy = 48.;
        let m = p.skill_modifiers.as_mut().unwrap();
        m.base = 9.;
        m.after_weather = 0.;
        m.snow_penalty = Some(2.);
        assert_eq!(
            skill_potential(&s, &p),
            2.,
            "captured snow remains after passive energy loss"
        );
        p.skill_modifiers.as_mut().unwrap().snow_penalty = None;
        assert_eq!(
            skill_potential(&s, &p),
            3.,
            "fresh update_man recomputes snow"
        );
    }
    #[test]
    fn cf_bonus_and_live_modifier_normalization() {
        let s = scene();
        assert_eq!(head_level(&s.players[1]), 2);
        let mut p = s.players[1].clone();
        p.skill_modifiers = Some(crate::play_calculator::SkillModifiers {
            base: 11.,
            before_weather: 0.,
            after_weather: 0.,
            initial_only: 0.,
            snow_penalty: None,
        });
        p.head_class_bonus_included = true;
        p.abilities.insert("skill_head_play".into(), 2);
        assert_eq!(head_level(&p), 2);
        assert_eq!(skill_potential(&s, &p), 11.);
        let mut snow = s.clone();
        snow.weather = "snow".into();
        assert_eq!(skill_potential(&snow, &p), 5.);
    }
    #[test]
    fn skill_patches_apply_before_final_rounding_and_after_snow_reference() {
        let mut s = scene();
        let mut p = s.players[1].clone();
        p.energy = 64.;
        p.max_energy = 100.;
        p.skill_modifiers = Some(crate::play_calculator::SkillModifiers {
            base: 11.,
            before_weather: 3.,
            // Native action_skill = nationality 3 + focus .4 - pressing 3.
            after_weather: -2.6,
            initial_only: 0.,
            snow_penalty: None,
        });
        // round(11*.64 + 3 - 2.6), not round(round(10.04) - 2.6).
        assert_eq!(skill_potential(&s, &p), 7.);
        // A fractional addition across the half boundary exposes double rounding.
        p.skill_modifiers.as_mut().unwrap().after_weather = -2.51;
        assert_eq!(skill_potential(&s, &p), 8.);
        s.weather = "snow".into();
        assert_eq!(skill_potential(&s, &p), 2.);
        // Passive counters use the same active patch, without snow's initial penalty.
        assert_eq!(goalkeeper_skill_potential(&s, &p), 8.);
        p.energy = 10.;
        assert_eq!(skill_potential(&s, &p), 1.);
        assert_eq!(goalkeeper_skill_potential(&s, &p), 2.);
        // Aggressive pressing dampens passive counters only. The live reader
        // preserves that difference separately from the snow adjustment.
        s.weather = "normal".into();
        p.energy = 100.;
        p.skill_modifiers.as_mut().unwrap().after_weather = -3.;
        p.skill_modifiers.as_mut().unwrap().before_weather = 0.;
        p.skill_modifiers.as_mut().unwrap().initial_only = 3.;
        assert_eq!(skill_potential(&s, &p), 11.);
        assert_eq!(goalkeeper_skill_potential(&s, &p), 8.);
    }
    #[test]
    fn prospectively_verified_live_delivery() {
        let captured: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/cross-live-delivery.json"
        ))
        .unwrap();
        let s: Scene = serde_json::from_value(captured["scene"].clone()).unwrap();
        let snapshot = serde_json::from_value(captured["snapshot"].clone()).unwrap();
        let replay = forecast(&s, &snapshot).unwrap();
        assert_eq!(
            replay.stages[0].roll,
            captured["observed"]["delivery"].as_f64().unwrap()
        );
        assert_eq!(
            replay.stages[1].roll,
            captured["observed"]["factor"].as_f64().unwrap()
        );
        assert_eq!(
            replay.outcome,
            captured["observed"]["outcome"].as_str().unwrap()
        );
    }
    #[test]
    fn prospectively_verified_complete_live_header() {
        let captured: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/cross-live-header.json"))
                .unwrap();
        let s: Scene = serde_json::from_value(captured["scene"].clone()).unwrap();
        let snapshot = serde_json::from_value(captured["snapshot"].clone()).unwrap();
        let replay = forecast(&s, &snapshot).unwrap();
        let shown: Vec<f64> = replay
            .stages
            .iter()
            .filter(|s| s.potential != 1)
            .map(|s| s.roll)
            .collect();
        assert_eq!(
            serde_json::to_value(shown).unwrap(),
            serde_json::json!([12.0, 4.0, 15.0, 6.0])
        );
        assert_eq!(
            replay.outcome,
            captured["observed"]["outcome"].as_str().unwrap()
        );
        assert!(replay.success);
        assert_eq!(replay.raw.len(), 5);
        assert_eq!(
            replay.next_index,
            captured["observed"]["next_index"].as_u64().unwrap() as u32
        );
        let history: Vec<i32> = captured["observed"]["history"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as i32)
            .collect();
        assert_eq!(replay.history, history);
    }
    #[test]
    fn cross_meter_counts_only_actual_goalkeeper_duel_not_neutral_flight_rolls() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/cross-live-header.json"))
                .unwrap();
        let s: Scene = serde_json::from_value(fixture["scene"].clone()).unwrap();
        let rng: crate::draw_forecast::Snapshot =
            serde_json::from_value(fixture["snapshot"].clone()).unwrap();
        let mut c = crate::discipline::Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            campaign_generator: rng.generator.clone(),
            game: Default::default(),
            players: Default::default(),
            restarts: Default::default(),
            turn_state: None,
            ball_hand: false,
            ball_head: false,
            ball_reflect: None,
            ball_position: point(s.players.iter().find(|p| p.id == s.ball).unwrap()),
            walls: Default::default(),
            wall_members: Default::default(),
        };
        for p in &s.players {
            c.players.insert(
                p.id,
                crate::discipline::Player {
                    id: p.id,
                    team: p.team,
                    energy: p.energy as f32,
                    sporting_anger: Some(crate::sporting_anger::State {
                        progress: 0.,
                        factor: 1.,
                        rate: 50.,
                        duration_bonus: 0,
                        energy_loss: 0.,
                    }),
                    ..Default::default()
                },
            );
        }
        let f = forecast_with_context(&s, &rng, Some(&c)).unwrap();
        assert!(f.success);
        assert_eq!(f.raw, forecast(&s, &rng).unwrap().raw);
        for (id, n) in &f.contact_context.as_ref().unwrap().players {
            assert_eq!(
                n.sporting_anger.as_ref().unwrap().progress,
                if *id == 1 { 8. } else { 0. }
            );
        }
        // setup_advance consumes a previously captured opposing skip even
        // when this cross scores and bypasses the ordinary turn branch.
        let team = s.players.iter().find(|p| p.id == s.actor).unwrap().team as usize;
        c.game.ball_team_turn = team as i8;
        c.restarts[team].turns_remaining = 2.;
        let mut skip = [false; 2];
        skip[1 - team] = true;
        c.turn_state = Some(crate::discipline::TurnState {
            duration_base: 0.,
            max_duration: 45.,
            duration_extra: 0.,
            duration_extra_locked: false,
            period: 1,
            actions_per_turn: 3,
            ball_age: 0,
            skip,
            extra_points: [0, 0],
            restart_active: false,
            terminated: false,
        });
        let g = forecast_with_context(&s, &rng, Some(&c)).unwrap();
        assert!(g.success);
        assert_eq!(g.raw, f.raw);
        let next = g.contact_context.unwrap();
        assert_eq!(next.restarts[team].turns_remaining, 2.);
        let t = next.turn_state.unwrap();
        assert!(!t.skip[1 - team]);
        assert_eq!(t.extra_points[team], 1);
        assert!(
            c.turn_state.unwrap().skip[1 - team],
            "captured skip stays immutable"
        );
    }
    #[test]
    fn header_goal_retains_crosser_possession_until_kickoff_or_period_end() {
        for period_end in [false, true] {
            let (mut s, mut c) = crate::arrangements::tests::fixture();
            s.action = "cross".into();
            s.target = [10, 5];
            s.players[0].x = 10;
            s.players[0].y = 3;
            s.players[0].class = "CF".into();
            s.players[0].goalkeeper = Some(false);
            s.players[0].abilities.insert("skill_head_play".into(), 1);
            s.players[1].x = 10;
            s.players[1].y = 1;
            s.players[1].class = "M".into();
            s.players[1].attributes[1] = 90.;
            s.players[2].x = 11;
            s.players[2].y = 3;
            s.players[3].x = 8;
            s.players[3].y = 6;
            for p in &mut s.players {
                p.energy = 100.;
                let n = c.players.get_mut(&p.id).unwrap();
                n.energy = 100.;
                n.position = point(p);
                n.unavailable = false;
                n.offside = false;
                n.reject_ball = false;
                n.native_patches = Some(vec![]);
                let m = n.attribute_model.as_mut().unwrap();
                m.base = p.attributes;
                m.class = p.class.to_lowercase();
                m.goalkeeper = p.is_goalkeeper();
            }
            c.ball_position = [10, 1];
            c.ball_hand = false;
            c.ball_head = false;
            c.game.duration = if period_end { 43. } else { 20. };
            c.restarts[0].turns_remaining = 2.;
            c.restarts[1].turns_remaining = 0.;
            c.restarts[0].support = Some(crate::possession_support::Support {
                help: Some(crate::possession_support::Help {
                    source: 2,
                    target: 1,
                    p0: [10, 3],
                    p1: [9, 3],
                }),
                block_view: vec![crate::possession_support::View {
                    source: 2,
                    target: 101,
                    p0: [10, 1],
                    p1: [11, 3],
                    ball: [10, 1],
                }],
            });
            c.players.get_mut(&2).unwrap().native_patches =
                Some(vec![crate::match_attributes::Patch {
                    id: "control".into(),
                    attribute_delta: [0., 0., 0., 10.],
                    modeled: true,
                    ..Default::default()
                }]);
            c.players.get_mut(&101).unwrap().native_patches =
                Some(vec![crate::match_attributes::Patch {
                    id: "block_view".into(),
                    source: Some(2),
                    boost_param: -0.5,
                    modeled: true,
                    ..Default::default()
                }]);
            crate::turn_patches::refresh(&mut s, &mut c, Some(2)).unwrap();
            let mut rng: crate::draw_forecast::Snapshot =
                serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json"))
                    .unwrap();
            rng.balanced = false;
            rng.generator.words.fill(u32::MAX);
            rng.generator.cursor = 0;
            let original = serde_json::to_value(&c).unwrap();
            let f = forecast_with_context(&s, &rng, Some(&c)).unwrap();
            assert!(f.success, "{}", f.outcome);
            let out = f.contact_context.as_ref().unwrap();
            let support = out.restarts[0].support.as_ref().unwrap();
            if period_end {
                assert!(out.turn_state.as_ref().unwrap().terminated);
                assert_eq!(f.ball_owner, Some(2));
                assert_eq!(f.ball_position, [10, 1]);
                assert_eq!(out.restarts[0].ball_slot, 1);
                assert!(support.help.is_some());
                assert_eq!(support.block_view.len(), 1);
                assert!(out.players[&2]
                    .native_patches
                    .as_ref()
                    .unwrap()
                    .iter()
                    .any(|p| p.id == "control"));
            } else {
                assert_eq!(f.ball_owner, Some(102));
                assert_eq!(f.ball_position, [7, 3]);
                assert!(support.help.is_none());
                assert!(support.block_view.is_empty());
            }
            assert_eq!(serde_json::to_value(&c).unwrap(), original);
        }
    }
    #[test]
    fn catching_a_cross_ends_all_remaining_attacking_points_before_turn_advance() {
        for bonus in [false, true] {
            let (mut s, mut c) = crate::arrangements::tests::fixture();
            s.action = "cross".into();
            s.target = [10, 5];
            s.players[0].x = 10;
            s.players[0].y = 3;
            s.players[0].class = "F".into();
            s.players[0].goalkeeper = Some(false);
            s.players[1].x = 10;
            s.players[1].y = 1;
            s.players[1].class = "M".into();
            s.players[1].attributes[1] = 90.;
            s.players[2].x = 11;
            s.players[2].y = 3;
            s.players[2].attributes[3] = 100.;
            s.players[3].x = 8;
            s.players[3].y = 6;
            for p in &mut s.players {
                p.energy = 100.;
                let n = c.players.get_mut(&p.id).unwrap();
                n.energy = 100.;
                n.position = point(p);
                n.unavailable = false;
                n.offside = false;
                n.reject_ball = false;
                n.native_patches = Some(vec![]);
                n.role = Some(if p.is_goalkeeper() { "gk" } else { "mf" }.into());
                let m = n.attribute_model.as_mut().unwrap();
                m.base = p.attributes;
                m.class = p.class.to_lowercase();
                m.goalkeeper = p.is_goalkeeper();
            }
            c.ball_position = [10, 1];
            c.ball_hand = false;
            c.ball_head = false;
            c.restarts[0].turns_remaining = 3.;
            c.restarts[1].turns_remaining = 0.;
            c.turn_state.as_mut().unwrap().skip = [false, bonus];
            crate::turn_patches::refresh(&mut s, &mut c, Some(2)).unwrap();
            let mut rng: crate::draw_forecast::Snapshot =
                serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json"))
                    .unwrap();
            rng.balanced = false;
            rng.generator.words.fill(u32::MAX);
            rng.generator.cursor = 0;
            let original = serde_json::to_value(&c).unwrap();
            let f = forecast_with_context(&s, &rng, Some(&c)).unwrap();
            assert!(f.outcome.contains("catches the header"), "{}", f.outcome);
            assert_eq!(f.ball_owner, Some(101));
            assert_eq!(f.ball_position, [11, 3]);
            let out = f.contact_context.as_ref().unwrap();
            assert!(out.ball_hand);
            assert!(!out.ball_head);
            assert_eq!(out.restarts[0].turns_remaining, if bonus { 1. } else { 0. });
            assert_eq!(out.restarts[1].turns_remaining, if bonus { 0. } else { 3. });
            assert_eq!(out.restarts[1].ball_slot, 0);
            assert_eq!(out.game.ball_team_turn, if bonus { 0 } else { 1 });
            assert_eq!(
                out.turn_state.as_ref().unwrap().ball_age,
                if bonus { 8 } else { 9 }
            );
            assert_eq!(serde_json::to_value(&c).unwrap(), original);
        }
    }
    #[test]
    fn seeded_cross_keeps_capture_immutable_and_consumes_shared_rolls() {
        let snapshot: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        let before = serde_json::to_vec(&snapshot).unwrap();
        let s = scene();
        let replay = forecast(&s, &snapshot).unwrap();
        assert_eq!(serde_json::to_vec(&snapshot).unwrap(), before);
        assert_eq!(replay.start_index, 5);
        assert_eq!(replay.next_index, 5 + replay.raw.len() as u32);
        assert_eq!(replay.stages[0].against, Some(replay.stages[1].roll as u32));
        for stage in &replay.stages {
            if stage.label.ends_with("header") {
                assert_eq!(stage.against, Some(replay.stages[1].roll as u32));
            }
        }
        if let Some(keeper) = replay
            .stages
            .iter()
            .find(|t| t.label.ends_with("goalkeeper"))
        {
            let header = replay
                .stages
                .iter()
                .find(|t| t.label.ends_with("header"))
                .unwrap();
            assert_eq!(keeper.against, Some(header.roll as u32));
        }
    }
    #[test]
    fn wall_header_selects_strongest_member_once_before_regular_headers() {
        let mut s = scene();
        s.players[1].y = 4;
        add(&mut s, 4, 1, 10, 3, 0);
        add(&mut s, 5, 1, 10, 3, 2);
        for p in s.players.iter_mut().filter(|p| p.id >= 4) {
            p.wall = true;
        }
        let a = &s.players[0];
        assert_eq!(flight_wall(&s, a, s.target).unwrap().0.id, 5);
        assert!(headers(&s, a)
            .iter()
            .flat_map(|(_, g)| g)
            .all(|h| !h.p.wall));
        let mut snapshot: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.balanced = false;
        snapshot.generator.words.fill(0);
        let f = forecast(&s, &snapshot).unwrap();
        assert_eq!(f.outcome, "Cleared by wall · Player 5");
        assert_eq!(f.raw.len(), 4); // delivery, factor, one wall header, one clearance
        assert_eq!(f.stages.len(), 3);
        assert!(f.stages[2].label.contains("Player 5"));
        assert_eq!(f.stages[2].against, Some(1));
        assert!(!f.warnings.is_empty());
        let r = result(&s);
        assert!(r.success < result(&scene()).success);
        assert!((r.outcomes.iter().map(|o| o.probability).sum::<f64>() - 1.).abs() < 1e-10);
        assert!(r.contests.iter().any(|c| c.kind == "cross_wall"));
        // The first/last flight tile does not supply a wall header.
        for p in s.players.iter_mut().filter(|p| p.wall) {
            p.y = 5;
        }
        assert!(flight_wall(&s, &s.players[0], s.target).is_none());
    }
    #[test]
    fn captured_wall_dispersal_consumes_jitter_after_clearance_and_preserves_order() {
        let mut s = scene();
        s.players[1].y = 4;
        add(&mut s, 4, 1, 10, 3, 0);
        add(&mut s, 5, 1, 10, 3, 2);
        for p in s.players.iter_mut().filter(|p| p.id >= 4) {
            p.wall = true;
        }
        let mut snapshot: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.balanced = false;
        snapshot.generator.words.fill(0);
        let context = crate::discipline::Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            turn_state: None,
            campaign_generator: snapshot.generator.clone(),
            game: crate::discipline::Context::default(),
            players: Default::default(),
            restarts: Default::default(),
            ball_hand: false,
            ball_head: false,
            ball_reflect: None,
            ball_position: [10, 1],
            walls: [vec![], vec![[10, 3], [10, 3]]],
            wall_members: [
                vec![],
                vec![
                    crate::discipline::WallMember {
                        player: 5,
                        position: [10, 3],
                    },
                    crate::discipline::WallMember {
                        player: 4,
                        position: [10, 3],
                    },
                ],
            ],
        };
        let before = serde_json::to_vec(&context).unwrap();
        let f = forecast_with_context(&s, &snapshot, Some(&context)).unwrap();
        assert_eq!(f.outcome, "Cleared by wall · Player 5");
        assert_eq!(f.ball_position, [9, 2]);
        assert_eq!(f.last_touch, 1);
        assert_eq!(
            f.ball_owner,
            Some(5),
            "the dispersed wall member collects its clearance"
        );
        assert_eq!(f.raw.len(), 30); // four play draws + 26 free destinations
        assert_eq!(f.snapshot.generator.index, snapshot.generator.index + 30);
        assert_eq!(f.snapshot.history, forecast(&s, &snapshot).unwrap().history);
        let p = |id| f.players.iter().find(|p| p.id == id).unwrap();
        assert_eq!(point(p(5)), [9, 2]);
        assert_eq!(point(p(4)), [10, 3]);
        assert!(!p(4).wall && !p(5).wall);
        assert_eq!(f.stages.iter().filter(|s| s.potential == 0).count(), 3);
        assert!(f
            .stages
            .iter()
            .any(|s| s.label.contains("collects the loose ball")));
        assert!(f.contact_context.as_ref().unwrap().wall_members[1].is_empty());
        assert_eq!(serde_json::to_vec(&context).unwrap(), before);
        assert_eq!(snapshot.generator.index, 5);
        let mut goal_scene = s.clone();
        goal_scene.players.retain(|p| p.id < 4);
        let mut goal_context = context.clone();
        goal_context.walls = Default::default();
        goal_context.wall_members = Default::default();
        let goal = forecast_with_context(&goal_scene, &snapshot, Some(&goal_context)).unwrap();
        assert!(goal.success);
        assert_eq!(goal.ball_position, [10, 1]);
        assert_eq!(goal.ball_owner, Some(goal_scene.ball));
        assert_eq!(goal.contact_context.unwrap().ball_position, [10, 1]);
    }
    #[test]
    fn cross_completion_sweeper_uses_clearance_position_and_energy_without_rng() {
        let mut s = scene();
        s.players.retain(|p| p.id <= 2);
        s.players[1].x = 9;
        s.players[1].y = 4;
        add(&mut s, 3, 1, 10, 4, 0);
        add(&mut s, 4, 1, 10, 2, 0);
        s.players[3].class = "SW".into();
        let mut snapshot: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.balanced = false;
        snapshot.generator.words.fill(0);
        let c = crate::discipline::Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            turn_state: None,
            campaign_generator: snapshot.generator.clone(),
            game: Default::default(),
            players: Default::default(),
            restarts: Default::default(),
            ball_hand: false,
            ball_head: false,
            ball_reflect: None,
            ball_position: [10, 1],
            walls: Default::default(),
            wall_members: Default::default(),
        };
        let baseline = forecast(&s, &snapshot).unwrap();
        let f = forecast_with_context(&s, &snapshot, Some(&c)).unwrap();
        assert_eq!(f.ball_position, [9, 3]);
        assert_eq!(point(&f.players[3]), [10, 3]);
        assert_eq!(f.players[3].energy, 98.);
        assert_eq!(f.raw, baseline.raw);
        assert_eq!(f.history, baseline.history);
        assert!(f.stages.iter().any(|s| s.label.contains("sweeper shift")));
    }
    #[test]
    fn normal_corner_cross_uses_factor_twenty_five_and_the_heading_sequence() {
        let mut snapshot: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.balanced = false;
        snapshot.generator.words.fill(0);
        for team in 0..2 {
            for y in [0, 6] {
                let mut s = scene();
                for p in &mut s.players {
                    if team == 1 {
                        p.team = 1 - p.team;
                        p.x = 11 - p.x;
                    }
                }
                s.players[0].x = if team == 0 { 11 } else { 0 };
                s.players[0].y = y;
                s.target = [if team == 0 { 10 } else { 1 }, if y == 0 { 5 } else { 1 }];
                assert!(result(&s).legal);
                let f = forecast(&s, &snapshot).unwrap();
                assert!(f.success);
                assert_eq!(f.stages[1].potential, 25);
                assert_eq!(f.ball_position, [if team == 0 { 11 } else { 0 }, 3]);
                assert_eq!(f.players[0].energy, 92.);
                assert_eq!(f.players[1].energy, 93.);
                assert_eq!(f.raw.len(), 4);
            }
        }
    }
    #[test]
    fn all_contested_heading_rows_keep_native_positions_on_ties_wins_and_misses() {
        // Native row110/101/011 branches: front+middle, front+deep, middle+deep.
        for (near, deep, near_team) in [(0, 1, 0), (0, 1, 1), (0, 2, 1), (1, 2, 1)] {
            for mirror in [false, true] {
                for branch in ["tie", "deep wins", "both miss"] {
                    let mut s = scene();
                    s.players.retain(|p| p.id <= 2);
                    s.players[0].y = 0;
                    s.players[0].giftedness = 0;
                    s.players[0].attributes[1] = 1000.;
                    s.players[1].x = 10 - near;
                    s.players[1].y = 3;
                    s.players[1].team = near_team;
                    s.players[1].class = "D".into();
                    s.players[1].abilities.insert("skill_head_play".into(), 1);
                    add(&mut s, 3, 1 - near_team, 10 - deep, 3, 1);
                    if mirror {
                        for p in &mut s.players {
                            p.team = 1 - p.team;
                            p.x = 11 - p.x;
                            p.y = 6 - p.y;
                        }
                        s.target = [1, 1];
                    }
                    let mut snapshot: crate::draw_forecast::Snapshot = serde_json::from_str(
                        include_str!("../../tests/fixtures/draw-snapshot.json"),
                    )
                    .unwrap();
                    snapshot.balanced = false;
                    snapshot.generator.words.fill(0);
                    if branch == "deep wins" {
                        snapshot.generator.words[snapshot.generator.cursor + 2] = 0x80000000;
                    }
                    if branch == "both miss" {
                        snapshot.generator.words[snapshot.generator.cursor] = 0x80000000;
                        snapshot.generator.words[snapshot.generator.cursor + 1] = 0x80000000;
                    }
                    let f = forecast(&s, &snapshot).unwrap();
                    let front = if mirror { 1 } else { 10 };
                    let middle = if mirror { 2 } else { 9 };
                    let at = |id| point(f.players.iter().find(|p| p.id == id).unwrap());
                    let (n, d) = if branch == "deep wins" {
                        (middle, front)
                    } else {
                        (front, middle)
                    };
                    assert_eq!(
                        at(2),
                        [n, 3],
                        "near={near},deep={deep},mirror={mirror},branch={branch}"
                    );
                    assert_eq!(
                        at(3),
                        [d, 3],
                        "near={near},deep={deep},mirror={mirror},branch={branch}"
                    );
                    let rolls: Vec<_> = f
                        .stages
                        .iter()
                        .filter(|t| t.label.ends_with(" · header"))
                        .collect();
                    assert_eq!(rolls.len(), 2);
                    assert!(rolls[0].label.starts_with("Player 3"));
                    if branch == "both miss" {
                        assert_eq!(f.outcome, "Cross passes all aerial contenders");
                        assert!(rolls.iter().all(|t| t.roll < t.against.unwrap() as f64));
                    } else if branch == "deep wins" {
                        assert!(rolls[0].roll > rolls[1].roll);
                    } else {
                        assert_eq!(rolls[0].roll, rolls[1].roll);
                    }
                }
            }
        }
    }
    #[test]
    fn crossing_energy_tracks_reached_contests_and_wall_interception() {
        let mut s = scene();
        s.players[1].x = 8;
        s.players[1].y = 4;
        add(&mut s, 4, 1, 10, 3, 0);
        s.players.last_mut().unwrap().wall = true;
        add(&mut s, 5, 1, 10, 4, 0);
        let mut snapshot: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.balanced = false;
        snapshot.generator.words.fill(0);
        let f = forecast(&s, &snapshot).unwrap();
        let p = |id| f.players.iter().find(|p| p.id == id).unwrap();
        assert_eq!(p(1).energy, 92.);
        assert_eq!(p(4).energy, 100.);
        assert_eq!(p(2).energy, 100.);
        assert_eq!(p(5).energy, 100.);
        assert_eq!(
            point(p(2)),
            [8, 4],
            "unreached front/deep contest keeps the deep runner back"
        );
        s.players.retain(|p| p.id != 4);
        let f = forecast(&s, &snapshot).unwrap();
        let p = |id| f.players.iter().find(|p| p.id == id).unwrap();
        assert_eq!(p(2).energy, 88.);
        assert_eq!(p(5).energy, 89.);
        assert_eq!(point(p(2)), [9, 4]);
        assert_eq!(point(p(5)), [10, 4]);
        assert_eq!(f.outcome, "Cleared by Player 5");
    }
    #[test]
    fn cross_energy_is_deferred_and_uses_native_duration_weather_and_discount() {
        let mut s = scene();
        s.weather = "hot".into();
        let mut snapshot: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.balanced = false;
        snapshot.generator.words.fill(0);
        let plain = forecast(&s, &snapshot).unwrap();
        assert_eq!(plain.players[0].energy, 89.);
        assert_eq!(plain.players[1].energy, 90.);
        assert_eq!(
            plain.players[2].energy, 95.,
            "keeper pays heat3 and reached Control duel2"
        );
        let mut context = crate::discipline::Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            turn_state: None,
            campaign_generator: snapshot.generator.clone(),
            game: crate::discipline::Context::default(),
            players: Default::default(),
            restarts: Default::default(),
            ball_hand: false,
            ball_head: false,
            ball_reflect: None,
            ball_position: [10, 1],
            walls: Default::default(),
            wall_members: Default::default(),
        };
        context.game.action_duration = 1.;
        context.players.insert(
            1,
            crate::discipline::Player {
                id: 1,
                energy: 100.,
                action_energy: Some(6.),
                energy_bonus: 2.,
                ..Default::default()
            },
        );
        let f = forecast_with_context(&s, &snapshot, Some(&context)).unwrap();
        assert_eq!(f.players[0].energy, 95.);
        assert_eq!(f.players[1].energy, 95.);
        assert_eq!(f.contact_context.unwrap().players[&1].energy, 95.);
        assert_eq!(
            f.raw, plain.raw,
            "deferred charges do not alter this play's rolls"
        );
        context.ball_hand = true;
        assert!(forecast_with_context(&s, &snapshot, Some(&context))
            .err()
            .unwrap()
            .contains("held or in aerial possession"));
        context.ball_hand = false;
        context.ball_head = true;
        assert!(forecast_with_context(&s, &snapshot, Some(&context))
            .err()
            .unwrap()
            .contains("held or in aerial possession"));
    }
    #[test]
    fn failed_cross_disables_even_basic_forward_and_rejects_reuse() {
        let mut s = scene();
        s.players[0].class = "F".into();
        s.players[0].attributes[1] = 1.;
        let mut snapshot: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.balanced = false;
        snapshot.generator.words.fill(u32::MAX);
        snapshot.generator.cursor = 0;
        let mut c = crate::discipline::Captured {
            use_wait: None,
            penalty_manager_dispatch: None,
            manual_changes_allowed: None,
            turn_state: None,
            campaign_generator: snapshot.generator.clone(),
            game: Default::default(),
            players: Default::default(),
            restarts: Default::default(),
            ball_hand: false,
            ball_head: false,
            ball_reflect: None,
            ball_position: [10, 1],
            walls: Default::default(),
            wall_members: Default::default(),
        };
        c.players.insert(
            1,
            crate::discipline::Player {
                id: 1,
                energy: 100.,
                ..Default::default()
            },
        );
        c.players.get_mut(&1).unwrap().sporting_anger = Some(crate::sporting_anger::State {
            progress: 90.,
            factor: 1.,
            rate: 100.,
            duration_bonus: 0,
            energy_loss: 0.,
        });
        let before = serde_json::to_value(&c).unwrap();
        let f = forecast_with_context(&s, &snapshot, Some(&c)).unwrap();
        assert!(!f.success);
        assert_eq!(
            f.contact_context.as_ref().unwrap().players[&1]
                .sporting_anger
                .as_ref()
                .unwrap()
                .progress,
            90.,
            "missing a neutral delivery roll does not award meter"
        );

        assert!(f.contact_context.as_ref().unwrap().players[&1].unavailable);
        assert!(f
            .stages
            .iter()
            .any(|s| s.label.contains("cannot act again")));
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
        c.players.get_mut(&1).unwrap().unavailable = true;
        assert!(forecast_with_context(&s, &snapshot, Some(&c))
            .err()
            .unwrap()
            .contains("unavailable"));
    }
    #[test]
    fn wall_blocks_deeper_heading_runs_and_mishit_flight_still_checks_wall() {
        let mut s = scene();
        s.players[1].x = 9;
        add(&mut s, 4, 1, 10, 3, 0);
        s.players.last_mut().unwrap().wall = true;
        assert!(!headers(&s, &s.players[0])
            .iter()
            .flat_map(|(_, g)| g)
            .any(|h| h.p.id == 2));
        s.players[1].x = 10;
        s.players[1].y = 4;
        s.players[0].attributes[1] = 1.;
        let mut snapshot: crate::draw_forecast::Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        snapshot.balanced = false;
        snapshot.generator.words.fill(0);
        // Potential 1 does not draw: the first value is the cross factor.
        snapshot.generator.words[snapshot.generator.cursor] = 0x80000000;
        snapshot.generator.words[snapshot.generator.cursor + 2] = 0x80000000;
        let f = forecast(&s, &snapshot).unwrap();
        assert_eq!(f.stages[0].roll, 1.);
        assert!(f.stages[1].roll > 1.);
        assert!(f.outcome.starts_with("Cleared by wall"));
        assert_eq!(f.raw.len(), 4); // factor, flight bounce, wall, clearance
        assert_eq!(f.stages.len(), 3);
    }
    #[test]
    fn retained_header_and_factor_match_independent_exhaustive_count() {
        let mut s = scene();
        s.players[1].class = "F".into();
        s.players[1].abilities.clear();
        let mut wins = 0u64;
        for passing in 1..90 {
            for factor in 1..5 {
                for heading in 1..25 {
                    for keeper in 1..30 {
                        if passing >= factor && heading >= factor && heading >= keeper {
                            wins += 1;
                        }
                    }
                }
            }
        }
        let exact = wins as f64 / (89. * 4. * 24. * 29.);
        assert!((result(&s).success - exact).abs() < 1e-12);
    }
}
