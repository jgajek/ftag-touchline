//! Concrete native trace callbacks for ordinary movement, ground passes and
//! ordinary shots, long passes, cannons, captures and evasion, sharing one projected board and
//! native sweeper timing. Other action families remain dependencies of full
//! candidate generation.
use crate::{
    format::Result, native_ai_flight as flight, native_ai_map::Map, native_ai_movement as movement,
    native_ai_trace as trace,
};

#[derive(Clone, Copy)]
pub enum Item {
    CornerCover {at:[i32;2],target:[i32;2],chance:f32,extra:f32,defense:f32,existing_marks:u32},
    Select { player:u32, at:[i32;2], extra:f32, defense:f32 },
    Control {
        at: [i32; 2],
        project: bool,
    },
    Isolation {
        at: [i32; 2],
        value: f32,
        keeper: bool,
    },
    Crossing(crate::native_ai_crossing::Candidate),
    Pressing(crate::native_ai_pressing::Candidate),
    Trick(crate::native_ai_trick::Candidate),
    Movement(movement::Candidate),
    SpecialMove(crate::native_ai_movement_extra::Candidate),
    Pass(flight::Pass),
    AerialPass(crate::native_ai_pass_extra::Aerial),
    ForwardPass(crate::native_ai_pass_extra::Forward),
    Shot(flight::Shot),
    LongPass(crate::native_ai_long_pass::Candidate),
    Cannon(crate::native_ai_cannon::Candidate),
    CornerMaple(crate::native_ai_attack::Corner),
    Capture(crate::native_ai_capture::Candidate),
    Evade(crate::native_ai_evade::Candidate),
}
#[derive(Clone)]
pub struct Context {
    pub points: f32,
    pub initial_ball: [i32; 2],
    pub focal_player: usize,
    pub flight: flight::Context,
    pub skill: Option<crate::native_ai_skill::LocalContext>,
    pub capture: Option<crate::native_ai_capture::Context>,
}
/// Metadata from installed action globals for trace.sort. The action-object
/// identity is independent of command id aliases and of actor/target identity.
pub fn ranking_step(item: Item) -> crate::native_ai_rank::Step<Item> {
    use crate::native_ai_rank::{Kind, Restart, Step};
    let (action, destination, allows) = match item {
        Item::CornerCover{target,..}=>("ai_action.corner_cover_list.corner_cover".into(),target,Restart::default()),
        Item::Select{player,at,..}=>(format!("select.{player}.{}.{}",at[0],at[1]),at,Restart::default()),
        Item::Control { at, .. } => (
            "ai_action.isolate_list.control".into(),
            at,
            Restart::default(),
        ),
        Item::Isolation { at, .. } => ("isolate.item_isolate".into(), at, Restart::default()),
        Item::Crossing(c) => (
            "action_kick.crossing".into(),
            c.p1,
            Restart {
                corner: true,
                breach: true,
                out: false,
            },
        ),
        Item::Pressing(c) => (
            "ai_action.pressing_list.pressing".into(),
            c.p1,
            Restart::default(),
        ),
        Item::Trick(c) => ("ai_action.trick_move".into(), c.p1, Restart::default()),
        Item::CornerMaple(c) => (
            "action_kick.corner_maple".into(),
            c.p1,
            Restart {
                corner: true,
                ..Default::default()
            },
        ),
        Item::AerialPass(c) => (
            if c.thrower.is_some() {
                "action_pass.throw_in"
            } else {
                "action_pass.lofted_pass"
            }
            .into(),
            c.p1,
            Restart {
                corner: c.thrower.is_none(),
                breach: c.thrower.is_none(),
                out: c.thrower.is_some(),
            },
        ),
        Item::ForwardPass(c) => (
            "action_pass.pass_forward".into(),
            c.p1,
            Restart {
                breach: true,
                ..Default::default()
            },
        ),
        Item::SpecialMove(c) => (
            match c.action {
                crate::native_ai_movement_extra::Action::BonusMove => "action_move.bonus_move",
                crate::native_ai_movement_extra::Action::BonusCarry => {
                    "action_move.bonus_move_ball"
                }
                crate::native_ai_movement_extra::Action::CarryKick => "action_move.move_ball_kick",
            }
            .into(),
            c.movement.p1,
            Restart::default(),
        ),
        Item::Movement(c) => (
            if c.movement.carries_ball {
                "action_move.move_ball"
            } else {
                "action_move.move"
            }
            .into(),
            c.movement.p1,
            Restart::default(),
        ),
        Item::Pass(c) => (
            "action_pass.pass".into(),
            c.p1,
            Restart {
                corner: true,
                breach: true,
                out: false,
            },
        ),
        Item::LongPass(c) => (
            "action_pass.far_pass".into(),
            c.p1,
            Restart {
                corner: true,
                breach: true,
                out: false,
            },
        ),
        Item::Shot(c) => (
            if c.action == flight::Action::Precision {
                "action_kick.aim_kick"
            } else {
                "action_kick.strong_kick"
            }
            .into(),
            c.p1,
            Restart {
                breach: true,
                ..Default::default()
            },
        ),
        Item::Cannon(c) => (
            "action_kick.cannon_kick".into(),
            c.p1,
            Restart {
                breach: true,
                ..Default::default()
            },
        ),
        Item::Capture(c) => (
            format!("action_capture.{}", c.action.id()),
            c.origin.p1,
            Restart::default(),
        ),
        Item::Evade(c) => (
            format!(
                "action_evade.{}{}",
                c.action.id(),
                if c.action.is_kick() { "_kick" } else { "" }
            ),
            c.p1,
            Restart::default(),
        ),
    };
    Step {
        overrides:Default::default(),
        action,
        kind: if matches!(item, Item::Trick(_)) {
            Kind::TrickMove
        } else if let Item::Isolation { value, keeper, .. } = item {
            Kind::Isolate { value, keeper }
        } else {
            Kind::Ordinary
        },
        destination: Some(destination),
        allows,
        payload: if matches!(item, Item::Isolation { .. }) {
            None
        } else {
            Some(item)
        },
    }
}
/// Rank concrete native plans, preserving their source indices for subsequent
/// native noisy selection. Temporary projections are restored even on errors.
pub fn rank(
    map: &mut Map,
    plans: &[Vec<Item>],
    context: &Context,
    scoring: crate::native_ai_rank::Context,
) -> Result<Vec<crate::native_ai_rank::Ranked<Item>>> {
    let prepared: Vec<_> = plans.iter().map(|p|p.iter().copied().map(ranking_step).collect()).collect();
    rank_steps(map,&prepared,context,scoring)
}
pub fn rank_steps(
    map:&mut Map,
    plans:&[Vec<crate::native_ai_rank::Step<Item>>],
    context:&Context,
    scoring:crate::native_ai_rank::Context,
) -> Result<Vec<crate::native_ai_rank::Ranked<Item>>> {
    rank_with_rate(map,plans,context,scoring,&mut |_,c,f|crate::native_ai_values::evaluate(c.category,f,c.turn_left))
}
pub fn rank_with_rate(
    map:&mut Map,
    plans:&[Vec<crate::native_ai_rank::Step<Item>>],
    context:&Context,
    scoring:crate::native_ai_rank::Context,
    rate:&mut dyn FnMut(&mut Map,crate::native_ai_rank::Context,crate::native_ai_values::Features)->Result<f32>,
) -> Result<Vec<crate::native_ai_rank::Ranked<Item>>> {
    use crate::native_ai_rank::{self as ranking, Step};
    if scoring.own_goal != [if map.own_team == 0 { 0 } else { 11 }, 3] {
        return Err("Native AI ranking side does not match projected board".into());
    }
    struct Host<'a> {
        map: &'a mut Map,
        context: &'a Context,
        rate:&'a mut dyn FnMut(&mut Map,crate::native_ai_rank::Context,crate::native_ai_values::Features)->Result<f32>,
    }
    impl ranking::Host<Item> for Host<'_> {
        fn revert_map(&mut self) -> Result<()> {
            self.map.revert(None)
        }
        fn trace(&mut self, plan: &[Step<Item>]) -> Result<trace::Outcome> {
            let commands = plan
                .iter()
                .map(|s| {
                    s.payload
                        .ok_or_else(|| "Missing concrete native ranking command".to_string())
                })
                .collect::<Result<Vec<_>>>()?;
            let overrides=plan.iter().map(|s|s.overrides).collect::<Vec<_>>();
            evaluate_overrides(self.map, &commands, &overrides,self.context)
        }
        fn reset_age(&mut self) -> Result<()> {
            Ok(())
        } // evaluate owns a fresh trace age.
        fn trace_error(&self) -> bool {
            false
        }
        fn rate(&mut self,c:ranking::Context,f:crate::native_ai_values::Features)->Result<f32>{(self.rate)(self.map,c,f)}
    }
    let result = ranking::sort(plans, scoring, &mut Host { map, context,rate });
    map.revert(None)?;
    result
}
/// Installed command metadata shared by scoring and pass preparation.
pub fn command(item: &Item) -> trace::Command {
    match item {
        Item::CornerCover{chance,extra,defense,..}=>trace::Command{kind:trace::Kind::CornerCover,
            id:"corner_cover".into(),chance:*chance,extra:*extra,defense:*defense,..Default::default()},
        Item::Select{extra,defense,..}=>trace::Command{kind:trace::Kind::Select,id:"select".into(),bonus:1.,extra:*extra,defense:*defense,..Default::default()},
        Item::Control { project, .. } => trace::Command {
            id: "control".into(),
            project: *project,
            ..Default::default()
        },
        Item::Isolation { .. } => trace::Command {
            kind: trace::Kind::Isolate,
            id: "isolate".into(),
            ..Default::default()
        },
        Item::Crossing(c) => trace::Command {
            kind: trace::Kind::Kick,
            id: "crossing".into(),
            chance: c.chance,
            ..Default::default()
        },
        Item::Pressing(c) => trace::Command {
            kind: trace::Kind::Pressing,
            id: "pressing".into(),
            chance: 1.,
            bonus: c.bonus,
            free: c.free,
            extra: c.extra,
            ..Default::default()
        },
        Item::Trick(_) => trace::Command {
            kind: trace::Kind::Other,
            id: "trick_move".into(),
            chance: 1.,
            bonus: 1.,
            free: 1.,
            ..Default::default()
        },
        Item::CornerMaple(c) => trace::Command {
            kind: trace::Kind::Kick,
            id: "corner_maple".into(),
            chance: c.chance,
            bonus: c.bonus,
            ..Default::default()
        },
        Item::AerialPass(c) => trace::Command {
            kind: trace::Kind::Other,
            id: if c.thrower.is_some() {
                "throw_in"
            } else {
                "lofted_pass"
            }
            .into(),
            chance: c.chance,
            ball_position: Some(c.p1.map(|v| v as f32)),
            ..Default::default()
        },
        Item::ForwardPass(c) => trace::Command {
            kind: trace::Kind::Other,
            id: "pass_forward".into(),
            chance: c.chance,
            bonus: c.bonus,
            ball_position: Some(c.p1.map(|v| v as f32)),
            ..Default::default()
        },
        Item::SpecialMove(c) => trace::Command {
            kind: match c.action {
                crate::native_ai_movement_extra::Action::CarryKick => trace::Kind::Kick,
                crate::native_ai_movement_extra::Action::BonusMove => trace::Kind::Move,
                crate::native_ai_movement_extra::Action::BonusCarry => trace::Kind::Other,
            },
            id: if c.movement.carries_ball {
                "move_ball"
            } else {
                "move"
            }
            .into(),
            chance: c.chance,
            ball_position: (c.action == crate::native_ai_movement_extra::Action::BonusCarry)
                .then(|| c.movement.p1.map(|v| v as f32)),
            ..Default::default()
        },
        Item::Evade(c) => trace::Command {
            kind: if c.action.is_kick() {
                trace::Kind::Kick
            } else if c.action == crate::native_ai_evade::Action::Winger {
                trace::Kind::Move
            } else {
                trace::Kind::Other
            },
            id: c.action.id().into(),
            chance: c.chance,
            bonus: c.bonus,
            free: c.free,
            ball_position: (!c.action.is_kick()).then(|| c.p1.map(|v| v as f32)),
            ..Default::default()
        },
        Item::Capture(c) => trace::Command {
            kind: trace::Kind::Capture,
            id: c.action.id().into(),
            chance: c.chance,
            bonus: c.bonus,
            free: c.free,
            ..Default::default()
        },
        Item::Cannon(_) => trace::Command {
            kind: trace::Kind::Kick,
            id: "cannon_kick".into(),
            ..Default::default()
        },
        Item::LongPass(c) => trace::Command {
            kind: trace::Kind::Other,
            id: "far_pass".into(),
            chance: c.chance,
            bonus: c.bonus,
            ball_position: Some(c.p1.map(|v| v as f32)),
            ..Default::default()
        },
        Item::Movement(c) => trace::Command {
            kind: trace::Kind::Move,
            id: if c.movement.carries_ball {
                "move_ball"
            } else {
                "move"
            }
            .into(),
            chance: c.chance,
            ball_position: c.ball_position.map(|p| p.map(|v| v as f32)),
            ..Default::default()
        },
        Item::Pass(c) => trace::Command {
            kind: trace::Kind::Other,
            id: "pass".into(),
            chance: c.chance,
            ball_position: Some(c.p1.map(|v| v as f32)),
            ..Default::default()
        },
        Item::Shot(c) => trace::Command {
            kind: trace::Kind::Kick,
            id: if c.action == flight::Action::Precision {
                "aim_kick"
            } else {
                "strong_kick"
            }
            .into(),
            ..Default::default()
        },
    }
}

