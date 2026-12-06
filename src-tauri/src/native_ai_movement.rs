//! Installed ai/action_move.trace_move and reaction.trace_cd_capture.
//! These use native probability estimates and deferred map changes. Seeded
//! outcome replay is separate; the opponent does not see the human RNG oracle.
use crate::{
    format::Result,
    native_ai_map::{attributes, position, Map, Move},
    roster::Value,
};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BasicAction {
    Move,
    CarryBall,
}
#[derive(Clone, Copy)]
pub struct Candidate {
    pub movement: Movement,
    pub chance: f32,
    pub ball_position: Option<[i32; 2]>,
}
fn definitions() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/native-ai-movement.json"))
            .expect("installed AI movement definitions")
    })
}
fn definition(action: BasicAction) -> &'static serde_json::Value {
    &definitions()["actions"][match action {
        BasicAction::Move => "action_move",
        BasicAction::CarryBall => "action_move_ball",
    }]
}
/// action_move.basic_move_range. Native class and star must be retained:
/// MF at one star and FW below two stars have different movement ranges.
pub fn basic_range(map: &Map, player: usize, action: BasicAction) -> Result<i32> {
    let man = &map
        .players
        .get(player)
        .ok_or("Missing native AI movement player")?
        .values;
    let class = man
        .required("class")?
        .text()
        .ok_or("Invalid native AI movement class")?;
    let star = man.required("class_star")?.number()?;
    let key = match (class, star) {
        ("mf", v) if v > 1. => Some("mf"),
        ("mf", 1.) => Some("mf0"),
        ("fw", v) if v > 1. => Some("fw"),
        _ => None,
    };
    let value = key.map_or_else(
        || &definition(action)["range"],
        |key| {
            &definitions()["class_move"][key][if action == BasicAction::CarryBall {
                "mvball"
            } else {
                "move"
            }]
        },
    );
    Ok(value.as_f64().expect("native basic movement range") as i32)
}
fn pressing_target(values: &Value) -> Result<bool> {
    let rows = match values.required("patch")? {
        Value::Object(v) | Value::Table(v) => v,
        _ => return Err("Invalid native AI movement patches".into()),
    };
    Ok(rows
        .iter()
        .any(|(_, row)| row.member("id").and_then(Value::text) == Some("pressing_target")))
}
fn path_clear(map: &Map, p0: [i32; 2], p1: [i32; 2], check: bool) -> bool {
    !check
        || crate::movement::trace(p0, p1)
            .into_iter()
            .all(|p| map.at(p).is_none())
}
fn candidate(p0: [i32; 2], p1: [i32; 2], action: BasicAction, chance: f32) -> Candidate {
    let carries_ball = action == BasicAction::CarryBall;
    Candidate {
        movement: Movement {
            p0,
            p1,
            carries_ball,
            checks_path: definition(action)["checks_path"].as_bool().unwrap(),
        },
        chance,
        ball_position: carries_ball.then_some(p1),
    }
}
/// ai/action_move.denum_move and denum_move_ball, in native x-then-y order.
/// Bonus routes and move_ball_kick have separate native generators and must be
/// added separately by reach.expand; this menu is not a complete policy.
pub fn enumerate_basic(
    map: &Map,
    player: usize,
    action: BasicAction,
    depth: usize,
) -> Result<Vec<Candidate>> {
    let man = map
        .players
        .get(player)
        .ok_or("Missing native AI movement player")?;
    let ball = action == BasicAction::CarryBall;
    if ball && depth == 0 && pressing_target(&man.values)? {
        return Ok(vec![]);
    }
    let p = position(&man.values)?;
    let range = basic_range(map, player, action)?;
    let mut list = vec![];
    let keeper = man.values.required("role")?.text() == Some("gk");
    let goal = [if man.field_id / 100 == 0 { 0 } else { 11 }, 3];
    if keeper && p != goal && (p[0] - goal[0]).abs().max((p[1] - goal[1]).abs()) <= range {
        // The installed enumerator inserts this first without occupancy or CD
        // checks. trace_move rejects it later if the goal is occupied.
        list.push(candidate(p, goal, action, 1.));
    }
    if ball
        && keeper
        && (p == goal || p[0] == if goal[0] == 0 { 1 } else { 10 } && (2..=4).contains(&p[1]))
    {
        return Ok(list);
    }
    for x in (p[0] - range).max(1)..=(p[0] + range).min(10) {
        for y in (p[1] - range).max(0)..=(p[1] + range).min(6) {
            let p1 = [x, y];
            if p1 == p
                || map.at(p1).is_some()
                || !path_clear(
                    map,
                    p,
                    p1,
                    definition(action)["checks_path"].as_bool().unwrap(),
                )
            {
                continue;
            }
            let chance = if ball {
                cd_capture_chance(map, player, p1, &[])?
            } else {
                1.
            };
            list.push(candidate(p, p1, action, chance));
        }
    }
    Ok(list)
}
/// join_move and join_move_ball. Unlike enumeration this leaves chance=1 and
/// does not attach a CD estimate until the plan's trace_move callback runs.
pub fn join_basic(
    map: &Map,
    player: usize,
    action: BasicAction,
    p1: [i32; 2],
) -> Result<Option<Candidate>> {
    if !(0..12).contains(&p1[0]) || !(0..7).contains(&p1[1]) {
        return Err("Invalid native AI join destination".into());
    }
    let man = map
        .players
        .get(player)
        .ok_or("Missing native AI movement player")?;
    if action == BasicAction::CarryBall && pressing_target(&man.values)? {
        return Ok(None);
    }
    let p = position(&man.values)?;
    let range = basic_range(map, player, action)?;
    if (p[0] - p1[0]).abs().max((p[1] - p1[1]).abs()) > range
        || map.at(p1).is_some()
        || !path_clear(
            map,
            p,
            p1,
            definition(action)["checks_path"].as_bool().unwrap(),
        )
    {
        return Ok(None);
    }
    Ok(Some(candidate(p, p1, action, 1.)))
}

