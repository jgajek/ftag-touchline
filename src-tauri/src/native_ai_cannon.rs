//! Installed AI cannon origin enumeration and trace_cannon_kick. A foreign
//! outfield route occupant rejects the trace; the designated native base.gk
//! reference supplies the ordinary skill contest when present on the route.
use crate::{
    format::Result, native_ai_flight::Estimate, native_ai_map::Map, native_ai_skill as skill,
};
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub keeper: usize,
}
fn valid(p: [i32; 2]) -> bool {
    (0..12).contains(&p[0]) && (0..7).contains(&p[1])
}
fn keeper(map: &Map, index: usize) -> Result<()> {
    if map
        .players
        .get(index)
        .is_none_or(|p| p.field_id / 100 == map.own_team as u32)
    {
        return Err("Invalid native AI cannon keeper reference".into());
    }
    Ok(())
}
/// The native cannon has straight origins at level 0, the two diagonal rays at
/// level 1, and no level-2 origins. A blocking outfield square is appended before
/// stopping; a wall square stops its ray before it is appended.
pub fn origins(
    map: &Map,
    keeper_index: usize,
    level: u8,
    walls: &[[i32; 2]],
) -> Result<Vec<[i32; 2]>> {
    keeper(map, keeper_index)?;
    if level > 2 || walls.iter().any(|p| !valid(*p)) {
        return Err("Invalid native cannon origin request".into());
    }
    let range = skill::parameters("cnk")?["range"].as_f64().unwrap() as i32;
    let goal = [if map.own_team == 0 { 11 } else { 0 }, 3];
    let dx = if map.own_team == 0 { -1 } else { 1 };
    let rays = match level {
        0 => vec![[dx, 0]],
        1 => vec![[dx, -1], [dx, 1]],
        _ => vec![],
    };
    let mut list = vec![];
    for direction in rays {
        for n in 1..=range {
            let p = [goal[0] + direction[0] * n, goal[1] + direction[1] * n];
            if walls.contains(&p) {
                break;
            }
            if !crate::play_calculator::playable_point(p) {
                continue;
            }
            list.push(p);
            if map.at(p).is_some_and(|i| {
                map.players[i].field_id / 100 != map.own_team as u32 && i != keeper_index
            }) {
                break;
            }
        }
    }
    Ok(list)
}
pub fn trace(
    map: &Map,
    candidate: Candidate,
    age: f32,
    local: Option<&skill::LocalContext>,
) -> Result<Estimate> {
    keeper(map, candidate.keeper)?;
    if !valid(candidate.p0) || !valid(candidate.p1) {
        return Err("Invalid native cannon trace coordinates".into());
    }
    let actor = map
        .at(candidate.p0)
        .ok_or("Missing native cannon trace actor")?;
    let mut other = None;
    for p in crate::movement::trace(candidate.p0, candidate.p1) {
        if let Some(i) = map.at(p) {
            if map.players[i].field_id / 100 != map.own_team as u32 {
                if i != candidate.keeper {
                    return Ok(Estimate {
                        chance: -1.,
                        bounce: 0.,
                    });
                }
                other = Some(i);
            }
        }
    }
    if let Some(other) = other {
        let chance = skill::chance(map, actor, other, "cnk", age, local, &mut vec![])?.chance;
        Ok(Estimate { chance, bounce: 1. })
    } else {
        Ok(Estimate {
            chance: 1.,
            bounce: 0.,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{native_ai_map::Man, roster::Value};
    fn player(team: u8, slot: usize, p: [i32; 2]) -> Man {
        let mut values = crate::field_player::create(slot, team).unwrap();
        values
            .put("p", Value::Vector(p.map(|v| v as f32).to_vec()))
            .unwrap();
        values.put("class", Value::Text("cm".into())).unwrap();
        values.put("potential", Value::Number(10.)).unwrap();
        values.put("energy", Value::Number(100.)).unwrap();
        for key in ["prec", "pass", "atak", "cont"] {
            values
                .member_mut("param")
                .unwrap()
                .put(key, Value::Number(1.))
                .unwrap();
        }
        for (kind, short, _) in crate::field_player::ability_catalog() {
            values
                .member_mut(kind)
                .unwrap()
                .put(short, Value::Number(0.))
                .unwrap();
        }
        Man {
            field_id: team as u32 * 100 + slot as u32 + 1,
            values: values.into(),
        }
    }
    #[test]
    fn native_rays_keep_level_order_and_distinguish_blockers_from_walls() {
        for team in 0..2 {
            let x = |n| if team == 0 { 11 - n } else { n };
            let map = Map::new(
                vec![
                    player(team, 0, [x(4), 3]),
                    player(1 - team, 0, [x(0), 3]),
                    player(1 - team, 1, [x(2), 3]),
                ],
                team,
            )
            .unwrap();
            assert_eq!(origins(&map, 1, 0, &[]).unwrap(), [[x(1), 3], [x(2), 3]]);
            assert_eq!(origins(&map, 1, 0, &[[x(2), 3]]).unwrap(), [[x(1), 3]]);
            assert_eq!(
                origins(&map, 1, 1, &[]).unwrap(),
                [
                    [x(1), 2],
                    [x(2), 1],
                    [x(3), 0],
                    [x(1), 4],
                    [x(2), 5],
                    [x(3), 6]
                ]
            );
            assert!(origins(&map, 1, 2, &[]).unwrap().is_empty());
        }
    }
    #[test]
    fn cannon_uses_regular_skill_potential_and_rejects_any_other_opposing_route_object() {
        let mut a = player(0, 0, [8, 3]);
        a.values
            .member_mut("skill")
            .unwrap()
            .put("cnk", Value::Number(3.))
            .unwrap();
        let mut gk = player(1, 0, [11, 3]);
        gk.values
            .member_mut("talent")
            .unwrap()
            .put("strong_gk", Value::Number(1.))
            .unwrap();
        let mut map = Map::new(vec![a.clone(), gk.clone()], 0).unwrap();
        let c = Candidate {
            p0: [8, 3],
            p1: [11, 3],
            keeper: 1,
        };
        let before = serde_json::to_value(&map).unwrap();
        let r = trace(&map, c, 0., None).unwrap();
        let one = 11f32 / 20.;
        assert_eq!(r.chance, (one + one) - (one * one));
        assert_eq!(r.bounce, 1.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        map = Map::new(vec![a, gk, player(1, 1, [10, 3])], 0).unwrap();
        assert_eq!(trace(&map, c, 0., None).unwrap().chance, -1.);
    }
    #[test]
    fn designated_keeper_off_the_route_does_not_create_a_contest() {
        let map = Map::new(vec![player(0, 0, [8, 3]), player(1, 0, [10, 2])], 0).unwrap();
        let r = trace(
            &map,
            Candidate {
                p0: [8, 3],
                p1: [11, 3],
                keeper: 1,
            },
            0.,
            None,
        )
        .unwrap();
        assert_eq!((r.chance, r.bounce), (1., 0.));
    }
}