/// Direct installed item.trace callback. The caller controls map application,
/// age and sweeper timing; helper insertion must not use full trace_plan here.
pub fn trace_item(
    board: &mut Map,
    item: Item,
    settings: &Context,
    age: f32,
    command: &mut trace::Command,
) -> Result<()> {
    match item {
        Item::CornerCover{at,target,existing_marks,..}=>{
            let source=board.at(at).ok_or("Missing native corner marker")?;
            let other=board.at(target).ok_or("Missing native corner marking target")?;
            command.chance=flight::chance_action(board,source,other,3,3)?;
            let mut prec=crate::native_ai_map::attributes(&board.players[other].values)?[0];
            for _ in 0..existing_marks {prec*=0.5;}
            command.kick=prec;
        }
        Item::Select{..}=>return Err("Native select requires its placement trace callback".into()),
        Item::Control { at, .. } => {
            let actor = board.at(at).ok_or("Missing native control player")?;
            board.queue(crate::native_ai_map::Move::new(actor, at, at, false))?;
        }
        Item::Isolation { .. } => return Err("Native isolation marker reached action trace".into()),
        Item::Crossing(c) => {
            let r = crate::native_ai_crossing::trace(board, c, &settings.flight)?;
            command.chance = r.chance;
            command.bounce = r.bounce;
        }
        Item::Pressing(c) => crate::native_ai_pressing::trace(board, c)?,
        Item::Trick(c) => {
            command.chance = crate::native_ai_trick::trace(board, c)?;
        }
        Item::CornerMaple(_) => (), // Installed trace_corner_basic is empty.
        Item::AerialPass(c) => {
            command.chance = crate::native_ai_pass_extra::trace_aerial(board, c, &settings.flight)?;
        }
        Item::ForwardPass(c) => {
            command.chance = crate::native_ai_pass_extra::trace_forward(board, c)?;
        }
        Item::SpecialMove(c) => {
            // Installed bonus carry trace overwrites its preliminary
            // flank estimate with CD probability, just like move_ball.
            command.chance = movement::trace_move(board, c.movement, settings.initial_ball)?;
        }
        Item::Evade(c) => {
            let r = crate::native_ai_evade::trace(board, c, !settings.flight.walls.is_empty())?;
            command.chance = r.chance;
            command.extra = r.extra;
        }
        Item::Capture(c) => {
            let context = settings
                .capture
                .as_ref()
                .ok_or("Native tackle plan requires captured possession context")?;
            if c.action == crate::native_ai_capture::Action::RollUp && settings.skill.is_none() {
                return Err("Native slide-tackle plan requires local skill context".into());
            }
            let r = crate::native_ai_capture::trace(
                board,
                c,
                settings.focal_player,
                age,
                context,
                settings.skill.as_ref(),
            )?;
            command.chance = r.chance;
            command.extra = r.extra;
        }
        Item::Cannon(c) => {
            let local = settings
                .skill
                .as_ref()
                .ok_or("Native cannon plan requires captured local skill context")?;
            let r = crate::native_ai_cannon::trace(board, c, age, Some(local))?;
            command.chance = r.chance;
            command.bounce = r.bounce;
        }
        Item::LongPass(_) => (), // Installed far_pass.trace is trace_empty.
        Item::Movement(c) => {
            command.chance = movement::trace_move(board, c.movement, settings.initial_ball)?
        }
        Item::Pass(c) => command.chance = flight::trace_pass(board, c, &settings.flight)?,
        Item::Shot(c) => {
            let e = flight::trace_shot(board, c, settings.focal_player, age, &settings.flight)?;
            command.chance = e.chance;
            command.bounce = e.bounce;
        }
    }
    Ok(())
}