#[derive(Clone, Copy)]
pub struct Movement {
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub carries_ball: bool,
    /// item.item.param.trace: ordinary moves check intervening occupancy;
    /// action definitions that omit this flag skip that check.
    pub checks_path: bool,
}
/// Compute the native estimator, preserving opponent list order. A CD remains
/// in the projected board and is not disabled by probability tracing.
pub fn cd_capture_chance(
    map: &Map,
    target: usize,
    p: [i32; 2],
    remove: &[[i32; 2]],
) -> Result<f32> {
    cd_capture_chance_with_damp(map, target, p, remove, 1.)
}
/// Native optional damp_cd, used by winger break-ins. Basic FW's specialist
/// override still replaces this supplied factor, rather than multiplying it.
pub fn cd_capture_chance_with_damp(
    map: &Map,
    target: usize,
    p: [i32; 2],
    remove: &[[i32; 2]],
    damp_cd: f32,
) -> Result<f32> {
    if !damp_cd.is_finite() || damp_cd < 0. {
        return Err("Invalid native CD damping factor".into());
    }
    let target = map
        .players
        .get(target)
        .ok_or("Missing native AI movement target")?;
    if !(1..11).contains(&p[0]) || !(0..7).contains(&p[1]) {
        return Ok(1.);
    }
    let control = attributes(&target.values)?[3];
    let damp = if target.values.required("class")?.text() == Some("fw")
        && target.values.required("class_star")?.number()? >= 2.
    {
        crate::match_attributes::forward_cd_factor()
    } else {
        damp_cd
    };
    let v0 = crate::native_math::round(control * 100.);
    let mut chance = 1.;
    for man in &map.players {
        if man.field_id / 100 == target.field_id / 100
            || !man.values.required("on")?.truthy()
            || man.values.required("class")?.text() != Some("cd")
        {
            continue;
        }
        let at = position(&man.values)?;
        if remove.contains(&at)
            || !crate::match_attributes::class_zone("cd", (man.field_id / 100) as u8, at)
            || (at[0] - p[0]).abs() > 1
            || (at[1] - p[1]).abs() > 1
        {
            continue;
        }
        let v1 = crate::native_math::round((attributes(&man.values)?[2] * damp) * 100.);
        let ratio = v0 / (v0 + v1);
        if !ratio.is_finite() {
            return Err("Undefined native AI CD capture chance".into());
        }
        chance *= ratio;
    }
    Ok(chance)
}

