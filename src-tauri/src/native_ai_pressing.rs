//! Installed capture.join_pressing and ai_action.trace_pressing. These are
//! probability projections, not executed match actions or forecast duel rolls.
use crate::{
    draw_forecast::Generator,
    format::Result,
    native_ai_map::{attributes, position, Map, Move},
    native_ai_menu::MovementHost,
    native_ai_plan::Item,
    native_ai_reach as reach,
    native_ai_skill::{self as skill, LocalContext},
    roster::Value,
};
#[derive(Clone, Copy)]
pub struct Candidate {
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub enhanced: bool,
    pub damp: f32,
    pub bonus: f32,
    pub free: f32,
    pub extra: f32,
}
fn candidate(
    map: &Map,
    actor: usize,
    at: [i32; 2],
    ball: [i32; 2],
    genius: f32,
) -> Result<Candidate> {
    let man = &map.players[actor];
    let values = &man.values;
    let enhanced = values
        .required("nation_skill")?
        .member("pressing")
        .is_some_and(Value::truthy);
    let class = values
        .required("class")?
        .text()
        .ok_or("Invalid native pressing class")?;
    let zone = crate::match_attributes::class_zone(class, (man.field_id / 100) as u8, at);
    let mut damp = genius * if enhanced { 2. } else { 1. };
    if matches!(class, "ld" | "rd") && zone {
        damp += genius;
        damp += (skill::potential(values, false)? / 2.).floor();
    }
    let free = matches!(class, "lm" | "rm" | "cm") && zone;
    Ok(Candidate {
        p0: at,
        p1: ball,
        enhanced,
        damp,
        bonus: f32::from(free),
        free: f32::from(free),
        extra: 0.,
    })
}
pub struct Routes {
    pub plans: Vec<Vec<Item>>,
    pub raw: Vec<u32>,
}
/// Native combines each subsequent presser BEFORE the existing prefix. At
/// most two pressers are supplied by capture.process_man, in its priority order.
pub fn join(
    map: &Map,
    pressers: &[usize],
    ball: [i32; 2],
    age: f32,
    points: f32,
    local: &LocalContext,
    enable_skill: bool,
    rng: &mut Generator,
) -> Result<Routes> {
    if pressers.len() > 2 || !age.is_finite() || !points.is_finite() {
        return Err("Invalid native pressing route request".into());
    }
    local.validate(map)?;
    let mut next = rng.clone();
    let mut raw = vec![];
    let mut plans = vec![];
    for &actor in pressers {
        let man = map
            .players
            .get(actor)
            .filter(|m| m.field_id / 100 == map.own_team as u32)
            .ok_or("Invalid native pressing route actor")?;
        let at = position(&man.values)?;
        let class = man
            .values
            .required("class")?
            .text()
            .ok_or("Invalid native pressing class")?;
        let auto = matches!(class, "ld" | "rd");
        let free_class = matches!(class, "lm" | "rm" | "cm");
        let distance = (at[0] - ball[0]).abs().max((at[1] - ball[1]).abs());
        let mut current = vec![];
        if distance == 1 {
            current.push(vec![Item::Pressing(candidate(
                map,
                actor,
                at,
                ball,
                local.genius_factor,
            )?)]);
        }
        if distance > 1 || free_class {
            let mut host = MovementHost {
                enable_skill,
                age,
                local: Some(local.clone()),
            };
            let routes = reach::find(map, actor, false, 1, points, &mut next, &mut host)?;
            raw.extend_from_slice(&routes.raw);
            'destinations: for x in (ball[0] - 1).max(1)..=(ball[0] + 1).min(10) {
                for y in (ball[1] - 1).max(0)..=(ball[1] + 1).min(6) {
                    let p = [x, y];
                    if map.at(p).is_some() {
                        continue;
                    }
                    let Some(path) = routes.join_exact(p, 1)? else {
                        continue;
                    };
                    let prefix: Vec<_> = path.commands.iter().map(|c| c.payload).collect();
                    let item = candidate(map, actor, p, ball, local.genius_factor)?;
                    current.push(
                        prefix
                            .iter()
                            .copied()
                            .chain(std::iter::once(Item::Pressing(item)))
                            .collect(),
                    );
                    if auto {
                        current.push(prefix);
                    }
                    // capture.join_pressing 0x7ef4 branches to 0x7f24,
                    // outside the destination loop. Only a failed join goes
                    // through the increment at 0x7f0c. Keep the first reachable
                    // destination, including both fullback variants.
                    break 'destinations;
                }
            }
        }
        plans = if plans.is_empty() {
            current
        } else {
            crate::native_ai_merge::combine(&current, &plans)
        };
    }
    *rng = next;
    Ok(Routes { plans, raw })
}
pub fn trace(map: &mut Map, item: Candidate) -> Result<()> {
    let actor = map.at(item.p0).ok_or("Missing native projected presser")?;
    let target = map
        .at(item.p1)
        .ok_or("Missing native projected pressing target")?;
    if map.players[actor].field_id / 100 == map.players[target].field_id / 100
        || !item.damp.is_finite()
    {
        return Err("Invalid native projected pressing pair".into());
    }
    let old = attributes(&map.players[target].values)?;
    let values = &map.players[target].values;
    let skill = values.required("action_skill")?.clone();
    let initial = values.required("action_skill_init")?.clone();
    let mut change = Move::new(target, item.p1, item.p1, true);
    change.param0 = Some(old);
    change.skill0 = Some(skill.clone());
    change.skill_init0 = Some(initial.clone());
    map.queue(Move::new(actor, item.p0, item.p0, false))?;
    map.queue(change)?;
    let values = &mut map.players[target].values;
    let effect = if item.enhanced { -0.3f32 } else { -0.15f32 };
    for key in ["cont", "prec", "pass"] {
        let p = values
            .member_mut("param")
            .ok_or("Missing native pressed attributes")?;
        let v = p.required(key)?.number()? + effect;
        p.put(key, Value::Number(v as f64))?;
    }
    values.put(
        "action_skill",
        Value::Number((skill.number()? - item.damp) as f64),
    )?;
    values.put(
        "action_skill_init",
        Value::Number((initial.number()? - item.damp) as f64),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_ai_movement_extra::tests::man;
    fn map() -> Map {
        let mut players = vec![
            man(0, 0, [6, 2], "df"),
            man(0, 1, [6, 4], "df"),
            man(1, 0, [7, 3], "cm"),
        ];
        for m in &mut players {
            for (key, value) in [
                ("max_energy", 100.),
                ("action_skill", 2.),
                ("action_skill_init", 3.),
            ] {
                m.values.put(key, Value::Number(value)).unwrap();
            }
        }
        Map::new(players, 0).unwrap()
    }
    fn local() -> LocalContext {
        LocalContext {
            genius_factor: 3.,
            ball: [None, Some(2)],
            pressing: Default::default(),
            wall: [None, None],
        }
    }
    #[test]
    fn pressing_projects_attributes_and_both_skill_values_then_reverts_exactly() {
        let mut map = map();
        let before = serde_json::to_value(&map).unwrap();
        let item = candidate(&map, 0, [6, 2], [7, 3], 3.).unwrap();
        trace(&mut map, item).unwrap();
        map.update().unwrap();
        assert!(!map.players[0].values.required("on").unwrap().truthy());
        let values = &map.players[2].values;
        assert_eq!(attributes(values).unwrap(), [0.85, 0.85, 1., 0.85]);
        assert_eq!(
            values.required("action_skill").unwrap().number().unwrap(),
            -1.
        );
        assert_eq!(
            values
                .required("action_skill_init")
                .unwrap()
                .number()
                .unwrap(),
            0.
        );
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn fullback_national_pressing_combines_enhanced_and_passive_skill_damping() {
        let mut map = map();
        let values = &mut map.players[0].values;
        values.put("class", Value::Text("rd".into())).unwrap();
        values
            .member_mut("nation_skill")
            .unwrap()
            .put("pressing", Value::Number(1.))
            .unwrap();
        let at = [2, 6];
        assert!(crate::match_attributes::class_zone("rd", 0, at));
        let item = candidate(&map, 0, at, [3, 5], 3.).unwrap();
        // Native skill_roll2_chance: round(10*100/100+2)=12.
        assert_eq!(item.damp, 6. + 3. + 6.);
        assert!(item.enhanced);
    }
    #[test]
    fn two_direct_pressers_use_native_reverse_combination_order_without_rng() {
        let map = map();
        let mut rng = Generator::from_native_seed(8);
        let before = serde_json::to_value(&rng).unwrap();
        let out = join(&map, &[0, 1], [7, 3], 0., 3., &local(), false, &mut rng).unwrap();
        assert_eq!(out.plans.len(), 1);
        let p = &out.plans[0];
        assert!(matches!(p[0],Item::Pressing(c) if c.p0==[6,4]));
        assert!(matches!(p[1],Item::Pressing(c) if c.p0==[6,2]));
        assert!(out.raw.is_empty());
        assert_eq!(serde_json::to_value(&rng).unwrap(), before);
    }
}
