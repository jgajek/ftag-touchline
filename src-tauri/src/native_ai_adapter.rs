//! Translate installed input_logic commands into the shared deterministic
//! action/restart engine. This does not select a plan or infer armed resets.
use crate::{
    discipline::Captured,
    format::Result,
    native_ai_runtime::Operation,
    play_calculator::{point, Footballer, Scene},
    restart_decisions::Choice,
};

pub(crate) enum Decision {
    Play(Scene),
    Restart(Choice),
}
/// Preserve the executor's actual id and coordinate operands when arming a
/// source-derived ranked plan. No actors are bound ahead of execution.
pub fn portable_action(
    value: f32,
    items: &[crate::native_ai_plan::Item],
) -> Result<crate::native_ai_runtime::Action> {
    use crate::{
        native_ai_plan::{self, Item},
        native_ai_runtime::{Action, Command},
    };
    let mut commands = Vec::with_capacity(items.len());
    for item in items {
        if let Item::CornerCover{at,target,..}=item {
            commands.push(Command::Mark{origin:*at,target:*target});continue;
        }
        if let Item::Select{player,at,..}=item{
            commands.push(Command::Place{player:*player,target:*at});continue;
        }
        let (origin, target, via) = match *item {
            Item::Select{..}|Item::CornerCover{..}=>unreachable!(),
            Item::Control{at,..}=>(at,at,None),
            Item::Isolation{..}=>return Err("A native isolation marker is not an executable command".into()),
            Item::Crossing(c) => (c.p0, c.p1, None),
            Item::Pressing(c) => (c.p0, c.p1, None),
            Item::Trick(c) => (c.p0, c.p1, None),
            Item::Movement(c) => (c.movement.p0, c.movement.p1, None),
            Item::SpecialMove(c) => (c.movement.p0, c.movement.p1, None),
            Item::Pass(c) => (c.p0, c.p1, None),
            Item::AerialPass(c) => (c.p0, c.p1, None),
            Item::ForwardPass(c) => (c.p0, c.p1, Some(c.p2)),
            Item::Shot(c) => (c.p0, c.p1, None),
            Item::LongPass(c) => (c.p0, c.p1, None),
            Item::Cannon(c) => (c.p0, c.p1, None),
            Item::CornerMaple(c) => (c.p0, c.p1, None),
            Item::Capture(c) => (c.origin.p0, c.origin.p1, None),
            Item::Evade(c) => (c.p0, c.p1, None),
        };
        commands.push(Command::Play {
            native_id: native_ai_plan::command(item).id,
            origin,
            target,
            via,
        });
    }
    let action = Action { value, commands };
    crate::native_ai::TeamSnapshot {
        sequence_length: Some(items.len()),
        action: Some(action.clone()),
        ..Default::default()
    }
    .validate()?;
    Ok(action)
}
fn occupant(scene: &Scene, at: [i32; 2]) -> Result<Option<&Footballer>> {
    if cfg!(feature="native-opposing-occupancy") {return Ok(crate::play_calculator::search_map_occupant(scene,at).map(|i|&scene.players[i]));}
    let mut players = scene.players.iter().filter(|p| !p.wall && point(p) == at);
    let first = players.next();
    if players.next().is_some() {
        return Err("Ambiguous native AI command square".into());
    }
    Ok(first)
}
fn action_occupant(scene:&Scene,at:[i32;2])->Result<Option<&Footballer>> {
    if cfg!(feature="native-opposing-occupancy") {Ok(crate::play_calculator::action_map_occupant(scene,at).map(|i|&scene.players[i]))}
    else{occupant(scene,at)}
}
fn restart(context: &Captured, side: u8, kind: &str) -> Result<()> {
    let phase = context
        .restarts
        .iter()
        .find_map(|r| r.phase.as_ref())
        .ok_or("Native AI placement outside a restart")?;
    if phase.kind != kind || phase.active_team != side {
        return Err("Native AI placement does not match the active restart".into());
    }
    Ok(())
}
pub(crate) fn resolve(
    scene: &Scene,
    context: &Captured,
    side: u8,
    operation: &Operation,
) -> Result<Decision> {
    if side > 1 {
        return Err("Invalid native AI execution team".into());
    }
    match operation {
        Operation::PenaltyCell { cell } => {
            restart(context, side, "penalty")?;
            if *cell > 5 { return Err("Invalid native penalty cell".into()); }
            Ok(Decision::Restart(Choice::PenaltyCell {cell:*cell}))
        }
        Operation::SkipSetup { restart: kind } => {
            restart(context, side, kind)?;
            Ok(Decision::Restart(Choice::Skip))
        }
        Operation::Place {
            restart: kind,
            player,
            target,
            cover,
        } => {
            restart(context, side, kind)?;
            if !scene
                .players
                .iter()
                .any(|p| p.id == *player && p.team == side && !p.wall)
            {
                return Err("Native AI placement player is missing".into());
            }
            let choice = if let Some((origin, marked)) = cover {
                // Native first moves with execute=0, then marks from that
                // provisional position. It is one placement, not two actions.
                if kind != "corner" || origin != target {
                    return Err("Native AI corner marking origin differs from its placement".into());
                }
                let opponent = occupant(scene, *marked)?
                    .filter(|p| p.team != side)
                    .ok_or("Native AI corner marking target is missing")?;
                Choice::Cover {
                    player: *player,
                    position: *target,
                    target: opponent.id,
                }
            } else {
                Choice::Place {
                    player: *player,
                    position: *target,
                }
            };
            Ok(Decision::Restart(choice))
        }
        Operation::EndTurn => {
            let actor = scene
                .players
                .iter()
                .find(|p| p.team == side && !p.wall)
                .ok_or("Native AI team has no field player")?;
            let mut next = scene.clone();
            next.actor = actor.id;
            next.action = "end_turn".into();
            next.target = point(actor);
            next.receiver = None;
            Ok(Decision::Play(next))
        }
        Operation::Play {
            native_id,
            origin,
            target,
            via,
        } => {
            let actor = occupant(scene, *origin)?
                .filter(|p| p.team == side)
                .ok_or("Native AI command actor is no longer at its origin")?;
            let action = match native_id.as_str() {
                "move" => "move",
                "move_ball" | "evade" => "dribble",
                "avoid_trick" => "feint",
                "kick_forward" => "nutmeg",
                "evade2" => "breakin",
                "aim_kick" => "precision",
                "strong_kick" => "power",
                "cannon_kick" => "cannon",
                "corner_maple" => "olympic",
                "capture" | "capture_gk" => "tackle",
                "hard_tackle" => "hard_tackle",
                "roll_up" => "rollup",
                "pass" => "pass",
                "lofted_pass" => "lofted",
                "far_pass" => "longpass",
                "pass_forward" => "layoff",
                "control" => "hold",
                "pressing" => "pressing",
                "crossing" => "cross",
                "trick_move" => "am_feint",
                "throw_in" => "throwin",
                _ => {
                    return Err(format!(
                        "Unsupported native AI execution command: {native_id}"
                    ))
                }
            };
            // These are distinct native actions. Never silently reinterpret
            // a stale ordinary run as a duel, or a stale duel as an empty run.
            let target_player = action_occupant(scene, *target)?;
            if native_id == "move_ball" && target_player.is_some()
                || native_id == "evade" && !target_player.is_some_and(|p| p.team != side)
            {
                return Err("Native AI movement command no longer matches target occupancy".into());
            }
            if via.is_some() && native_id != "pass_forward" {
                return Err("Unsupported native AI two-target command".into());
            }
            let receiver = if native_id == "pass_forward" {
                let at = via.ok_or("Native AI layoff lacks its receiver square")?;
                Some(
                    action_occupant(scene, at)?
                        .filter(|p| p.team == side && p.id != actor.id)
                        .ok_or("Native AI layoff receiver is missing")?
                        .id,
                )
            } else {
                None
            };
            let mut next = scene.clone();
            next.actor = actor.id;
            next.action = action.into();
            next.target = *target;
            next.receiver = receiver;
            Ok(Decision::Play(next))
        }
    }
}