/// Returns -1 for a native trace rejection. A missing or malformed native field
/// is an error, not a legal rejection. `initial_ball` is base.ball_pos, which
/// stays distinct from trace_plan's evolving local ball_pos.
pub fn trace_move(map: &mut Map, movement: Movement, initial_ball: [i32; 2]) -> Result<f32> {
    if ![movement.p0, movement.p1]
        .iter()
        .all(|p| (0..12).contains(&p[0]) && (0..7).contains(&p[1]))
    {
        return Err("Invalid native AI movement trace coordinates".into());
    }
    let Some(player) = map.at(movement.p0) else {
        return Ok(-1.);
    };
    if map.at(movement.p1).is_some() {
        return Ok(-1.);
    }
    if map.players[player].values.required("reject_ball")?.truthy()
        && !movement.carries_ball
        && movement.p1 == initial_ball
    {
        return Ok(-1.);
    }
    if movement.checks_path
        && crate::movement::trace(movement.p0, movement.p1)
            .into_iter()
            .any(|p| map.at(p).is_some())
    {
        return Ok(-1.);
    }
    // Native appends the move BEFORE tracing CD capture, but does not apply it.
    // In particular, strong-flank attribute changes take effect at the next
    // update_map_param, not while evaluating this immediate interception.
    map.queue(Move::new(player, movement.p0, movement.p1, true))?;
    if movement.carries_ball {
        cd_capture_chance(map, player, movement.p1, &[])
    } else {
        Ok(1.)
    }
}