pub fn evaluate(map: &mut Map, plan: &[Item], context: &Context) -> Result<trace::Outcome> {
    evaluate_overrides(map,plan,&[],context)
}
pub fn evaluate_overrides(map:&mut Map,plan:&[Item],overrides:&[trace::Overrides],context:&Context)->Result<trace::Outcome>{

    if !overrides.is_empty() && overrides.len()!=plan.len(){return Err("Native trace annotation count mismatch".into());}
    struct Host<'a> {
        map: &'a mut Map,
        plan: &'a [Item],
        context: &'a Context,
        sweeper: Option<usize>,
    }
    impl trace::Host for Host<'_> {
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
        fn select(&mut self, index: usize) -> Result<()> {
            let Item::Select{player,at,..}=self.plan[index] else{return Err("Missing native selected placement".into());};
            let actor=self.map.players.iter().position(|p|p.field_id==player).ok_or("Missing native selected player")?;
            let from=crate::native_ai_map::position(&self.map.players[actor].values)?;
            self.map.queue(crate::native_ai_map::Move::new(actor,from,at,true))
        }
        fn trace(&mut self, index: usize, age: f32, command: &mut trace::Command) -> Result<()> {
            trace_item(self.map, self.plan[index], self.context, age, command)?;
            Ok(())
        }
        fn trace_error(&self) -> bool {
            false
        }
    }
    let mut commands: Vec<_> = plan.iter().map(command).collect();
    for (command,overrides) in commands.iter_mut().zip(overrides){overrides.apply(command)?;}
    trace::trace_plan(
        &mut commands,
        trace::Context {
            points: context.points,
            ball_position: context.initial_ball.map(|v| v as f32),
            capture_pressing: 0.,
        },
        &mut Host {
            map,
            plan,
            context,
            sweeper: None,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{native_ai_map::Man, roster::Value};
    fn player(team: u8, slot: usize, at: [i32; 2], class: &str) -> Man {
        let mut values = crate::field_player::create(slot, team).unwrap();
        values
            .put("p", Value::Vector(at.map(|v| v as f32).to_vec()))
            .unwrap();
        values.put("class", Value::Text(class.into())).unwrap();
        values
            .put(
                "role",
                Value::Text(if class == "gk" { "gk" } else { "mf" }.into()),
            )
            .unwrap();
        for key in ["prec", "pass", "atak", "cont"] {
            values
                .member_mut("param")
                .unwrap()
                .put(key, Value::Number(1.))
                .unwrap();
        }
        Man {
            field_id: team as u32 * 100 + slot as u32 + 1,
            values: values.into(),
        }
    }
    #[test]
    fn pass_run_and_shot_share_native_projection_and_fully_revert() {
        let mut map = Map::new(
            vec![
                player(0, 0, [6, 3], "cm"),
                player(0, 1, [8, 3], "cm"),
                player(1, 0, [11, 3], "gk"),
            ],
            0,
        )
        .unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let pass = flight::join_pass(&map, 0, [8, 3], &flight::Context::default())
            .unwrap()
            .unwrap();
        let run = movement::join_basic(&map, 1, movement::BasicAction::CarryBall, [9, 3])
            .unwrap()
            .unwrap();
        let shot = flight::Shot {
            action: flight::Action::Power,
            p0: [9, 3],
            p1: [11, 3],
            free_kick: false,
        };
        let context = Context {
            points: 3.,
            initial_ball: [6, 3],
            focal_player: 1,
            flight: flight::Context::default(),
            skill: None,
            capture: None,
        };
        let out = evaluate(
            &mut map,
            &[Item::Pass(pass), Item::Movement(run), Item::Shot(shot)],
            &context,
        )
        .unwrap();
        assert!(!out.failed);
        assert_eq!(out.features.chance, 1.);
        assert_eq!(out.features.kick, 81f32 / 180.);
        assert_eq!(out.features.bounce, 1.);
        assert_eq!(out.features.act, 0.);
        assert_eq!(map.at([9, 3]), Some(1));
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn supporting_interceptor_moves_then_contests_the_next_shot_from_its_new_square() {
        let mut defender = player(1, 0, [8, 2], "df");
        defender
            .values
            .put("class_star", Value::Number(2.))
            .unwrap();
        defender
            .values
            .member_mut("param")
            .unwrap()
            .put("atak", Value::Number(2.))
            .unwrap();
        let mut map = Map::new(
            vec![
                player(0, 0, [9, 3], "cm"),
                player(0, 1, [7, 3], "cm"),
                defender,
                player(1, 1, [11, 3], "gk"),
            ],
            0,
        )
        .unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let pass = flight::join_pass(&map, 0, [7, 3], &flight::Context::default())
            .unwrap()
            .unwrap();
        let shot = flight::Shot {
            action: flight::Action::Power,
            p0: [7, 3],
            p1: [11, 3],
            free_kick: false,
        };
        let context = Context {
            points: 2.,
            initial_ball: [9, 3],
            focal_player: 1,
            flight: flight::Context::default(),
            skill: None,
            capture: None,
        };
        let out = evaluate(&mut map, &[Item::Pass(pass), Item::Shot(shot)], &context).unwrap();
        assert!(!out.failed);
        assert_eq!(out.features.chance, 101f32 / 200.);
        assert_eq!(out.features.kick, (31f32 / 230.) * (31f32 / 130.));
        assert_eq!(map.at([8, 3]), Some(2));
        assert!(!map.players[2].values.required("on").unwrap().truthy());
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn native_long_pass_bonus_allows_a_following_shot_without_projecting_interceptors() {
        let mut a = player(0, 0, [4, 3], "cm");
        a.values
            .member_mut("skill")
            .unwrap()
            .put("fps", Value::Number(3.))
            .unwrap();
        let mut d = player(1, 0, [6, 3], "df");
        d.values
            .member_mut("talent")
            .unwrap()
            .put("intercept", Value::Number(0.))
            .unwrap();
        let mut players = vec![
            a,
            player(0, 1, [8, 3], "cm"),
            d,
            player(1, 1, [11, 3], "gk"),
        ];
        for m in &mut players {
            m.values.put("energy", Value::Number(100.)).unwrap();
            m.values.put("potential", Value::Number(10.)).unwrap();
        }
        let mut map = Map::new(players, 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let pass = crate::native_ai_long_pass::join(
            &map,
            0,
            [8, 3],
            0.,
            &flight::Context::default(),
            None,
        )
        .unwrap()
        .unwrap();
        assert_eq!(pass.bonus, 1.);
        let shot = flight::Shot {
            action: flight::Action::Power,
            p0: [8, 3],
            p1: [11, 3],
            free_kick: false,
        };
        let context = Context {
            points: 1.,
            initial_ball: [4, 3],
            focal_player: 1,
            flight: flight::Context::default(),
            skill: None,
            capture: None,
        };
        let out = evaluate(
            &mut map,
            &[Item::LongPass(pass), Item::Shot(shot)],
            &context,
        )
        .unwrap();
        assert!(!out.failed);
        assert_eq!(out.features.act, 0.);
        let one = 11f32 / 20.;
        let two = (one + one) - (one * one);
        let three = (two + one) - (two * one);
        assert_eq!(out.features.chance, three);
        assert_eq!(out.features.kick, 51f32 / 150.);
        assert!(map.moves.is_empty());
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn cannon_plan_requires_native_local_context_and_uses_skill_probability_as_kick() {
        let mut a = player(0, 0, [8, 3], "cm");
        a.values
            .member_mut("skill")
            .unwrap()
            .put("cnk", Value::Number(3.))
            .unwrap();
        let mut gk = player(1, 0, [11, 3], "gk");
        gk.values
            .member_mut("talent")
            .unwrap()
            .put("strong_gk", Value::Number(1.))
            .unwrap();
        let mut players = vec![a, gk];
        for m in &mut players {
            m.values.put("energy", Value::Number(100.)).unwrap();
            m.values.put("potential", Value::Number(10.)).unwrap();
        }
        let mut map = Map::new(players, 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let plan = [Item::Cannon(crate::native_ai_cannon::Candidate {
            p0: [8, 3],
            p1: [11, 3],
            keeper: 1,
        })];
        let mut context = Context {
            points: 1.,
            initial_ball: [8, 3],
            focal_player: 0,
            flight: flight::Context::default(),
            skill: None,
            capture: None,
        };
        assert!(evaluate(&mut map, &plan, &context).is_err());
        context.skill = Some(crate::native_ai_skill::LocalContext {
            genius_factor: 3.,
            ball: [Some(0), None],
            pressing: Default::default(),
            wall: [None, None],
        });
        let out = evaluate(&mut map, &plan, &context).unwrap();
        let one = 11f32 / 20.;
        assert!(!out.failed);
        assert_eq!(out.features.chance, 1.);
        assert_eq!(out.features.kick, (one + one) - (one * one));
        assert_eq!(out.features.bounce, 1.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn long_pass_advances_trace_age_so_keeper_luck_can_expire_before_cannon() {
        let mut a = player(0, 0, [4, 3], "cm");
        a.values
            .member_mut("skill")
            .unwrap()
            .put("fps", Value::Number(3.))
            .unwrap();
        let mut receiver = player(0, 1, [8, 3], "cm");
        receiver
            .values
            .member_mut("skill")
            .unwrap()
            .put("cnk", Value::Number(2.))
            .unwrap();
        let mut d = player(1, 0, [6, 3], "df");
        d.values
            .member_mut("talent")
            .unwrap()
            .put("intercept", Value::Number(0.))
            .unwrap();
        let mut gk = player(1, 1, [11, 3], "gk");
        gk.values
            .member_mut("talent")
            .unwrap()
            .put("strong_gk", Value::Number(1.))
            .unwrap();
        gk.values.put("luck_bonus", Value::Number(1.)).unwrap();
        gk.values
            .put(
                "patch",
                Value::Object(vec![(
                    String::new(),
                    Value::Object(vec![
                        ("id".into(), Value::Text("luck".into())),
                        ("action_age".into(), Value::Number(1.)),
                    ]),
                )]),
            )
            .unwrap();
        let mut players = vec![a, receiver, d, gk];
        for m in &mut players {
            m.values.put("energy", Value::Number(100.)).unwrap();
            m.values.put("potential", Value::Number(10.)).unwrap();
        }
        let mut map = Map::new(players, 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let local = crate::native_ai_skill::LocalContext {
            genius_factor: 3.,
            ball: [Some(0), None],
            pressing: Default::default(),
            wall: [None, None],
        };
        let pass = crate::native_ai_long_pass::join(
            &map,
            0,
            [8, 3],
            0.,
            &flight::Context::default(),
            Some(&local),
        )
        .unwrap()
        .unwrap();
        let cannon = Item::Cannon(crate::native_ai_cannon::Candidate {
            p0: [8, 3],
            p1: [11, 3],
            keeper: 3,
        });
        let context = Context {
            points: 1.,
            initial_ball: [4, 3],
            focal_player: 1,
            flight: flight::Context::default(),
            skill: Some(local),
            capture: None,
        };
        assert!(evaluate(&mut map, &[cannon], &context).unwrap().failed);
        let out = evaluate(&mut map, &[Item::LongPass(pass), cannon], &context).unwrap();
        assert!(!out.failed);
        assert_eq!(out.features.kick, 11f32 / 20.);
        assert_eq!(out.features.act, 0.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn slide_tackle_bonus_allows_cannon_after_displacing_keeper_and_reverts_both_moves() {
        use crate::native_ai_capture as capture;
        let mut a = player(0, 0, [8, 3], "cm");
        a.values
            .member_mut("skill")
            .unwrap()
            .put("rlu", Value::Number(2.))
            .unwrap();
        a.values
            .member_mut("skill")
            .unwrap()
            .put("cnk", Value::Number(1.))
            .unwrap();
        let mut players = vec![a, player(1, 0, [9, 3], "gk")];
        for m in &mut players {
            m.values.put("energy", Value::Number(100.)).unwrap();
            m.values.put("potential", Value::Number(10.)).unwrap();
        }
        let mut map = Map::new(players, 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let capture = capture::Context {
            ball_carrier: 1,
            ball_position: [9, 3],
            ball_hand: false, capture_gk_used: false,
            enemy_help: false,
            red_cards: 0,
            enable_skill: true,
        };
        let local = crate::native_ai_skill::LocalContext {
            genius_factor: 3.,
            ball: [None, Some(1)],
            pressing: Default::default(),
            wall: [None, None],
        };
        let tackle = capture::generate(
            &map,
            0,
            capture::Action::RollUp,
            0,
            0.,
            &capture,
            Some(&local),
        )
        .unwrap()
        .into_iter()
        .find(|c| !c.origin.offset)
        .unwrap();
        let cannon = crate::native_ai_cannon::Candidate {
            p0: [9, 3],
            p1: [11, 3],
            keeper: 1,
        };
        let context = Context {
            points: 1.,
            initial_ball: [9, 3],
            focal_player: 0,
            flight: flight::Context::default(),
            skill: Some(local),
            capture: Some(capture),
        };
        let out = evaluate(
            &mut map,
            &[Item::Capture(tackle), Item::Cannon(cannon)],
            &context,
        )
        .unwrap();
        let one = 11f32 / 20.;
        assert!(!out.failed);
        assert_eq!(out.features.chance, (one + one) - (one * one));
        assert_eq!(out.features.kick, 1.);
        assert_eq!(out.features.bounce, 0.);
        assert_eq!(out.features.act, 0.);
        assert_eq!(map.at([9, 3]), Some(0));
        assert_eq!(map.at([8, 3]), Some(1));
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn keeper_capture_plan_keeps_points_and_does_not_project_displacement() {
        use crate::native_ai_capture as capture;
        let mut map = Map::new(
            vec![player(0, 0, [0, 3], "gk"), player(1, 0, [1, 2], "cm")],
            0,
        )
        .unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let capture = capture::Context {
            ball_carrier: 1,
            ball_position: [1, 2],
            ball_hand: false, capture_gk_used: false,
            enemy_help: false,
            red_cards: 0,
            enable_skill: true,
        };
        let candidate =
            capture::generate(&map, 0, capture::Action::Keeper, 0, 0., &capture, None).unwrap()[0];
        let context = Context {
            points: 2.,
            initial_ball: [1, 2],
            focal_player: 0,
            flight: flight::Context::default(),
            skill: None,
            capture: Some(capture),
        };
        let out = evaluate(&mut map, &[Item::Capture(candidate)], &context).unwrap();
        assert!(!out.failed);
        assert_eq!(out.features.chance, 101f32 / 200.);
        assert_eq!(out.features.act, 2.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn dribble_then_shot_uses_displaced_defender_and_separate_kick_probability() {
        use crate::native_ai_evade as evade;
        let mut map = Map::new(
            vec![
                player(0, 0, [8, 3], "cm"),
                player(1, 0, [11, 3], "gk"),
                player(1, 1, [9, 3], "cm"),
            ],
            0,
        )
        .unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let dribble = evade::enumerate(&map, 0, evade::Action::Dribble, 0, 0., None).unwrap()[0];
        let shot = flight::Shot {
            action: flight::Action::Power,
            p0: [9, 3],
            p1: [11, 3],
            free_kick: false,
        };
        let context = Context {
            points: 2.,
            initial_ball: [8, 3],
            focal_player: 0,
            flight: flight::Context::default(),
            skill: None,
            capture: None,
        };
        let out = evaluate(
            &mut map,
            &[Item::Evade(dribble), Item::Shot(shot)],
            &context,
        )
        .unwrap();
        assert!(!out.failed);
        assert_eq!(out.features.chance, 101f32 / 200.);
        assert!(out.features.kick > 0.);
        assert_eq!(out.features.act, 0.);
        assert_eq!(map.at([9, 3]), Some(0));
        assert_eq!(map.at([8, 3]), Some(2));
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn goal_dribble_is_a_kick_and_winger_adds_native_extra_with_action_bonus() {
        use crate::native_ai_evade as evade;
        for (action, p0, p1, other, bonus, free) in [
            (
                evade::Action::DribbleKick,
                [10, 3],
                [11, 3],
                [11, 3],
                0.,
                0.,
            ),
            (evade::Action::Winger, [10, 6], [10, 4], [10, 4], 1., 1.),
        ] {
            let mut map =
                Map::new(vec![player(0, 0, p0, "rf"), player(1, 0, other, "cm")], 0).unwrap();
            let c = evade::Candidate {
                action,
                p0,
                p1,
                chance: 0.75,
                bonus,
                free,
            };
            let context = Context {
                points: 1.,
                initial_ball: p0,
                focal_player: 0,
                flight: flight::Context::default(),
                skill: None,
                capture: None,
            };
            let out = evaluate(&mut map, &[Item::Evade(c)], &context).unwrap();
            assert!(!out.failed);
            if action.is_kick() {
                assert_eq!(out.features.chance, 1.);
                assert_eq!(out.features.kick, 0.75);
                assert_eq!(out.features.act, 0.);
            } else {
                assert_eq!(out.features.chance, 101f32 / 150.);
                assert_eq!(out.features.kick, 0.);
                assert_eq!(out.features.extra, 15.);
                assert_eq!(out.features.act, 1.);
            }
        }
    }
    #[test]
    fn ranks_real_keeper_evasion_plans_with_native_features_and_restores_projection() {
        use crate::{
            native_ai_evade as evade, native_ai_rank as ranking, native_ai_values as values,
        };
        let mut players = vec![player(0, 0, [10, 3], "cm"), player(1, 0, [11, 3], "gk")];
        for m in &mut players {
            m.values.put("energy", Value::Number(100.)).unwrap();
            m.values.put("potential", Value::Number(10.)).unwrap();
            for (kind, short, _) in crate::field_player::ability_catalog() {
                m.values
                    .member_mut(kind)
                    .unwrap()
                    .put(short, Value::Number(0.))
                    .unwrap();
            }
        }
        players[0]
            .values
            .member_mut("skill")
            .unwrap()
            .put("atr", Value::Number(2.))
            .unwrap();
        let mut map = Map::new(players, 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let mut plans = vec![];
        for action in [evade::Action::DribbleKick, evade::Action::FeintKick] {
            let c = evade::kick_candidates(&map, 0, 1, action, 0, 0., None).unwrap()[0];
            plans.push(vec![Item::Evade(c)]);
        }
        let context = Context {
            points: 1.,
            initial_ball: [10, 3],
            focal_player: 0,
            flight: flight::Context::default(),
            skill: None,
            capture: None,
        };
        let scoring = ranking::Context {
            category: values::Category::Kick2,
            turn_left: 4.,
            own_goal: [0, 3],
            restart: ranking::Restart::default(),
        };
        let ranked = rank(&mut map, &plans, &context, scoring).unwrap();
        assert_eq!(
            ranked.iter().map(|r| r.input_index).collect::<Vec<_>>(),
            [1, 0]
        );
        assert_eq!(ranked[0].features.unwrap().act, 1.);
        assert_eq!(ranked[1].features.unwrap().act, 0.);
        assert!(ranked[0].value > ranked[1].value);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        // The two evasion objects share an id stem with their non-kick forms,
        // but native identity comparison must keep those objects distinct.
        if let Item::Evade(mut c) = plans[1][0] {
            let goal = ranking_step(Item::Evade(c));
            c.action = evade::Action::Feint;
            assert_ne!(goal.action, ranking_step(Item::Evade(c)).action);
        }
        let rejected = rank(
            &mut map,
            &plans,
            &context,
            ranking::Context {
                restart: ranking::Restart {
                    breach: true,
                    ..Default::default()
                },
                ..scoring
            },
        )
        .unwrap();
        assert!(rejected.iter().all(|r| r.value == -100.));
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        // A missing callback context after an already-applied projection must
        // not leak that projected movement into the next candidate search.
        let movement = movement::join_basic(&map, 0, movement::BasicAction::CarryBall, [9, 3])
            .unwrap()
            .unwrap();
        let error_plan = vec![
            Item::Movement(movement),
            Item::Cannon(crate::native_ai_cannon::Candidate {
                p0: [9, 3],
                p1: [11, 3],
                keeper: 1,
            }),
        ];
        let longer = Context {
            points: 2.,
            ..context
        };
        let error = rank(&mut map, &[error_plan], &longer, scoring)
            .err()
            .unwrap();
        assert!(error.contains("local skill context"));
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
}
