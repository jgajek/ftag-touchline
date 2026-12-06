//! Source execute_corner_cover, before the selected corner action.
use crate::{
    discipline::Captured,
    draw_forecast::Snapshot,
    format::Result,
    play_calculator::{point, Scene},
};
use std::collections::BTreeMap;
fn costs() -> &'static BTreeMap<String, f64> {
    static VALUE: std::sync::OnceLock<BTreeMap<String, f64>> = std::sync::OnceLock::new();
    VALUE.get_or_init(|| {
        let data: serde_json::Value =
            serde_json::from_str(include_str!("../data/action-progress.json")).unwrap();
        serde_json::from_value(data["corner_push_energy"].clone()).unwrap()
    })
}
pub(crate) struct Event {
    pub target: u32,
    pub marker: u32,
    pub tile: [i32; 2],
    pub rolls: Option<[u32; 2]>,
    pub potentials: Option<[u32; 2]>,
    pub moved: bool,
}
fn control(s: &Scene, c: &Captured, i: usize, team: u8) -> Result<u32> {
    let p = &s.players[i];
    let n = c
        .players
        .get(&p.id)
        .ok_or("Missing corner contest player")?;
    let values = if n.attribute_additions.iter().any(|v| *v != 0.) {
        crate::turn_patches::attributes(
            p,
            n,
            &s.weather,
            Some(s.ball),
            team,
            c.game.teams[p.team as usize].red_cards,
        )
    } else {
        None
    };
    let v = values.unwrap_or_else(|| {
        std::array::from_fn(|j| {
            crate::native_math::add_attributes(
                crate::play_calculator::effective_attributes(p, &s.weather)[j],
                n.attribute_additions[j],
            )
        })
    })[3];
    Ok(crate::native_math::attribute_roll(v, 1.))
}
pub(crate) fn execute(
    s: &mut Scene,
    c: &mut Captured,
    rng: &mut Snapshot,
    raw: &mut Vec<u32>,
) -> Result<Vec<Event>> {
    let actor = s
        .players
        .iter()
        .position(|p| p.id == s.actor)
        .ok_or("Missing corner actor")?;
    let team = s.players[actor].team;
    if !c.restarts[team as usize].corner {
        return Ok(vec![]);
    }
    let side = 1 - team as usize;
    let Some(records) = c.restarts[side].corner_cover.clone() else {
        return Ok(vec![]);
    };
    if records.is_empty() {
        return Ok(vec![]);
    }
    let origin = point(
        s.players
            .iter()
            .find(|p| p.id == s.ball)
            .ok_or("Missing corner ball carrier")?,
    );
    let selected_target = s
        .players
        .iter()
        .find(|p| !p.wall && point(p) == s.target)
        .map(|p| p.id);
    let mut sorted = records;
    sorted.sort_by_key(|r| (r.p0[0] - origin[0]).abs().max((r.p0[1] - origin[1]).abs()));
    let mut grouped = vec![];
    while !sorted.is_empty() {
        let first = sorted.remove(0);
        let target = first.target;
        grouped.push(first);
        let mut i = 0;
        while i < sorted.len() {
            if sorted[i].target == target {
                grouped.push(sorted.remove(i));
            } else {
                i += 1;
            }
        }
    }
    let mut previous = None;
    let mut shared = 0;
    let mut moved = false;
    let mut energy = BTreeMap::<u32, Vec<f64>>::new();
    let mut events = vec![];
    for record in grouped {
        let a = s
            .players
            .iter()
            .position(|p| p.id == record.target && p.team == team)
            .ok_or("Missing corner target field slot")?;
        let d = s
            .players
            .iter()
            .position(|p| p.id == record.source && p.team as usize == side)
            .ok_or("Missing corner marker field slot")?;
        if previous != Some(record.target) {
            let potential = control(s, c, a, team)?;
            shared = rng.roll(potential, s.players[a].giftedness, team, raw);
            previous = Some(record.target);
            moved = false;
        }
        if moved {
            events.push(Event {
                target: record.target,
                marker: record.source,
                tile: record.p0,
                rolls: None,
                potentials: None,
                moved: false,
            });
            continue;
        }
        let potentials = [control(s, c, a, team)?, control(s, c, d, team)?];
        let defender = rng.roll(potentials[1], s.players[d].giftedness, 1 - team, raw);
        let rolls = [shared, defender];
        crate::sporting_anger::duel(c, [record.target, record.source], potentials, rolls);
        energy
            .entry(record.source)
            .or_default()
            .push(costs()["attack"]);
        energy
            .entry(record.target)
            .or_default()
            .push(costs()["defense"]);
        let won = defender > shared;
        if won {
            s.players[d].x = record.p1[0];
            s.players[d].y = record.p1[1];
            s.players[a].x = record.p0[0];
            s.players[a].y = record.p0[1];
            moved = true;
            crate::action_progress::success(c, record.source, 1.)?;
        }
        for (id, success) in [
            (record.source, u8::from(won)),
            (record.target, u8::from(!won)),
        ] {
            let position = c
                .players
                .get(&id)
                .and_then(|n| n.start_position)
                .ok_or("Missing original corner XP position")?;
            crate::action_progress::experience(c, id, "corner_push", success, Some(position))?;
        }
        events.push(Event {
            target: record.target,
            marker: record.source,
            tile: record.p1,
            rolls: Some(rolls),
            potentials: Some(potentials),
            moved: won,
        });
    }
    c.restarts[side].corner_cover = Some(vec![]);
    if let Some(id) = selected_target {
        s.target = point(s.players.iter().find(|p| p.id == id).unwrap());
    }
    for p in &mut s.players {
        let n = c
            .players
            .get_mut(&p.id)
            .ok_or("Missing corner field player state")?;
        n.position = point(p);
        if let Some(entries) = energy.get(&p.id) {
            crate::movement::apply_action_energy(
                p,
                Some(n),
                &s.weather,
                c.game.action_duration as f64,
                entries,
            );
            n.energy = p.energy as f32;
            crate::turn_patches::refresh_player(
                p,
                n,
                &s.weather,
                Some(s.ball),
                team,
                c.game.teams[p.team as usize].red_cards,
                s.genius_factor,
            )?;
        }
    }
    c.synchronize_roster(s)?;
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        restart_decisions::{preview, Choice},
        roster::Value,
    };
    fn fixture(at: [i32; 2], markers: [[i32; 2]; 2], extra: bool) -> (Scene, Captured, Snapshot) {
        let (mut c, mut s) =
            crate::movement::tests::skill_progress_fixture("skill_corner_maple", 1.);
        c.restarts[0].roster.as_mut().unwrap().players[2]
            .put("placement", Value::Vector(vec![3., 1.]))
            .unwrap();
        if extra {
            c.restarts[0].roster.as_mut().unwrap().players[3]
                .put("placement", Value::Vector(vec![3., 2.]))
                .unwrap();
        }
        let kicker = if extra { 4 } else { 3 };
        let mut r: Snapshot =
            serde_json::from_str(include_str!("../../tests/fixtures/draw-snapshot.json")).unwrap();
        r.generator.words.fill(0);
        r.generator.cursor = 0;
        r.balanced = false;
        crate::arrangements::complete(
            &mut s,
            &mut c,
            false,
            [11, 0],
            1,
            false,
            Some((&mut r.generator, &mut vec![])),
        )
        .unwrap()
        .unwrap();
        for side in &mut c.restarts {
            side.corner_cover = Some(vec![]);
        }
        let mut f = preview(
            &s,
            &c,
            &Choice::Place {
                player: kicker,
                position: [11, 0],
            },
        )
        .unwrap();
        f = preview(
            &f.scene,
            &f.contact_context,
            &Choice::Place {
                player: 2,
                position: at,
            },
        )
        .unwrap();
        f = preview(
            &f.scene,
            &f.contact_context,
            &if extra {
                Choice::Place {
                    player: 3,
                    position: [10, 2],
                }
            } else {
                Choice::Skip
            },
        )
        .unwrap();
        f = preview(
            &f.scene,
            &f.contact_context,
            &Choice::Cover {
                player: 103,
                position: markers[0],
                target: 2,
            },
        )
        .unwrap();
        f = preview(
            &f.scene,
            &f.contact_context,
            &Choice::Cover {
                player: 102,
                position: markers[1],
                target: 2,
            },
        )
        .unwrap();
        f = preview(&f.scene, &f.contact_context, &Choice::Skip).unwrap();
        s = f.scene;
        c = f.contact_context;
        s.actor = kicker;
        s.ball = kicker;
        s.action = "olympic".into();
        s.target = [11, 3];
        for p in &mut s.players {
            p.attributes[3] = 20.;
            p.post_condition_attributes[3] = 0.;
            p.giftedness = 0;
            p.energy = 100.;
            c.players.get_mut(&p.id).unwrap().energy = 100.;
        }
        c.game.duration = 43.;
        r.generator.words.fill(0);
        r.generator.cursor = 0;
        (s, c, r)
    }
    #[test]
    fn native_marking_before_olympic_reuses_roll_cancels_after_push_and_preserves_source_xp_and_energy(
    ) {
        for branch in ["first_wins", "second_wins", "both_fail"] {
            let (s, c, mut r) = fixture([10, 3], [[9, 4], [9, 2]], false);
            if branch == "first_wins" {
                r.generator.words[1] = 0x12dd9bb3;
            }
            if branch == "second_wins" {
                r.generator.words[2] = 0x12dd9bb3;
            }
            let before = serde_json::to_value(&c).unwrap();
            let f = crate::movement::forecast(&s, &r, &c).unwrap();
            let events: Vec<_> = f
                .stages
                .iter()
                .filter(|e| e.kind == "corner-cover")
                .collect();
            assert_eq!(events.len(), 2, "{branch}");
            assert_eq!(
                events[0].opponent,
                Some(102),
                "native range sort changes original marker order"
            );
            assert_eq!(events[1].opponent, Some(103));
            assert_eq!(events[0].rolls.unwrap()[0], 1);
            assert_eq!(events[1].rolls.is_none(), branch == "first_wins");
            if branch != "first_wins" {
                assert_eq!(events[1].rolls.unwrap()[0], 1, "shared attacker roll");
            }
            let at = |id| point(f.players.iter().find(|p| p.id == id).unwrap());
            assert_eq!(
                at(2),
                match branch {
                    "first_wins" => [9, 2],
                    "second_wins" => [9, 4],
                    _ => [10, 3],
                }
            );
            let energy = |id| f.players.iter().find(|p| p.id == id).unwrap().energy;
            assert_eq!(energy(2), if branch == "first_wins" { 97. } else { 94. });
            assert_eq!(energy(102), 96.);
            assert_eq!(energy(103), if branch == "first_wins" { 100. } else { 96. });
            let own = f.contact_context.restarts[0].roster.as_ref().unwrap();
            let attacker = own.active.iter().find(|m| m.manage_id == 2).unwrap();
            assert_eq!(
                attacker.class_exp.iter().sum::<f32>(),
                match branch {
                    "first_wins" => 1.,
                    "second_wins" => 4.,
                    _ => 6.,
                },
                "{branch}"
            );
            let other = f.contact_context.restarts[1].roster.as_ref().unwrap();
            let first = other.active.iter().find(|m| m.field_id == 102).unwrap();
            let second = other.active.iter().find(|m| m.field_id == 103).unwrap();
            assert_eq!(
                first.success_count,
                if branch == "first_wins" { 1. } else { 0. }
            );
            assert_eq!(
                second.success_count,
                if branch == "second_wins" { 1. } else { 0. }
            );
            assert!(f.contact_context.restarts[1]
                .corner_cover
                .as_ref()
                .unwrap()
                .is_empty());
            assert_eq!(serde_json::to_value(&c).unwrap(), before);
        }
    }
    #[test]
    fn native_cross_reallocates_flight_after_a_selected_marker_tile_occupant_is_displaced() {
        let (mut s, c, mut r) = fixture([10, 5], [[9, 4], [9, 6]], true);
        s.action = "cross".into();
        s.target = [10, 5];
        r.generator.words[1] = 0x12dd9bb3;
        r.generator.words[2] = u32::MAX;
        r.generator.words[3] = u32::MAX;
        let f = crate::crossing::forecast_with_context(&s, &r, Some(&c)).unwrap();
        assert!(f.stages[0].label.contains("attacker displaced"));
        assert!(f.stages[1].label.contains("marking cancelled"));
        assert_eq!(f.ball_position, [10, 5]);
        assert_eq!(f.ball_owner, Some(103));
        assert_eq!(
            point(f.players.iter().find(|p| p.id == s.actor).unwrap()),
            [10, 0]
        );
        assert_eq!(
            f.raw.len(),
            5,
            "two marking draws precede delivery/factor and a failed header"
        );
    }
}
