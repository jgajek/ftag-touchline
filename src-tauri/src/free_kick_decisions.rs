//! Installed input_breach and field_action.breach_mode_move/skip/phase.
use super::*;
pub(super) fn phase(c: &Captured) -> Result<(usize, &crate::arrangements::Phase)> {
    let (slot, p) = active_phase(c)?;
    if p.kind != "free_kick" || slot != p.kick_team as usize {
        return Err("Invalid free-kick setup phase".into());
    }
    let wall = p
        .wall_position
        .ok_or("Free-kick wall position was not captured")?;
    if !playable(wall) || wall == p.ball || [0, 11].contains(&wall[0]) {
        return Err("Invalid free-kick wall square".into());
    }
    let expected = if p.move_count < 4 {
        1 - p.kick_team
    } else {
        p.kick_team
    };
    if p.move_count > 6 || p.active_team != expected {
        return Err("Invalid free-kick placement counter".into());
    }
    let points = if p.move_count < 4 {
        4 - p.move_count
    } else {
        7 - p.move_count
    } as f32;
    if c.restarts[expected as usize].turns_remaining != points
        || c.restarts[1 - expected as usize].turns_remaining != 0.
    {
        return Err("Free-kick placement points do not match the phase".into());
    }
    Ok((slot, p))
}
fn allowed(s: &Scene, p: &crate::arrangements::Phase, i: usize, to: [i32; 2]) -> bool {
    if !playable(to) {
        return false;
    }
    if p.move_count == 4 {
        return to == p.ball;
    }
    // search_map includes every player in a wall. Only the defending wall
    // exception permits stacking, including a source already on that square.
    let empty = !s.players.iter().any(|v| point(v) == to);
    if p.move_count < 4 {
        Some(to) == p.wall_position || (to != point(&s.players[i]) && to != p.ball && empty)
    } else {
        to != point(&s.players[i]) && empty
    }
}
pub(super) fn choices(s: &Scene, c: &Captured) -> Result<Vec<Choice>> {
    let (_, p) = phase(c)?;
    let mut out = vec![];
    if p.move_count != 4 {
        out.push(Choice::Skip);
    }
    for player in &s.players {
        let Ok(i) = selected(s, c, player.id, p.active_team as usize) else {
            continue;
        };
        if p.move_count == 4 {
            out.push(Choice::Place {
                player: player.id,
                position: p.ball,
            });
            continue;
        }
        for x in 0..12 {
            for y in 0..7 {
                if allowed(s, p, i, [x, y]) {
                    out.push(Choice::Place {
                        player: player.id,
                        position: [x, y],
                    });
                }
            }
        }
    }
    Ok(out)
}
pub(super) fn preview(scene: &Scene, context: &Captured, choice: &Choice) -> Result<Preview> {
    let (slot, original) = phase(context)?;
    let mut p = original.clone();
    let mut s = scene.clone();
    let mut c = context.clone();
    let side = p.active_team as usize;
    match choice {
        Choice::PenaltyCell { .. } => {
            return Err("Penalty cells are unavailable during a free kick".into())
        }
        Choice::Place { player, position } => {
            let i = selected(&s, &c, *player, side)?;
            if !allowed(&s, &p, i, *position) {
                return Err("That free-kick placement square is unavailable".into());
            }
            s.players[i].x = position[0];
            s.players[i].y = position[1];
            if p.move_count == 4 {
                crate::turns::sync_ball_slots(&s, &mut c, Some(*player));
                s.ball = *player;
            }
            if p.move_count < 4 && Some(*position) == p.wall_position {
                if c.wall_members[side].iter().any(|m| m.player == *player) {
                    return Err("This player is already in the free-kick wall".into());
                }
                c.wall_members[side].push(crate::discipline::WallMember {
                    player: *player,
                    position: *position,
                });
                c.walls[side].push(*position);
                s.players[i].wall = true;
                c.players.get_mut(player).unwrap().wall = true;
            }
            c.players.get_mut(player).unwrap().unavailable = true;
            c.restarts[side].turns_remaining -= 1.;
        }
        Choice::Skip => {
            if p.move_count == 4 {
                return Err(
                    "Select the free-kick taker before skipping attacking placements".into(),
                );
            }
            p.move_count += c.restarts[side].turns_remaining as u32 - 1;
            c.restarts[side].turns_remaining = 0.;
        }
        Choice::Cover { .. } => {
            return Err("Marking choices are only available during corner setup".into())
        }
    }
    let boundary = p.move_count == 3 || p.move_count == 6;
    let ready = p.move_count == 6;
    if boundary {
        for n in c.players.values_mut().filter(|n| n.team as usize == side) {
            n.unavailable = false;
        }
        c.restarts[side].turns_remaining = if ready { 2. } else { 0. };
        c.restarts[1 - side].turns_remaining = if ready { 0. } else { 3. };
        if !ready {
            p.active_team = 1 - side as u8;
        }
        c.game.ball_team_turn = if c.restarts[0].ball_slot >= 0 {
            0
        } else if c.restarts[1].ball_slot >= 0 {
            1
        } else {
            -1
        };
    }
    p.move_count += 1;
    if ready {
        c.restarts[slot].phase = None;
        c.restarts[slot].free_kick = true;
        if let Some(t) = c.turn_state.as_mut() {
            t.restart_active = false;
        }
    } else {
        c.restarts[slot].phase = Some(p.clone());
    }
    for player in &s.players {
        c.players
            .get_mut(&player.id)
            .ok_or("Missing free-kick player state")?
            .position = point(player);
    }
    advance_setup(&mut s, &mut c)?;
    c.synchronize_roster(&s)?;
    Ok(Preview {
        scene: s,
        contact_context: c,
        active_team: p.active_team,
        ready_for_play: ready,
        draw_snapshot: None,
        raw: vec![],
        penalty_result: None,
    })
}