/// Execute the shared native plan tracer with concrete ordinary-movement map
/// callbacks. This supports movement-only reach branches while other native
/// action families are ported. It never substitutes for a complete finder.
/// The map retains applied/pending projections, just like native trace_plan;
/// callers use revert(None) before evaluating another branch.
pub fn trace_basic_plan(
    map: &mut Map,
    plan: &[Candidate],
    points: f32,
    initial_ball: [i32; 2],
) -> Result<crate::native_ai_trace::Outcome> {
    struct Host<'a> {
        map: &'a mut Map,
        plan: &'a [Candidate],
        initial_ball: [i32; 2],
        sweeper: Option<usize>,
    }
    impl crate::native_ai_trace::Host for Host<'_> {
        fn reset(&mut self) -> Result<()> {
            self.map.revert(None)?;
            self.sweeper = self.map.opposing_sweeper()?;
            Ok(())
        }
        fn advance_map(&mut self, ball: [f32; 2]) -> Result<()> {
            self.map.update()?;
            if let Some(sw) = self.sweeper {
                self.map.trace_sweeper(sw, ball.map(|v| v as i32))?;
                self.map.update()?;
            }
            Ok(())
        }
        fn select(&mut self, _: usize) -> Result<()> {
            Err("Select callback is unavailable in an ordinary movement plan".into())
        }
        fn trace(
            &mut self,
            index: usize,
            _: f32,
            command: &mut crate::native_ai_trace::Command,
        ) -> Result<()> {
            command.chance = trace_move(self.map, self.plan[index].movement, self.initial_ball)?;
            Ok(())
        }
        fn trace_error(&self) -> bool {
            false
        }
    }
    let mut commands: Vec<_> = plan
        .iter()
        .map(|c| crate::native_ai_trace::Command {
            kind: crate::native_ai_trace::Kind::Move,
            id: if c.movement.carries_ball {
                "action_move_ball"
            } else {
                "action_move"
            }
            .into(),
            chance: c.chance,
            ball_position: c.ball_position.map(|p| p.map(|v| v as f32)),
            ..Default::default()
        })
        .collect();
    crate::native_ai_trace::trace_plan(
        &mut commands,
        crate::native_ai_trace::Context {
            points,
            ball_position: initial_ball.map(|v| v as f32),
            capture_pressing: 0.,
        },
        &mut Host {
            map,
            plan,
            initial_ball,
            sweeper: None,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn man(
        team: u8,
        slot: usize,
        at: [i32; 2],
        class: &str,
        control: f32,
        attack: f32,
    ) -> crate::native_ai_map::Man {
        let mut values = crate::field_player::create(slot, team).unwrap();
        values
            .put("p", Value::Vector(at.map(|v| v as f32).to_vec()))
            .unwrap();
        values.put("class", Value::Text(class.into())).unwrap();
        for (key, value) in ["prec", "pass", "atak", "cont"]
            .into_iter()
            .zip([1., 1., attack, control])
        {
            values
                .member_mut("param")
                .unwrap()
                .put(key, Value::Number(value as f64))
                .unwrap();
        }
        crate::native_ai_map::Man {
            field_id: team as u32 * 100 + slot as u32 + 1,
            values: values.into(),
        }
    }
    #[test]
    fn move_trace_queues_without_consuming_availability_or_changing_the_board() {
        let mut map = Map::new(vec![man(0, 0, [5, 3], "cm", 1., 1.)], 0).unwrap();
        let before = map.players[0].values.clone();
        let movement = Movement {
            p0: [5, 3],
            p1: [7, 3],
            carries_ball: false,
            checks_path: true,
        };
        assert_eq!(trace_move(&mut map, movement, [9, 3]).unwrap(), 1.);
        assert_eq!(map.players[0].values, before);
        assert_eq!(map.at([5, 3]), Some(0));
        assert_eq!(map.at([7, 3]), None);
        map.update().unwrap();
        assert_eq!(map.at([7, 3]), Some(0));
        map.revert(None).unwrap();
        assert_eq!(map.players[0].values, before);
    }
    #[test]
    fn native_rejections_do_not_queue_moves_and_path_flag_matters() {
        let mut map = Map::new(
            vec![
                man(0, 0, [5, 3], "cm", 1., 1.),
                man(1, 0, [6, 3], "df", 1., 1.),
            ],
            0,
        )
        .unwrap();
        let movement = Movement {
            p0: [5, 3],
            p1: [7, 3],
            carries_ball: false,
            checks_path: true,
        };
        assert_eq!(trace_move(&mut map, movement, [9, 3]).unwrap(), -1.);
        assert!(map.moves.is_empty());
        assert_eq!(
            trace_move(
                &mut map,
                Movement {
                    checks_path: false,
                    ..movement
                },
                [9, 3]
            )
            .unwrap(),
            1.
        );
        map.revert(None).unwrap();
        assert_eq!(
            trace_move(
                &mut map,
                Movement {
                    p1: [6, 3],
                    ..movement
                },
                [9, 3]
            )
            .unwrap(),
            -1.
        );
        assert_eq!(
            trace_move(
                &mut map,
                Movement {
                    p0: [4, 3],
                    ..movement
                },
                [9, 3]
            )
            .unwrap(),
            -1.
        );
        map.players[0]
            .values
            .put("reject_ball", Value::Number(1.))
            .unwrap();
        assert_eq!(
            trace_move(
                &mut map,
                Movement {
                    checks_path: false,
                    ..movement
                },
                [7, 3]
            )
            .unwrap(),
            -1.
        );
        assert!(map.moves.is_empty());
    }
    #[test]
    fn carrying_move_uses_product_of_cd_contests_and_fw_damping_in_both_directions() {
        for team in 0..2 {
            let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
            let mut fw = man(team, 0, mirror([7, 3]), "fw", 1., 1.);
            fw.values.put("class_star", Value::Number(2.)).unwrap();
            let cd0 = man(1 - team, 0, mirror([9, 2]), "cd", 1., 2.);
            let cd1 = man(1 - team, 1, mirror([9, 4]), "cd", 1., 3.);
            let mut map = Map::new(vec![fw, cd0, cd1], team).unwrap();
            let p1 = mirror([8, 3]);
            let actual = trace_move(
                &mut map,
                Movement {
                    p0: mirror([7, 3]),
                    p1,
                    carries_ball: true,
                    checks_path: true,
                },
                mirror([7, 3]),
            )
            .unwrap();
            let expected = (100f32 / (100. + 140.)) * (100f32 / (100. + 210.));
            assert_eq!(actual.to_bits(), expected.to_bits());
            assert_eq!(
                cd_capture_chance(&map, 0, p1, &[mirror([9, 2])]).unwrap(),
                100f32 / (100. + 210.)
            );
            assert!(map.players[1].values.required("on").unwrap().truthy());
            assert!(map.players[2].values.required("on").unwrap().truthy());
        }
    }
    #[test]
    fn cd_estimator_excludes_unavailable_out_of_zone_and_goal_columns() {
        let mut cd = man(1, 0, [9, 2], "cd", 1., 2.);
        cd.values.put("on", Value::Number(0.)).unwrap();
        let mut map = Map::new(vec![man(0, 0, [7, 3], "cf", 1., 1.), cd], 0).unwrap();
        assert_eq!(cd_capture_chance(&map, 0, [8, 3], &[]).unwrap(), 1.);
        map.players[1].values.put("on", Value::Number(1.)).unwrap();
        assert_eq!(
            cd_capture_chance(&map, 0, [8, 3], &[]).unwrap(),
            100f32 / 300.
        );
        assert_eq!(cd_capture_chance(&map, 0, [0, 3], &[]).unwrap(), 1.);
        map.players[1]
            .values
            .put("p", Value::Vector(vec![7., 2.]))
            .unwrap();
        assert_eq!(cd_capture_chance(&map, 0, [8, 3], &[]).unwrap(), 1.);
    }
    #[test]
    fn basic_candidates_preserve_native_xy_order_and_class_star_ranges() {
        let mut map = Map::new(vec![man(0, 0, [5, 3], "mf", 1., 1.)], 0).unwrap();
        assert_eq!(basic_range(&map, 0, BasicAction::Move).unwrap(), 1);
        map.players[0]
            .values
            .put("class_star", Value::Number(1.))
            .unwrap();
        assert_eq!(basic_range(&map, 0, BasicAction::Move).unwrap(), 2);
        assert_eq!(basic_range(&map, 0, BasicAction::CarryBall).unwrap(), 1);
        let candidates = enumerate_basic(&map, 0, BasicAction::CarryBall, 0).unwrap();
        assert_eq!(
            candidates.iter().map(|c| c.movement.p1).collect::<Vec<_>>(),
            [
                [4, 2],
                [4, 3],
                [4, 4],
                [5, 2],
                [5, 4],
                [6, 2],
                [6, 3],
                [6, 4]
            ]
        );
        map.players[0]
            .values
            .put("class_star", Value::Number(2.))
            .unwrap();
        assert_eq!(basic_range(&map, 0, BasicAction::CarryBall).unwrap(), 2);
        assert_eq!(
            enumerate_basic(&map, 0, BasicAction::CarryBall, 0)
                .unwrap()
                .len(),
            24
        );
        map.players[0]
            .values
            .put("class", Value::Text("fw".into()))
            .unwrap();
        assert_eq!(basic_range(&map, 0, BasicAction::Move).unwrap(), 2);
        assert_eq!(basic_range(&map, 0, BasicAction::CarryBall).unwrap(), 1);
    }
    #[test]
    fn enumeration_keeps_move_jumps_but_filters_carry_paths_and_preserves_input() {
        let mut m = man(0, 0, [5, 3], "mf", 1., 1.);
        m.values.put("class_star", Value::Number(2.)).unwrap();
        let map = Map::new(vec![m, man(1, 0, [6, 3], "df", 1., 1.)], 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        assert!(enumerate_basic(&map, 0, BasicAction::Move, 0)
            .unwrap()
            .iter()
            .any(|c| c.movement.p1 == [7, 3]));
        assert!(!enumerate_basic(&map, 0, BasicAction::CarryBall, 0)
            .unwrap()
            .iter()
            .any(|c| c.movement.p1 == [7, 3]));
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn keeper_goal_candidate_precedes_occupancy_validation_and_protected_keeper_cannot_exit() {
        for team in 0..2 {
            let p = [if team == 0 { 1 } else { 10 }, 3];
            let goal = [if team == 0 { 0 } else { 11 }, 3];
            let mut gk = man(team, 0, p, "gk", 1., 1.);
            gk.values.put("role", Value::Text("gk".into())).unwrap();
            let mut map = Map::new(vec![gk, man(1 - team, 0, goal, "fw", 1., 1.)], team).unwrap();
            let candidates = enumerate_basic(&map, 0, BasicAction::CarryBall, 0).unwrap();
            assert_eq!(candidates.len(), 1);
            assert_eq!(candidates[0].movement.p1, goal);
            assert_eq!(
                trace_move(&mut map, candidates[0].movement, p).unwrap(),
                -1.
            );
            assert!(map.moves.is_empty());
        }
    }
    #[test]
    fn pressing_bans_initial_carry_enumeration_and_all_carry_joins() {
        let mut m = man(0, 0, [5, 3], "cm", 1., 1.);
        m.values
            .put(
                "patch",
                Value::Object(vec![(
                    String::new(),
                    Value::Object(vec![("id".into(), Value::Text("pressing_target".into()))]),
                )]),
            )
            .unwrap();
        let map = Map::new(vec![m], 0).unwrap();
        assert!(enumerate_basic(&map, 0, BasicAction::CarryBall, 0)
            .unwrap()
            .is_empty());
        assert_eq!(
            enumerate_basic(&map, 0, BasicAction::CarryBall, 1)
                .unwrap()
                .len(),
            8
        );
        assert!(join_basic(&map, 0, BasicAction::CarryBall, [6, 3])
            .unwrap()
            .is_none());
        assert!(join_basic(&map, 0, BasicAction::Move, [6, 3])
            .unwrap()
            .is_some());
    }
    #[test]
    fn joins_defer_interception_estimates_until_trace() {
        let mut map = Map::new(
            vec![
                man(0, 0, [7, 3], "cm", 1., 1.),
                man(1, 0, [9, 2], "cd", 1., 2.),
            ],
            0,
        )
        .unwrap();
        let enumerated = enumerate_basic(&map, 0, BasicAction::CarryBall, 0)
            .unwrap()
            .into_iter()
            .find(|c| c.movement.p1 == [8, 3])
            .unwrap();
        let joined = join_basic(&map, 0, BasicAction::CarryBall, [8, 3])
            .unwrap()
            .unwrap();
        assert_eq!(enumerated.chance, 100f32 / 300.);
        assert_eq!(joined.chance, 1.);
        assert_eq!(
            trace_move(&mut map, joined.movement, [7, 3]).unwrap(),
            enumerated.chance
        );
    }
    #[test]
    fn two_move_native_plan_applies_sweeper_between_callbacks_and_reverts_exactly() {
        let mut sw = man(1, 0, [10, 3], "sw", 1., 1.);
        sw.values.put("role", Value::Text("df".into())).unwrap();
        let mut map = Map::new(vec![man(0, 0, [7, 1], "cm", 1., 1.), sw], 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let plan = [
            candidate([7, 1], [8, 1], BasicAction::CarryBall, 1.),
            candidate([8, 1], [9, 1], BasicAction::CarryBall, 1.),
        ];
        let r = trace_basic_plan(&mut map, &plan, 2., [7, 1]).unwrap();
        assert!(!r.failed);
        assert_eq!(r.features.chance, 1.);
        assert_eq!(r.features.act, 0.);
        assert_eq!(map.at([8, 1]), Some(0), "last callback queues its movement");
        assert_eq!(
            map.at([10, 2]),
            Some(1),
            "native sweeper reacts between plan steps"
        );
        assert_eq!(map.moves.len(), 3);
        assert_eq!(map.applied, 2);
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
}
