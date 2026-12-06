//! reaction.check_before_end and field_action.advance_patch_end_turn.
use crate::{
    discipline::{Captured, Player},
    format::Result,
    match_attributes::Patch,
    play_calculator::{point, Footballer, Scene, SkillModifiers},
};
#[cfg(test)]
#[path = "turn_patches_tests.rs"]
pub(crate) mod tests;

pub(crate) struct Effect {
    pub player: usize,
    pub target: Option<usize>,
    pub detail: String,
}
fn sums(patches: &[Patch]) -> (f64, f64) {
    patches.iter().fold((0., 0.), |(a, b), p| {
        (a + p.initial_skill_delta, b + p.passive_skill_delta)
    })
}
pub(crate) fn attributes(
    p: &Footballer,
    n: &Player,
    weather: &str,
    ball: Option<u32>,
    active_team: u8,
    red_cards: u32,
) -> Option<[f64; 4]> {
    let mut m = n.attribute_model.clone()?;
    let patches = n.native_patches.as_deref()?;
    if patches.iter().any(|p| !p.modeled) {
        return None;
    }
    m.position = point(p);
    m.goalkeeper = p.is_goalkeeper();
    m.team_turn = p.team == active_team;
    m.has_ball = ball == Some(p.id);
    m.red_cards = red_cards;
    // A newly performed Nutmeg is kept in the existing action-age ledger.
    // Its additions still occur inside the patch loop, before boost and clamp.
    if n.attribute_additions.iter().any(|v| *v != 0.) {
        let mut all = patches.to_vec();
        all.push(Patch {
            id: "kick_forward".into(),
            attribute_delta: n.attribute_additions,
            modeled: true,
            ..Default::default()
        });
        Some(m.with_patches(p.energy, weather, &all))
    } else {
        Some(m.with_patches(p.energy, weather, patches))
    }
}
pub(crate) fn replace(
    p: &mut Footballer,
    n: &mut Player,
    patches: Vec<Patch>,
    gf: f64,
) -> Result<()> {
    if patches
        .iter()
        .chain(n.native_patches.as_deref().unwrap_or(&[]))
        .any(|p| !p.modeled)
    {
        return Err(
            "A captured patch has unsupported effects; cannot reconstruct the next turn reliably"
                .into(),
        );
    }
    let (old_initial, old_passive) = sums(n.native_patches.as_deref().unwrap_or(&[]));
    let (initial, passive) = sums(&patches);
    let old = n.native_patches.as_deref().unwrap_or(&[]);
    let old_luck: i32 = old.iter().map(|p| p.luck_delta).sum();
    let new_luck: i32 = patches.iter().map(|p| p.luck_delta).sum();
    let old_energy: f32 = old.iter().map(|p| p.action_energy_delta).sum();
    let new_energy: f32 = patches.iter().map(|p| p.action_energy_delta).sum();
    n.luck_bonus += new_luck - old_luck;
    if let Some(energy) = &mut n.action_energy {
        *energy += new_energy - old_energy;
    }
    n.weak_skill = i32::from(n.luck_bonus == 0 && p.energy <= 50.);
    let m = p.skill_modifiers.get_or_insert(SkillModifiers {
        base: 5. + p.giftedness as f64 * gf,
        before_weather: 0.,
        after_weather: 0.,
        initial_only: 0.,
        snow_penalty: None,
    });
    if n.skill_baseline.is_none() {
        m.after_weather += passive - old_passive;
        m.initial_only += (initial - passive) - (old_initial - old_passive);
    }
    n.control_patch = patches
        .iter()
        .any(|p| matches!(p.id.as_str(), "control" | "strong_control"));
    if !n.pressing_cache_known
        && (n
            .native_patches
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .any(|p| p.id == "pressing_target")
            || patches.iter().any(|p| p.id == "pressing_target"))
    {
        n.movement_blocked = patches
            .iter()
            .any(|p| p.id == "pressing_target" && p.blocks_movement);
        n.pressing_move_energy = patches
            .iter()
            .filter(|p| p.id == "pressing_target")
            .map(|p| p.pressing_move_energy)
            .sum();
    }
    n.native_patches = Some(patches);
    Ok(())
}

