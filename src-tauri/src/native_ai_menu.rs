//! Native movement lists and merge.filter_action gating, in installed order.
//! This complete movement host can drive reach.find; pass/kick/capture finders
//! still have their own generators and filters. No action family is omitted.
use crate::{
    format::Result, native_ai_evade as evade, native_ai_map::Map, native_ai_movement as movement,
    native_ai_movement_extra as extra, native_ai_plan::Item, native_ai_reach as reach,
    native_ai_skill::LocalContext,
};
pub struct MovementHost {
    pub enable_skill: bool,
    pub age: f32,
    pub local: Option<LocalContext>,
}
impl reach::Host<Item> for MovementHost {
    fn enumerate(
        &mut self,
        map: &Map,
        actor: usize,
        ball: bool,
        fast: bool,
        depth: usize,
    ) -> Result<Vec<reach::Command<Item>>> {
        let man = map
            .players
            .get(actor)
            .ok_or("Missing native movement-menu actor")?;
        if man.field_id / 100 != map.own_team as u32 || !self.age.is_finite() {
            return Err("Invalid native movement-menu context".into());
        }
        let mut result = vec![];
        let wrap = |destination, chance, payload| reach::Command {
            destination,
            chance,
            bonus: 0.,
            payload,
            receiver: None,
        };
        if !ball || !fast {
            for c in movement::enumerate_basic(
                map,
                actor,
                if ball {
                    movement::BasicAction::CarryBall
                } else {
                    movement::BasicAction::Move
                },
                depth,
            )? {
                result.push(wrap(c.movement.p1, c.chance, Item::Movement(c)));
            }
            for c in extra::enumerate_bonus(map, actor, ball, depth)? {
                result.push(wrap(c.movement.p1, c.chance, Item::SpecialMove(c)));
            }
        }
        if !ball {
            return Ok(result);
        }
        for (action, skill) in [
            (evade::Action::Feint, Some("atr")),
            (evade::Action::Dribble, None),
            (evade::Action::Winger, None),
            (evade::Action::KickForward, Some("kfw")),
        ] {
            if fast && action == evade::Action::Dribble {
                continue;
            }
            if let Some(key) = skill {
                // Native merge.filter_action checks learned skill and global
                // enablement before its action-specific reject callback.
                if !self.enable_skill
                    || man.values.required("skill")?.required(key)?.number()? == 0.
                {
                    continue;
                }
                if self.local.is_none() {
                    return Err("Native movement-menu skills require captured local context".into());
                }
            }
            for c in evade::enumerate(map, actor, action, depth, self.age, self.local.as_ref())? {
                result.push(reach::Command {
                    destination: c.p1,
                    chance: c.chance,
                    bonus: c.bonus,
                    payload: Item::Evade(c),
                    receiver: None,
                });
            }
        }
        Ok(result)
    }
}