/// Replay exactly one explicit native operation. Candidate generation, manager
/// callbacks and logic_state resets belong to the native execution host; this
/// bridge intentionally cannot certify or forecast a whole opponent turn.
pub fn replay(
    scene: &Scene,
    snapshot: &crate::draw_forecast::Snapshot,
    context: &Captured,
    side: u8,
    operation: &Operation,
) -> Result<(
    Scene,
    crate::draw_forecast::Snapshot,
    Captured,
    crate::turn_search::Step,
)> {
    crate::turn_search::replay_native_operation(
        scene,
        snapshot,
        context,
        side,
        resolve(scene, context, side, operation)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn play(id: &str, origin: [i32; 2], target: [i32; 2], via: Option<[i32; 2]>) -> Operation {
        Operation::Play {
            native_id: id.into(),
            origin,
            target,
            via,
        }
    }
    #[test]
    fn actions_resolve_current_occupants_and_keep_native_duels_distinct() {
        let (c, mut s, _) = crate::field_match_reload::tests::fixture();
        let actor = s.players.iter_mut().find(|p| p.team == 0).unwrap();
        actor.x = 5;
        actor.y = 3;
        let actor = actor.id;
        let enemy_id = s.players.iter().find(|p| p.team == 1).unwrap().id;
        s.players.retain(|p| p.id == actor || p.id == enemy_id);
        let enemy = s.players.iter_mut().find(|p| p.team == 1).unwrap();
        enemy.x = 6;
        enemy.y = 3;
        let op = play("evade", [5, 3], [6, 3], None);
        let Decision::Play(result) = resolve(&s, &c, 0, &op).unwrap() else {
            panic!()
        };
        assert_eq!(result.actor, actor);
        assert_eq!(result.action, "dribble");
        assert!(resolve(&s, &c, 0, &play("move_ball", [5, 3], [6, 3], None)).is_err());
        assert!(resolve(&s, &c, 0, &play("evade", [5, 3], [5, 2], None)).is_err());
        assert!(resolve(&s, &c, 0, &play("aim_kick", [4, 3], [11, 3], None)).is_err());
        assert!(resolve(&s, &c, 0, &play("invented", [5, 3], [11, 3], None)).is_err());
    }
    #[test]
    fn layoff_preserves_delivery_target_and_separate_receiver() {
        let (c, mut s, _) = crate::field_match_reload::tests::fixture();
        let own: Vec<_> = s
            .players
            .iter()
            .filter(|p| p.team == 0)
            .map(|p| p.id)
            .collect();
        s.players.retain(|p| own[..2].contains(&p.id));
        s.players[0].x = 5;
        s.players[0].y = 3;
        s.players[1].x = 6;
        s.players[1].y = 3;
        let op = play("pass_forward", [5, 3], [7, 3], Some([6, 3]));
        let Decision::Play(result) = resolve(&s, &c, 0, &op).unwrap() else {
            panic!()
        };
        assert_eq!(result.action, "layoff");
        assert_eq!(result.receiver, Some(s.players[1].id));
        assert_eq!(result.target, [7, 3]);
        assert!(resolve(&s, &c, 0, &play("pass_forward", [5, 3], [7, 3], None)).is_err());
        assert!(resolve(&s, &c, 0, &play("pass", [5, 3], [7, 3], Some([6, 3]))).is_err());
    }
    #[test]
    fn native_skip_bypasses_manual_held_ball_button_without_spending_clock_or_rng() {
        let mut input=crate::simulation::tests::fixture();
        input.contact_context.ball_hand=true;
        input.contact_context.restarts[0].ball_slot=-1;
        input.contact_context.restarts[1].ball_slot=0;
        input.contact_context.restarts[0].turns_remaining=3.;
        input.contact_context.restarts[1].turns_remaining=0.;
        input.scene.ball=101;
        let Decision::Play(manual)=resolve(&input.scene,&input.contact_context,0,&Operation::EndTurn).unwrap()else{panic!()};
        assert!(crate::movement::forecast(&manual,&input.draw_snapshot,&input.contact_context).is_err());
        let (_,draws,c,step)=replay(&input.scene,&input.draw_snapshot,&input.contact_context,0,&Operation::EndTurn).unwrap();
        assert_eq!(c.game.duration,input.contact_context.game.duration);
        assert_eq!(c.restarts[0].turns_remaining,0.);
        assert_eq!(step.action,"end_turn");
        assert_eq!(serde_json::to_value(&draws.generator).unwrap(),serde_json::to_value(&input.draw_snapshot.generator).unwrap());
    }
    #[test]
    fn native_operation_replays_through_shared_engine_without_changing_capture() {
        let input = crate::simulation::tests::fixture();
        let before = serde_json::to_value(&input).unwrap();
        let side = input.contact_context.active_team();
        let (_, _, next, step) = replay(
            &input.scene,
            &input.draw_snapshot,
            &input.contact_context,
            side,
            &Operation::EndTurn,
        )
        .unwrap();
        assert_eq!(step.action, "end_turn");
        assert_eq!(next.restarts[side as usize].turns_remaining, 0.);
        assert_eq!(serde_json::to_value(&input).unwrap(), before);
    }
}