fn effect_name(id: &str) -> String {
    match id {
        "luck" => "Motivation".into(),
        "kick_forward" => "Nutmeg".into(),
        "lofted_pass" => "Lofted pass".into(),
        _ => id.replace('_', " "),
    }
}
/// execute_action calls update_team(-1) for both teams before extra points
/// and turn setup. advance_logic calls update_team(0), without aging again.
/// Production callers spend points in turns::begin and pass no pending spend.
/// Standalone callers may supply acting_team to model a pending point deduction.
pub(crate) fn update_action(
    s: &mut Scene,
    c: &mut Captured,
    ball: Option<u32>,
    delta: i32,
    acting_team: Option<u8>,
) -> Result<Vec<Effect>> {
    c.prepare_ability_refresh()?;
    crate::pressing::synchronize(c)?;
    if ![-1, 0].contains(&delta) {
        return Err("Unsupported native action-age update".into());
    }
    let known = c.turn_state.is_some() || c.restarts.iter().any(|r| r.turns_remaining > 0.);
    let flags: [bool; 2] = std::array::from_fn(|team| {
        c.restarts[team].turns_remaining
            > if acting_team == Some(team as u8) {
                1.
            } else {
                0.
            }
    });
    let actor = s.actor;
    let mut effects = vec![];
    for i in 0..s.players.len() {
        let p = &mut s.players[i];
        let Some(n) = c.players.get_mut(&p.id) else {
            continue;
        };
        // Keep the old independent-scenario ledger usable when no native
        // patch vector was captured. Native captures use the ordered vector.
        if n.native_patches.is_none() {
            if delta == -1 && n.nutmeg_actions > 0 {
                n.nutmeg_actions -= 1;
                if n.nutmeg_actions == 0 {
                    n.attribute_additions = [0.; 4];
                    effects.push(Effect {
                        player: i,
                        target: None,
                        detail: "Nutmeg effect expires".into(),
                    });
                }
            }
            continue;
        }
        let mut patches = n.native_patches.clone().unwrap();
        let mut removed = vec![];
        for index in (0..patches.len()).rev() {
            let patch = &mut patches[index];
            let loses_control = ball != Some(p.id)
                && matches!(
                    patch.id.as_str(),
                    "control" | "strong_control" | "body_defense" | "move"
                );
            let actor_move = delta == -1
                && p.id == actor
                && patch.id == "move"
                && !matches!(s.action.as_str(), "dribble" | "flankrun");
            let aged = if matches!(patch.id.as_str(), "luck" | "lofted_pass" | "kick_forward") {
                if let Some(age) = patch.action_age {
                    let age = age
                        .checked_add(delta)
                        .ok_or("Native patch action age overflow")?;
                    patch.action_age = Some(age);
                    age == 0
                } else {
                    false
                }
            } else {
                false
            };
            if loses_control || actor_move || aged {
                removed.push(patches.remove(index));
            }
        }
        let turn = if known {
            flags[p.team as usize]
        } else {
            n.attribute_model.as_ref().is_some_and(|m| m.team_turn)
        };
        let changed = n
            .attribute_model
            .as_ref()
            .is_some_and(|m| m.team_turn != turn || m.has_ball != (ball == Some(p.id)));
        let removed_any = !removed.is_empty();
        if removed_any {
            replace(p, n, patches, s.genius_factor)?;
            for patch in removed {
                effects.push(Effect {
                    player: i,
                    target: None,
                    detail: if matches!(
                        patch.id.as_str(),
                        "control" | "strong_control" | "body_defense"
                    ) {
                        "Control effect ends after possession is lost".into()
                    } else {
                        format!("{} effect expires", effect_name(&patch.id))
                    },
                });
            }
        } else {
            n.native_patches = Some(patches);
        }
        n.nutmeg_actions = n
            .native_patches
            .as_ref()
            .unwrap()
            .iter()
            .filter(|p| p.id == "kick_forward")
            .filter_map(|p| p.action_age)
            .max()
            .unwrap_or(0)
            .clamp(0, 255) as u8;
        if changed || removed_any {
            refresh_player(
                p,
                n,
                &s.weather,
                ball,
                if turn { p.team } else { u8::MAX },
                c.game.teams[p.team as usize].red_cards,
                s.genius_factor,
            )?;
        }
    }
    // Native update_team completes its aging loop before scanning the meter;
    // a new grant is not aged on the action that generated it.
    for i in 0..s.players.len() {
        let p = &mut s.players[i];
        let Some(n) = c.players.get_mut(&p.id) else {
            continue;
        };
        let Some(anger) = n
            .sporting_anger
            .as_ref()
            .filter(|a| a.progress >= 100.)
            .cloned()
        else {
            continue;
        };
        if n.action_energy.is_none() {
            return Err("Missing native energy cost for Motivation generation".into());
        }
        let base = n
            .attribute_model
            .as_ref()
            .map(|m| m.base)
            .ok_or("Missing native base attributes for Motivation generation")?;
        let mut patches = n
            .native_patches
            .clone()
            .ok_or("Missing native patches for Motivation generation")?;
        patches.retain(|patch| patch.id != "luck");
        let age = crate::sporting_anger::duration(&p.class, anger.duration_bonus);
        let skill = crate::sporting_anger::skill_bonus() * s.genius_factor;
        patches.push(Patch {
            id: "luck".into(),
            action_age: Some(age),
            // Native vectors multiply in fractional f32 units before the
            // portable patch model converts attributes to percent units.
            attribute_delta: base.map(|v| (((v / 100.) as f32)
                * crate::sporting_anger::attribute_bonus() as f32) as f64 * 100.),
            initial_skill_delta: skill,
            passive_skill_delta: skill,
            luck_delta: 1,
            action_energy_delta: anger.energy_loss,
            modeled: true,
            ..Default::default()
        });
        replace(p, n, patches, s.genius_factor)?;
        n.sporting_anger.as_mut().unwrap().progress = 0.;
        let turn = n.attribute_model.as_ref().unwrap().team_turn;
        refresh_player(
            p,
            n,
            &s.weather,
            ball,
            if turn { p.team } else { u8::MAX },
            c.game.teams[p.team as usize].red_cards,
            s.genius_factor,
        )?;
        effects.push(Effect {
            player: i,
            target: None,
            detail: format!("Motivation begins for {age} actions"),
        });
    }
    effects.extend(crate::possession_support::update(s, c, ball)?);
    Ok(effects)
}
/// Native update_man for an explicitly affected player. Passive skill energy
/// deductions do not call this; deferred use_energy and patch insertion do.
pub(crate) fn refresh_player(
    p: &mut Footballer,
    n: &mut Player,
    weather: &str,
    ball: Option<u32>,
    active_team: u8,
    red_cards: u32,
    genius_factor: f64,
) -> Result<()> {
    if let Some(abilities) = &mut n.ability_state {
        abilities.put("p", crate::roster::Value::Vector(vec![p.x as f32, p.y as f32]))?;
        crate::field_player::rebuild_abilities(abilities)?;
        p.abilities.clear();
        for (kind, short, id) in crate::field_player::ability_catalog() {
            let rank = abilities.required(kind)?.required(short)?.number()?;
            if rank > 0. { p.abilities.insert(id.into(), rank as u8); }
        }
    }
    if !crate::skill_state::rebuild(p, n, weather, genius_factor)? {
        if let Some(m) = p.skill_modifiers.as_mut() {
            m.snow_penalty = Some(if weather == "snow" {
                crate::native_math::snow_penalty(
                    m.base,
                    m.before_weather,
                    p.energy,
                    p.max_energy,
                    genius_factor,
                )
            } else {
                0.
            });
        }
    }
    let (Some(_), Some(patches)) = (&n.attribute_model, &n.native_patches) else {
        return Ok(());
    };
    if patches.iter().any(|p| !p.modeled) {
        return Err("A captured patch has unsupported attributes; cannot reconstruct the next turn reliably".into());
    }
    let actual = attributes(p, n, weather, ball, active_team, red_cards)
        .ok_or("Cannot reconstruct native player attributes")?;
    let m = n.attribute_model.as_mut().unwrap();
    m.position = point(p);
    m.goalkeeper = p.is_goalkeeper();
    m.team_turn = p.team == active_team;
    m.has_ball = ball == Some(p.id);
    m.red_cards = red_cards;
    for a in 0..4 {
        p.post_condition_attributes[a] = (((actual[a] / 100.) as f32)
            - crate::native_math::base_attribute(p.attributes[a], p.energy, weather, a))
            as f64
            * 100.;
    }
    n.weak_skill = i32::from(n.luck_bonus == 0 && p.energy <= 50.);
    n.position = point(p);
    n.energy = p.energy as f32;
    Ok(())
}
/// update_team refreshes every player whose team-turn flag changed.
pub(crate) fn refresh(s: &mut Scene, c: &mut Captured, ball: Option<u32>) -> Result<()> {
    c.prepare_ability_refresh()?;
    crate::pressing::synchronize(c)?;
    let active_team = c.active_team();
    for p in &mut s.players {
        if let Some(n) = c.players.get_mut(&p.id) {
            refresh_player(
                p,
                n,
                &s.weather,
                ball,
                active_team,
                c.game.teams[p.team as usize].red_cards,
                s.genius_factor,
            )?;
        }
    }
    Ok(())
}
pub(crate) fn press(
    s: &mut Scene,
    c: &mut Captured,
    ball: Option<u32>,
    team: u8,
) -> Result<Vec<Effect>> {
    press_impl(s, c, ball, team, None, true, false)
}
/// action_move's last-point chain uses the same patch/record operation, but
/// queues its energy alongside the movement entry for ONE global charge.
pub(crate) fn chain_press(
    s: &mut Scene,
    c: &mut Captured,
    ball: Option<u32>,
    source: usize,
) -> Result<Vec<Effect>> {
    let team = s.players[source].team;
    press_impl(s, c, ball, team, Some(source), false, false)
}
/// Explicit action_pressing is available to every adjacent active player.
/// The caller queues its energy with the ordinary action completion pipeline.
pub(crate) fn manual_press(
    s: &mut Scene,
    c: &mut Captured,
    ball: Option<u32>,
    source: usize,
) -> Result<Vec<Effect>> {
    press_impl(
        s,
        c,
        ball,
        s.players[source].team,
        Some(source),
        false,
        true,
    )
}
fn press_impl(
    s: &mut Scene,
    c: &mut Captured,
    ball: Option<u32>,
    team: u8,
    only: Option<usize>,
    charge: bool,
    manual: bool,
) -> Result<Vec<Effect>> {
    let mut effects = vec![];
    if c.restarts[team as usize].free_kick || c.restarts[team as usize].corner {
        return Ok(effects);
    }
    let Some(target) =
        ball.and_then(|id| s.players.iter().position(|p| p.id == id && p.team != team))
    else {
        return Ok(effects);
    };
    let tile = point(&s.players[target]);
    let pressers: Vec<_> = s
        .players
        .iter()
        .enumerate()
        .filter(|(i, p)| {
            only.is_none_or(|j| j == *i)
                && p.team == team
                && (manual || matches!(p.class.as_str(), "LM" | "RM" | "CM"))
                && c.players.get(&p.id).is_some_and(|n| !n.unavailable)
                && (manual
                    || crate::match_attributes::class_zone(
                        &p.class.to_ascii_lowercase(),
                        team,
                        point(p),
                    ))
                && (p.x - tile[0]).abs().max((p.y - tile[1]).abs()) <= 1
        })
        .map(|(i, _)| i)
        .collect();
    for source in pressers {
        let source_id = s.players[source].id;
        crate::action_progress::experience(c, source_id, "action_pressing", 1, None)?;
        crate::action_progress::clear_learning(c, None)?;
        let enhanced = c.players[&source_id].enhanced_pressing;
        let penalty = if enhanced { 30. } else { 15. };
        let mut damp = s.genius_factor as f32 * if enhanced { 2. } else { 1. };
        // reaction.pressing_damp_skill adds the fullback class contribution
        // and half its passive skill potential only in its specialization zone.
        let source_player = &s.players[source];
        if matches!(source_player.class.as_str(), "LD" | "RD")
            && crate::match_attributes::class_zone(
                &source_player.class.to_ascii_lowercase(),
                team,
                point(source_player),
            )
        {
            damp += s.genius_factor as f32;
            damp += ((crate::crossing::skill_potential_for(s, source_player, false) as f32) / 2.)
                .floor();
        }
        let damp = damp as f64;
        let target_id = s.players[target].id;
        let record = crate::pressing::Record {
            source: Some(source_id),
            target: target_id,
            p0: point(&s.players[source]),
            p1: tile,
            ball: tile,
            title: "action_pressing".into(),
            move_energy: 0.,
        };
        let n = c
            .players
            .get_mut(&target_id)
            .ok_or("Missing pressing target context")?;
        if n.attribute_model.is_none() || n.native_patches.is_none() {
            return Err("Automatic pressing needs the native attribute and patch state. Read the running game again.".into());
        }
        let mut patches = n.native_patches.clone().unwrap();
        patches.push(Patch {
            id: "pressing_target".into(),
            turn_age: Some(1),
            source: Some(source_id),
            attribute_delta: [-penalty, -penalty, 0., -penalty],
            initial_skill_delta: -damp,
            passive_skill_delta: -damp,
            press_ball: Some(tile),
            modeled: true,
            ..Default::default()
        });
        replace(&mut s.players[target], n, patches, s.genius_factor)?;
        refresh_player(
            &mut s.players[target],
            n,
            &s.weather,
            ball,
            team,
            c.game.teams[(1 - team) as usize].red_cards,
            s.genius_factor,
        )?;
        let n = c.players.get_mut(&source_id).unwrap();
        n.unavailable = true;
        n.is_presser = true;
        c.restarts[team as usize]
            .pressing
            .get_or_insert_with(Vec::new)
            .push(record);
        if charge {
            crate::movement::apply_action_energy(
                &mut s.players[source],
                Some(n),
                &s.weather,
                c.game.action_duration as f64,
                &[9.],
            );
            refresh_player(
                &mut s.players[source],
                n,
                &s.weather,
                ball,
                team,
                c.game.teams[team as usize].red_cards,
                s.genius_factor,
            )?;
        }
        effects.push(Effect {player:source,target:Some(target),detail:format!(
            "Automatic pressing: −{penalty} Accuracy, Passing and Control; −{damp} skill potential")});
    }
    crate::pressing::synchronize(c)?;
    Ok(effects)
}
pub(crate) fn expire(s: &mut Scene, c: &mut Captured, ball: Option<u32>) -> Result<Vec<Effect>> {
    crate::pressing::synchronize(c)?;
    let mut effects = vec![];
    for i in 0..s.players.len() {
        let id = s.players[i].id;
        let Some(count) = c
            .players
            .get(&id)
            .and_then(|n| n.native_patches.as_ref())
            .map(Vec::len)
        else {
            continue;
        };
        let mut changed = false;
        let mut control = false;
        // The callback mutates the same vector that this reverse loop walks.
        // Removing an earlier patch can shift an already-aged patch back into
        // the loop. Do not batch expiry or walk a snapshot of the patches.
        for index in (0..count).rev() {
            let mut patches = c.players[&id].native_patches.clone().unwrap();
            let Some(patch) = patches.get(index) else {
                continue;
            };
            let Some(age) = patch.turn_age else {
                continue;
            };
            if age != 0 {
                patches[index].turn_age = Some(age - 1);
                c.players.get_mut(&id).unwrap().native_patches = Some(patches);
                continue;
            }
            let patch = patches.remove(index);
            changed = true;
            control |= matches!(patch.id.as_str(), "control" | "strong_control");
            replace(
                &mut s.players[i],
                c.players.get_mut(&id).unwrap(),
                patches,
                s.genius_factor,
            )?;
            effects.push(Effect {
                player: i,
                target: None,
                detail: format!("{} effect expires", effect_name(&patch.id)),
            });
            // control_cancel only queues an animation. Pressing cancellation,
            // in contrast, removes target patches and rebuilds immediately.
            if patch.id == "pressing_target" {
                effects.extend(crate::pressing::cancel_source(
                    s,
                    c,
                    1 - s.players[i].team as usize,
                    patch.source,
                )?);
            }
        }
        // control_end_turn runs once after the loop. A new Nice Pass patch is
        // consequently neither aged nor removed on this boundary.
        if control && c.players[&id].nice_pass_nation {
            let n = c.players.get_mut(&id).unwrap();
            let base = n
                .base_attributes
                .ok_or("Missing native base attributes for Nice Pass")?;
            let mut patches = n.native_patches.clone().unwrap();
            patches.push(Patch {
                id: "nice_pass".into(),
                turn_age: Some(1),
                attribute_delta: [0., ((base[1] / 100.) as f32 * 1.5) as f64 * 100., 0., 0.],
                modeled: true,
                ..Default::default()
            });
            replace(&mut s.players[i], n, patches, s.genius_factor)?;
        }
        if changed {
            let n = c.players.get_mut(&id).unwrap();
            let flags = n
                .attribute_model
                .as_ref()
                .map(|m| (m.has_ball, m.team_turn));
            if let Some((has_ball, team_turn)) = flags {
                let team = s.players[i].team;
                refresh_player(
                    &mut s.players[i],
                    n,
                    &s.weather,
                    has_ball.then_some(id),
                    if team_turn { team } else { u8::MAX },
                    c.game.teams[team as usize].red_cards,
                    s.genius_factor,
                )?;
            }
        }
    }
    // advance_patch_end_turn explicitly cancels source records on patch expiry.
    let active: std::collections::BTreeSet<_> = c
        .players
        .values()
        .flat_map(|p| p.native_patches.as_deref().unwrap_or(&[]))
        .filter(|p| p.id == "pressing_target")
        .filter_map(|p| p.source)
        .collect();
    for p in c.players.values_mut() {
        // Older captures without patch metadata retain their captured status.
        if c.restarts[p.team as usize].pressing.is_none() && p.native_patches.is_some() {
            p.is_presser = active.contains(&p.id);
        }
    }
    refresh(s, c, ball)?;
    Ok(effects)
}