/// Installed pass_list plus pass_forward, with the separate movement menu used
/// by reach.find_pass. The designated thrower is native base.bk, not inferred
/// from whichever teammate receives a projected pass.
pub struct PassHost {
    pub movement: MovementHost,
    pub flight: crate::native_ai_flight::Context,
    pub thrower: Option<usize>,
    pub wall: Option<[i32; 2]>,
}
impl reach::Host<Item> for PassHost {
    fn enumerate(
        &mut self,
        map: &Map,
        actor: usize,
        ball: bool,
        fast: bool,
        depth: usize,
    ) -> Result<Vec<reach::Command<Item>>> {
        self.movement.enumerate(map, actor, ball, fast, depth)
    }
}
impl reach::PassHost<Item> for PassHost {
    fn passes(
        &mut self,
        map: &Map,
        source: usize,
        depth: usize,
        c: reach::PassContext,
    ) -> Result<Vec<reach::Command<Item>>> {
        use crate::{native_ai_map::position, native_ai_pass_extra as passes};
        let m = map
            .players
            .get(source)
            .ok_or("Missing native pass-menu source")?;
        if m.field_id / 100 != map.own_team as u32 {
            return Err("Invalid native pass-menu side".into());
        }
        let first = c.first_move && depth == 0;
        let out = c.out_kick && depth == 0;
        let corner = c.corner_kick && depth == 0;
        let direction = if map.own_team == 0 { 1 } else { -1 };
        let eligible = |receiver: usize, check_row: bool| -> Result<bool> {
            let dst = &map.players[receiver];
            let p = position(&dst.values)?;
            Ok(receiver != source
                && dst.field_id / 100 == map.own_team as u32
                && c.restricted_receiver.is_none_or(|r| r == receiver)
                && (!check_row || (0..7).contains(&p[1]))
                && c.maximum.is_none_or(|max| (p[0] - max[0]) * direction <= 0))
        };
        let enabled = |key: &str| -> Result<bool> {
            Ok(self.movement.enable_skill
                && m.values.required("skill")?.required(key)?.number()? != 0.)
        };
        let flight = self.flight.clone();
        // base.team.corner_kick is a native global, not the depth-filtered
        // corner flag above. Keep it for joins on the projected second layer.
        let mut result = vec![];
        for action in 0..4 {
            if out != (action == 1) || first && matches!(action, 1 | 2) {
                continue;
            }
            if action == 2 && !enabled("fps")? {
                continue;
            }
            if action == 2 && self.movement.local.is_none() {
                return Err("Native pass-menu skills require captured local context".into());
            }
            for receiver in 0..map.players.len() {
                if !eligible(receiver, true)? {
                    continue;
                }
                let p = position(&map.players[receiver].values)?;
                let candidate = match action {
                    0 => crate::native_ai_flight::join_pass(map, source, p, &flight)?
                        .map(|p| (p.chance, 0., Item::Pass(p))),
                    1 => passes::join_throw(
                        map,
                        source,
                        self.thrower
                            .ok_or("Native throw-in menu requires designated thrower")?,
                        p,
                    )?
                    .map(|p| (p.chance, 0., Item::AerialPass(p))),
                    2 => crate::native_ai_long_pass::join(
                        map,
                        source,
                        p,
                        self.movement.age,
                        &flight,
                        self.movement.local.as_ref(),
                    )?
                    .map(|p| (p.chance, p.bonus, Item::LongPass(p))),
                    _ => passes::join_lofted(map, source, p, &flight)?
                        .map(|p| (p.chance, 0., Item::AerialPass(p))),
                };
                if let Some((chance, bonus, payload)) = candidate {
                    result.push(reach::Command {
                        destination: p,
                        chance,
                        bonus,
                        payload,
                        receiver: Some(receiver),
                    });
                }
            }
        }
        if !first && !out && !corner && enabled("pfw")? {
            if self.movement.local.is_none() {
                return Err("Native pass-menu skills require captured local context".into());
            }
            for receiver in 0..map.players.len() {
                if !eligible(receiver, false)? {
                    continue;
                }
                let p2 = position(&map.players[receiver].values)?;
                let param = crate::native_ai_skill::parameters("pfw")?;
                let p0 = position(&map.players[source].values)?;
                if (p0[0] - p2[0]).abs().max((p0[1] - p2[1]).abs())
                    > param["range"].as_f64().unwrap() as i32
                {
                    continue;
                }
                let offset = param["offset"].as_f64().unwrap() as i32;
                // Native offset loop scans x then y around the receiver.
                for dx in -offset..=offset {
                    for dy in -offset..=offset {
                        let p = [p2[0] + dx, p2[1] + dy];
                        if !crate::play_calculator::playable_point(p) {
                            continue;
                        }
                        if let Some(candidate) = passes::join_forward(
                            map,
                            source,
                            p,
                            p2,
                            self.wall,
                            self.movement.age,
                            &flight,
                            self.movement.local.as_ref(),
                        )? {
                            result.push(reach::Command {
                                destination: p,
                                chance: candidate.chance,
                                bonus: candidate.bonus,
                                payload: Item::ForwardPass(candidate),
                                receiver: Some(receiver),
                            });
                        }
                    }
                }
            }
        }
        Ok(result)
    }
    fn project(
        &mut self,
        map: &mut Map,
        _source: usize,
        command: &reach::Command<Item>,
    ) -> Result<()> {
        use crate::native_ai_map::{position, Move};
        let (p0, p1) = match command.payload {
            Item::Pass(_) | Item::LongPass(_) | Item::AerialPass(_) => return Ok(()),
            Item::ForwardPass(c) => {
                let actor = map.at(c.p2).ok_or("Missing native reach layoff receiver")?;
                map.queue(Move::new(
                    actor,
                    position(&map.players[actor].values)?,
                    c.p1,
                    true,
                ))?;
                return Ok(());
            }
            Item::Movement(c) => (c.movement.p0, c.movement.p1),
            Item::SpecialMove(c) => (c.movement.p0, c.movement.p1),
            Item::Evade(c) => (c.p0, c.p1),
            _ => return Err("Non-reach action in native pass projection".into()),
        };
        let actor = map
            .at(p0)
            .ok_or("Missing native pass-reach movement actor")?;
        let other = map.at(p1);
        map.queue(Move::new(actor, p0, p1, true))?;
        if let Some(other) = other {
            map.queue(Move::new(other, p1, p0, false))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{draw_forecast::Generator, native_ai_movement_extra::tests::man, native_ai_rank};
    use reach::Host;
    use reach::PassHost as _;
    fn host() -> MovementHost {
        MovementHost {
            enable_skill: true,
            age: 0.,
            local: Some(LocalContext {
                genius_factor: 3.,
                ball: [Some(0), None],
                pressing: Default::default(),
                wall: [None, None],
            }),
        }
    }
    fn map() -> Map {
        let mut map = Map::new(vec![man(0, 0, [4, 0], "lm"), man(1, 0, [5, 0], "cm")], 0).unwrap();
        for key in ["atr", "kfw"] {
            map.players[0]
                .values
                .member_mut("skill")
                .unwrap()
                .put(key, crate::roster::Value::Number(2.))
                .unwrap();
        }
        map
    }
    fn identity(c: &reach::Command<Item>) -> String {
        crate::native_ai_plan::ranking_step(c.payload).action
    }
    #[test]
    fn full_carry_menu_preserves_installed_action_order_and_skill_bonus_points() {
        let map = map();
        let list = host().enumerate(&map, 0, true, false, 0).unwrap();
        let order = [
            "action_move.move_ball",
            "action_move.bonus_move_ball",
            "action_evade.avoid_trick",
            "action_evade.evade",
            "action_evade.evade2",
            "action_evade.kick_forward",
        ];
        let positions: Vec<_> = list
            .iter()
            .map(|c| order.iter().position(|key| *key == identity(c)).unwrap())
            .collect();
        assert!(positions.windows(2).all(|a| a[0] <= a[1]));
        assert!(positions.contains(&0));
        assert!(positions.contains(&1));
        assert!(positions.contains(&2));
        assert!(positions.contains(&3));
        assert!(positions.contains(&5));
        for c in &list {
            assert_eq!(
                c.bonus,
                if matches!(
                    identity(c).as_str(),
                    "action_evade.avoid_trick"
                        | "action_evade.kick_forward"
                        | "action_evade.evade2"
                ) {
                    1.
                } else {
                    0.
                }
            );
        }
    }
    #[test]
    fn fast_list_omits_normal_bonus_and_dribble_but_keeps_free_winger_and_skills() {
        let mut map =
            Map::new(vec![man(0, 0, [10, 6], "rf"), man(1, 0, [10, 5], "cm")], 0).unwrap();
        map.players[0]
            .values
            .member_mut("skill")
            .unwrap()
            .put("atr", crate::roster::Value::Number(1.))
            .unwrap();
        let list = host().enumerate(&map, 0, true, true, 0).unwrap();
        assert_eq!(
            list.iter().map(identity).collect::<Vec<_>>(),
            ["action_evade.avoid_trick", "action_evade.evade2"]
        );
        let mut disabled = host();
        disabled.enable_skill = false;
        let list = disabled.enumerate(&map, 0, true, true, 0).unwrap();
        assert_eq!(
            list.iter().map(identity).collect::<Vec<_>>(),
            ["action_evade.evade2"]
        );
        let mut unavailable = host();
        unavailable.local = None;
        assert!(unavailable
            .enumerate(&map, 0, true, true, 0)
            .err()
            .unwrap()
            .contains("local context"));
    }
    #[test]
    fn off_ball_menu_has_only_normal_then_bonus_move_and_no_skill_dependency() {
        let map = map();
        let mut h = host();
        h.local = None;
        let list = h.enumerate(&map, 0, false, false, 0).unwrap();
        let identities: Vec<_> = list.iter().map(identity).collect();
        assert!(identities
            .iter()
            .all(|s| matches!(s.as_str(), "action_move.move" | "action_move.bonus_move")));
        let bonus = identities
            .iter()
            .position(|s| s == "action_move.bonus_move")
            .unwrap();
        assert!(identities[..bonus].iter().all(|s| s == "action_move.move"));
        assert!(identities[bonus..]
            .iter()
            .all(|s| s == "action_move.bonus_move"));
    }
    #[test]
    fn concrete_reach_consumes_one_private_word_per_menu_entry_and_preserves_map() {
        let map = map();
        let before = serde_json::to_value(&map).unwrap();
        let commands = host().enumerate(&map, 0, true, false, 0).unwrap();
        let mut rng = Generator::from_native_seed(71);
        let mut expected = rng.clone();
        let mut words = vec![];
        for _ in &commands {
            expected.float(1. / 8., &mut words);
        }
        let reached = reach::find(&map, 0, true, 1, 3., &mut rng, &mut host()).unwrap();
        assert_eq!(reached.raw, words);
        assert_eq!(
            serde_json::to_value(&rng).unwrap(),
            serde_json::to_value(&expected).unwrap()
        );
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        assert!(reached
            .plans
            .iter()
            .flatten()
            .filter_map(Option::as_ref)
            .any(|p| p
                .commands
                .iter()
                .any(|c| matches!(c.payload, Item::Evade(_)))));
        // Rank the real generated paths without consuming the private RNG.
        let plans: Vec<_> = reached
            .plans
            .iter()
            .flatten()
            .filter_map(Option::as_ref)
            .filter(|p| !p.commands.is_empty())
            .map(|p| p.commands.iter().map(|c| c.payload).collect())
            .collect();
        let mut board = map.clone();
        let out = crate::native_ai_plan::rank(
            &mut board,
            &plans,
            &crate::native_ai_movement_extra::tests::context([4, 0]),
            native_ai_rank::Context {
                category: crate::native_ai_values::Category::Isolate,
                turn_left: 5.,
                own_goal: [0, 3],
                restart: Default::default(),
            },
        )
        .unwrap();
        assert_eq!(out.len(), plans.len());
        assert!(out.windows(2).all(|a| a[0].value >= a[1].value));
        assert_eq!(serde_json::to_value(&board).unwrap(), before);
    }
    fn passing() -> (Map, PassHost) {
        let mut map = Map::new(vec![man(0, 0, [3, 3], "cm"), man(0, 1, [6, 3], "cm")], 0).unwrap();
        for key in ["fps", "pfw"] {
            map.players[0]
                .values
                .member_mut("skill")
                .unwrap()
                .put(key, crate::roster::Value::Number(1.))
                .unwrap();
        }
        (
            map,
            PassHost {
                movement: host(),
                flight: Default::default(),
                thrower: None,
                wall: None,
            },
        )
    }
    #[test]
    fn pass_menu_preserves_global_order_and_layoff_x_then_y_offsets() {
        let (map, mut host) = passing();
        let menu = host.passes(&map, 0, 0, Default::default()).unwrap();
        let ids: Vec<_> = menu.iter().map(identity).collect();
        assert_eq!(&ids[..2], ["action_pass.pass", "action_pass.lofted_pass"]);
        assert!(ids[2..].iter().all(|s| s == "action_pass.pass_forward"));
        assert_eq!(
            menu[2..].iter().map(|c| c.destination).collect::<Vec<_>>(),
            [
                [5, 2],
                [5, 3],
                [5, 4],
                [6, 2],
                [6, 4],
                [7, 2],
                [7, 3],
                [7, 4]
            ]
        );
        let clipped = reach::PassContext {
            maximum: Some([5, 3]),
            ..Default::default()
        };
        assert!(host.passes(&map, 0, 0, clipped).unwrap().is_empty());
        let excluded = reach::PassContext {
            restricted_receiver: Some(0),
            ..Default::default()
        };
        assert!(host.passes(&map, 0, 0, excluded).unwrap().is_empty());
    }
    #[test]
    fn kickoff_corner_and_disabled_skills_filter_before_joining() {
        let (map, mut host) = passing();
        let kickoff = reach::PassContext {
            first_move: true,
            ..Default::default()
        };
        assert_eq!(
            host.passes(&map, 0, 0, kickoff)
                .unwrap()
                .iter()
                .map(identity)
                .collect::<Vec<_>>(),
            ["action_pass.pass", "action_pass.lofted_pass"]
        );
        assert!(host
            .passes(&map, 0, 1, kickoff)
            .unwrap()
            .iter()
            .any(|c| matches!(c.payload, Item::ForwardPass(_))));
        let mut longer = map.players.clone();
        longer[0]
            .values
            .put("p", crate::roster::Value::Vector(vec![2., 3.]))
            .unwrap();
        let longer = Map::new(longer, 0).unwrap();
        assert_eq!(
            host.passes(&longer, 0, 1, kickoff)
                .unwrap()
                .iter()
                .map(identity)
                .collect::<Vec<_>>(),
            ["action_pass.far_pass", "action_pass.lofted_pass"]
        );
        assert_eq!(
            host.passes(&longer, 0, 0, kickoff)
                .unwrap()
                .iter()
                .map(identity)
                .collect::<Vec<_>>(),
            ["action_pass.lofted_pass"]
        );
        let corner = reach::PassContext {
            corner_kick: true,
            ..Default::default()
        };
        host.flight.corner_kick = true;
        assert_eq!(
            host.passes(&map, 0, 0, corner)
                .unwrap()
                .iter()
                .map(identity)
                .collect::<Vec<_>>(),
            ["action_pass.pass", "action_pass.lofted_pass"]
        );
        host.flight.corner_kick = false;
        host.movement.enable_skill = false;
        assert_eq!(
            host.passes(&map, 0, 0, Default::default())
                .unwrap()
                .iter()
                .map(identity)
                .collect::<Vec<_>>(),
            ["action_pass.pass", "action_pass.lofted_pass"]
        );
    }
    #[test]
    fn throw_menu_requires_designated_thrower_and_consumes_no_rng_on_missing_context() {
        let mut map = Map::new(vec![man(0, 0, [4, -1], "cm"), man(0, 1, [4, 1], "cm")], 0).unwrap();
        map.players[0]
            .values
            .member_mut("talent")
            .unwrap()
            .put("throw_in", crate::roster::Value::Number(1.))
            .unwrap();
        let (_, mut host) = passing();
        let search = reach::PassSearch {
            source: 0,
            receiver: 1,
            depth: 1,
            route_depth: 0,
            points: 3.,
            first_move: false,
            out_kick: true,
            corner_kick: false,
            maximum: None,
            force_move: false,
        };
        let mut rng = Generator::from_native_seed(88);
        let before = serde_json::to_value(&rng).unwrap();
        assert!(reach::find_pass(&map, search, &mut rng, &mut host)
            .err()
            .unwrap()
            .contains("designated thrower"));
        assert_eq!(serde_json::to_value(&rng).unwrap(), before);
        host.thrower = Some(0);
        let out = reach::find_pass(&map, search, &mut rng, &mut host).unwrap();
        let path = out.plans[4][1].as_ref().unwrap();
        assert_eq!(path.commands.len(), 1);
        assert!(matches!(path.commands[0].payload,Item::AerialPass(c) if c.thrower==Some(0)));
        assert_eq!(out.raw.len(), 1);
    }
    #[test]
    fn concrete_pass_reach_projects_receiver_then_extends_carry_and_ranks_the_real_sequence() {
        let (map, mut host) = passing();
        let before = serde_json::to_value(&map).unwrap();
        let search = reach::PassSearch {
            source: 0,
            receiver: 1,
            depth: 2,
            route_depth: 0,
            points: 3.,
            first_move: true,
            out_kick: false,
            corner_kick: false,
            maximum: None,
            force_move: false,
        };
        let mut rng = Generator::from_native_seed(88);
        let mut again = rng.clone();
        let out = reach::find_pass(&map, search, &mut rng, &mut host).unwrap();
        let same = reach::find_pass(&map, search, &mut again, &mut host).unwrap();
        assert_eq!(out.raw, same.raw);
        assert_eq!(out.values, same.values);
        let path = out.plans[7][3].as_ref().unwrap();
        assert_eq!(path.commands.len(), 2);
        assert!(matches!(path.commands[0].payload, Item::Pass(_)));
        assert!(matches!(path.commands[1].payload,Item::Movement(c) if c.movement.p0==[6,3]));
        let commands = path.commands.iter().map(|c| c.payload).collect();
        let ranked = crate::native_ai_plan::rank(
            &mut map.clone(),
            &[commands],
            &crate::native_ai_movement_extra::tests::context([3, 3]),
            native_ai_rank::Context {
                category: crate::native_ai_values::Category::Isolate,
                turn_left: 5.,
                own_goal: [0, 3],
                restart: Default::default(),
            },
        )
        .unwrap();
        assert!(ranked[0].value > 0.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        assert_eq!(
            serde_json::to_value(&rng).unwrap(),
            serde_json::to_value(&again).unwrap()
        );
    }
    #[test]
    fn reach_projection_moves_layoff_receiver_but_ordinary_pass_moves_nobody() {
        let (mut map, mut host) = passing();
        let before = serde_json::to_value(&map).unwrap();
        let menu = host.passes(&map, 0, 0, Default::default()).unwrap();
        host.project(&mut map, 0, &menu[0]).unwrap();
        assert!(map.moves.is_empty());
        host.project(&mut map, 0, &menu[2]).unwrap();
        map.update().unwrap();
        assert_eq!(map.at([5, 2]), Some(1));
        assert_eq!(map.at([3, 3]), Some(0));
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
}
