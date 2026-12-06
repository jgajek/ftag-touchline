//! Native team.pressing records are independent of the target patch vector.
use crate::{discipline::Captured, format::Result};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub source: Option<u32>,
    pub target: u32,
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub ball: [i32; 2],
    pub title: String,
    pub move_energy: f32,
}
/// Missing legacy records are unknown; an explicit empty vector means none.
pub(crate) fn synchronize(c: &mut Captured) -> Result<()> {
    for side in 0..2 {
        if let Some(records) = &c.restarts[side].pressing {
            for r in records {
                if r.source.is_some_and(|id| {
                    id == 0 || c.players.get(&id).is_some_and(|p| p.team as usize != side)
                }) || r.target == 0
                    || c.players
                        .get(&r.target)
                        .is_some_and(|p| p.team as usize == side)
                    || !r.move_energy.is_finite()
                {
                    return Err("Invalid native pressing record".into());
                }
            }
            for n in c.players.values_mut().filter(|n| n.team as usize == side) {
                n.is_presser = records.iter().any(|r| r.source == Some(n.id));
            }
            for n in c.players.values_mut().filter(|n| n.team as usize != side) {
                n.pressing_cache_known = true;
                n.movement_blocked = records
                    .iter()
                    .any(|r| r.target == n.id && r.title == "action_e_pressing");
                n.pressing_move_energy = records
                    .iter()
                    .filter(|r| r.target == n.id)
                    .fold(0f32, |v, r| v + r.move_energy);
                if let Some(patches) = &mut n.native_patches {
                    for p in patches.iter_mut().filter(|p| p.id == "pressing_target") {
                        p.pressing_move_energy = 0.;
                        p.press_ball = None;
                        for r in records
                            .iter()
                            .filter(|r| r.target == n.id && r.source == p.source)
                        {
                            p.pressing_move_energy = r.move_energy;
                            p.press_ball = Some(r.ball);
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
/// pressing_update_team calls pressing_cancel by source, so a changed record
/// cancels all records of that source in reverse order, one target patch each.
pub(crate) fn update(
    s: &mut crate::play_calculator::Scene,
    c: &mut Captured,
    ball: Option<u32>,
) -> Result<Vec<crate::turn_patches::Effect>> {
    synchronize(c)?;
    let mut effects = vec![];
    for side in 0..2 {
        let Some(records) = &c.restarts[side].pressing else {
            continue;
        };
        let owner = ball
            .and_then(|id| {
                s.players
                    .iter()
                    .find(|p| p.id == id && p.team as usize != side)
            })
            .map(crate::play_calculator::point);
        let count = records.len();
        for index in (0..count).rev() {
            let Some(trigger) = c.restarts[side]
                .pressing
                .as_ref()
                .unwrap()
                .get(index)
                .cloned()
            else {
                continue;
            };
            if owner == Some(trigger.ball) {
                continue;
            }
            effects.extend(cancel_source(s, c, side, trigger.source)?);
        }
    }
    synchronize(c)?;
    Ok(effects)
}
pub(crate) fn cancel_source(
    s: &mut crate::play_calculator::Scene,
    c: &mut Captured,
    side: usize,
    source: Option<u32>,
) -> Result<Vec<crate::turn_patches::Effect>> {
    let mut effects = vec![];
    let Some(records) = &c.restarts[side].pressing else {
        return Ok(effects);
    };
    let count = records.len();
    for i in (0..count).rev() {
        let record = c.restarts[side].pressing.as_ref().unwrap()[i].clone();
        if record.source != source {
            continue;
        }
        let target = s.players.iter().position(|p| p.id == record.target);
        if let Some(target) = target {
            let p = &mut s.players[target];
            let n = c
                .players
                .get_mut(&record.target)
                .ok_or("Missing pressing target state")?;
            let mut patches = n
                .native_patches
                .clone()
                .ok_or("Missing pressing target patches")?;
            if let Some(j) = patches
                .iter()
                .position(|p| p.id == "pressing_target" && p.source == record.source)
            {
                patches.remove(j);
                let flags = n
                    .attribute_model
                    .as_ref()
                    .map(|m| (m.has_ball, m.team_turn))
                    .ok_or("Missing native pressing refresh flags")?;
                crate::turn_patches::replace(p, n, patches, s.genius_factor)?;
                crate::turn_patches::refresh_player(
                    p,
                    n,
                    &s.weather,
                    flags.0.then_some(p.id),
                    if flags.1 { p.team } else { u8::MAX },
                    c.game.teams[p.team as usize].red_cards,
                    s.genius_factor,
                )?;
            }
        }
        c.restarts[side].pressing.as_mut().unwrap().remove(i);
        if let Some(player) = record
            .source
            .and_then(|id| s.players.iter().position(|p| p.id == id))
            .or(target)
        {
            effects.push(crate::turn_patches::Effect {
                player,
                target,
                detail: "Pressing ends after movement, loss of opposing possession or patch expiry"
                    .into(),
            });
        }
    }
    synchronize(c)?;
    Ok(effects)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{match_attributes::Patch, turn_patches};
    fn record(ball: [i32; 2]) -> Record {
        Record {
            source: Some(1),
            target: 101,
            p0: [4, 0],
            p1: [5, 1],
            ball,
            title: "action_pressing".into(),
            move_energy: 0.,
        }
    }
    #[test]
    fn captured_records_own_flags_even_without_patches_and_round_trip_restores_authority() {
        let (_, mut c, _) = turn_patches::tests::fixture();
        let mut first = record([5, 1]);
        first.title = "action_e_pressing".into();
        first.move_energy = 3.;
        let mut second = first.clone();
        second.move_energy = 4.;
        c.restarts[0].pressing = Some(vec![first, second]);
        synchronize(&mut c).unwrap();
        assert!(c.players[&1].is_presser && c.players[&101].movement_blocked);
        assert_eq!(c.players[&101].pressing_move_energy, 7.);
        let json = serde_json::to_string(&c).unwrap();
        let mut copy: Captured = serde_json::from_str(&json).unwrap();
        assert!(!copy.players[&101].pressing_cache_known);
        copy.players.get_mut(&1).unwrap().is_presser = false;
        synchronize(&mut copy).unwrap();
        assert!(copy.players[&1].is_presser && copy.players[&101].pressing_cache_known);
    }
    #[test]
    fn explicit_empty_cache_overrides_orphan_patch_movement_flags() {
        let (_, mut c, _) = turn_patches::tests::fixture();
        c.restarts[0].pressing = Some(vec![]);
        c.players
            .get_mut(&101)
            .unwrap()
            .native_patches
            .as_mut()
            .unwrap()
            .push(Patch {
                id: "pressing_target".into(),
                source: Some(1),
                blocks_movement: true,
                pressing_move_energy: 3.,
                modeled: true,
                ..Default::default()
            });
        c.players.get_mut(&1).unwrap().is_presser = true;
        synchronize(&mut c).unwrap();
        assert!(!c.players[&1].is_presser && !c.players[&101].movement_blocked);
        assert_eq!(c.players[&101].pressing_move_energy, 0.);
    }
    #[test]
    fn source_cancel_removes_one_patch_per_record_and_keeps_unmatched_duplicate() {
        let (mut s, mut c, _) = turn_patches::tests::fixture();
        c.restarts[0].pressing = Some(vec![record([2, 2]), record([5, 1])]);
        let patches = (1..=3)
            .map(|i| Patch {
                id: "pressing_target".into(),
                source: Some(1),
                attribute_delta: [i as f64, 0., 0., 0.],
                modeled: true,
                ..Default::default()
            })
            .collect();
        c.players.get_mut(&101).unwrap().native_patches = Some(patches);
        synchronize(&mut c).unwrap();
        let flags = c.players[&101]
            .attribute_model
            .as_ref()
            .map(|m| (m.has_ball, m.team_turn));
        let events = update(&mut s, &mut c, Some(101)).unwrap();
        assert_eq!(events.len(), 2);
        assert!(c.restarts[0].pressing.as_ref().unwrap().is_empty());
        let left = c.players[&101].native_patches.as_ref().unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].attribute_delta[0], 3.);
        assert!(!c.players[&1].is_presser);
        assert_eq!(
            flags,
            c.players[&101]
                .attribute_model
                .as_ref()
                .map(|m| (m.has_ball, m.team_turn))
        );
    }
    #[test]
    fn lost_opponent_possession_cancels_at_unchanged_tile() {
        let (mut s, mut c, _) = turn_patches::tests::fixture();
        turn_patches::press(&mut s, &mut c, Some(101), 0).unwrap();
        assert_eq!(c.restarts[0].pressing.as_ref().unwrap().len(), 1);
        assert_eq!(update(&mut s, &mut c, None).unwrap().len(), 1);
        assert!(!c.players[&1].is_presser);
        assert!(c.players[&101].native_patches.as_ref().unwrap().is_empty());
    }
    #[test]
    fn expiry_callback_cancels_all_source_records_and_first_remaining_patches() {
        let (mut s, mut c, _) = turn_patches::tests::fixture();
        turn_patches::press(&mut s, &mut c, Some(101), 0).unwrap();
        let duplicate = c.restarts[0].pressing.as_ref().unwrap()[0].clone();
        c.restarts[0].pressing.as_mut().unwrap().push(duplicate);
        let patches = c
            .players
            .get_mut(&101)
            .unwrap()
            .native_patches
            .as_mut()
            .unwrap();
        patches[0].turn_age = Some(0);
        patches.push(Patch {
            id: "pressing_target".into(),
            source: Some(1),
            turn_age: Some(5),
            modeled: true,
            ..Default::default()
        });
        turn_patches::expire(&mut s, &mut c, Some(101)).unwrap();
        assert!(c.restarts[0].pressing.as_ref().unwrap().is_empty());
        assert!(c.players[&101].native_patches.as_ref().unwrap().is_empty());
        assert!(!c.players[&1].is_presser);
    }
    #[test]
    fn expiry_callback_mutates_the_live_reverse_loop_instead_of_a_snapshot() {
        let (mut s, mut c, _) = turn_patches::tests::fixture();
        c.restarts[0].pressing = Some(vec![record([5, 1])]);
        c.players.get_mut(&101).unwrap().native_patches = Some(vec![
            Patch {
                id: "pressing_target".into(),
                source: Some(1),
                turn_age: Some(5),
                modeled: true,
                ..Default::default()
            },
            Patch {
                id: "nice_pass".into(),
                turn_age: Some(5),
                modeled: true,
                ..Default::default()
            },
            Patch {
                id: "pressing_target".into(),
                source: Some(1),
                turn_age: Some(0),
                modeled: true,
                ..Default::default()
            },
            Patch {
                id: "nice_pass".into(),
                turn_age: Some(5),
                modeled: true,
                ..Default::default()
            },
        ]);
        let effects = turn_patches::expire(&mut s, &mut c, Some(101)).unwrap();
        let patches = c.players[&101].native_patches.as_ref().unwrap();
        assert_eq!(patches.len(), 2);
        assert_eq!(patches[0].turn_age, Some(4));
        // The last patch shifts from index3 to index1 during cancellation and
        // is visited twice, exactly as the native mutable reverse traversal.
        assert_eq!(patches[1].turn_age, Some(3));
        assert_eq!(
            effects
                .iter()
                .filter(|e| e.detail == "pressing target effect expires")
                .count(),
            1
        );
        assert!(c.restarts[0].pressing.as_ref().unwrap().is_empty());
    }
    #[test]
    fn stronger_nationality_pressing_keeps_ordinary_record_kind() {
        let (mut s, mut c, _) = turn_patches::tests::fixture();
        c.players.get_mut(&1).unwrap().enhanced_pressing = true;
        turn_patches::press(&mut s, &mut c, Some(101), 0).unwrap();
        let row = &c.restarts[0].pressing.as_ref().unwrap()[0];
        assert_eq!(row.title, "action_pressing");
        assert_eq!(row.move_energy, 0.);
        assert!(!c.players[&101].movement_blocked);
    }
    #[test]
    fn reload_preserves_numeric_source_records_instead_of_stable_link_remapping() {
        let (mut c, mut s, _) = crate::field_match_reload::tests::fixture();
        let r = c.restarts[0].roster.as_mut().unwrap();
        r.players[0]
            .put("placement", crate::roster::Value::Vector(vec![3., 5.]))
            .unwrap();
        r.players[1]
            .put("placement", crate::roster::Value::Vector(vec![3., 0.]))
            .unwrap();
        c.restarts[0].pressing = Some(vec![record([11, 3])]);
        c.restarts[1].pressing = Some(vec![]);
        crate::field_match_reload::replace(
            &mut c,
            &mut s,
            0,
            crate::field_reload::ReloadRequest {
                time: 0.2,
                remove_keeper: false,
                touch_formation: false,
            },
        )
        .unwrap();
        assert_eq!(c.restarts[0].pressing.as_ref().unwrap()[0].source, Some(1));
        assert!(c.players[&1].is_presser);
        assert!(!c.players[&2].is_presser);
    }
}