/// Native pressing_update_team compares the ball tile with the one captured
/// when pressing began. Losing the opposing ball owner also cancels records.
pub(crate) fn cancel_moved_ball(
    s: &mut Scene,
    c: &mut Captured,
    ball: Option<u32>,
    tile: [i32; 2],
) -> Result<Vec<Effect>> {
    let mut effects = crate::pressing::update(s, c, ball)?;
    let active_team = c.active_team();
    for i in 0..s.players.len() {
        let id = s.players[i].id;
        let Some(n) = c.players.get_mut(&id) else {
            continue;
        };
        if c.restarts[1 - n.team as usize].pressing.is_some() {
            continue;
        }
        let Some(old) = n.native_patches.as_ref() else {
            continue;
        };
        let patches: Vec<_> = old
            .iter()
            .filter(|p| {
                !(p.id == "pressing_target"
                    && p.source.is_some()
                    && p.press_ball.is_some_and(|at| at != tile))
            })
            .cloned()
            .collect();
        if patches.len() == old.len() {
            continue;
        }
        replace(&mut s.players[i], n, patches, s.genius_factor)?;
        let p = &mut s.players[i];
        refresh_player(
            p,
            n,
            &s.weather,
            ball,
            active_team,
            c.game.teams[p.team as usize].red_cards,
            s.genius_factor,
        )?;
        effects.push(Effect {
            player: i,
            target: None,
            detail: "Pressing ends because the ball moved".into(),
        });
    }
    let active: std::collections::BTreeSet<_> = c
        .players
        .values()
        .flat_map(|p| p.native_patches.as_deref().unwrap_or(&[]))
        .filter(|p| p.id == "pressing_target")
        .filter_map(|p| p.source)
        .collect();
    for p in c.players.values_mut() {
        if c.restarts[p.team as usize].pressing.is_none() && p.native_patches.is_some() {
            p.is_presser = active.contains(&p.id);
        }
    }
    crate::pressing::synchronize(c)?;
    Ok(effects)
}
