//! Installed ui/tactic/input_logic.logic_advance2 execution order.
//! This drives native decisions, never a sampled or perfect-forecast planner.
//! Candidate finders and action callbacks must be implemented by Host;
//! unavailable callbacks fail the forecast instead of silently skipping a play.
use crate::{format::Result, native_ai::TeamSnapshot};
use serde::{Deserialize, Serialize};
/// Native execution effects, distinct from exhausting a selected plan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Resets {
    pub state: bool,
    pub memory: bool,
}
impl Resets {
    pub fn apply(self, snapshot: &mut crate::native_ai::Snapshot) {
        for team in &mut snapshot.teams {
            if self.state {
                team.armed = false;
            }
            if self.memory {
                team.idea = None;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Command {
    Play {
        native_id: String,
        origin: [i32; 2],
        target: [i32; 2],
        via: Option<[i32; 2]>,
    },
    Place {
        player: u32,
        target: [i32; 2],
    },
    Mark {
        origin: [i32; 2],
        target: [i32; 2],
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Action {
    pub value: f32,
    pub commands: Vec<Command>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Play,
    Corner { move_count: u32 },
    FreeKick,
    ThrowIn,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Operation {
    Play {
        native_id: String,
        origin: [i32; 2],
        target: [i32; 2],
        via: Option<[i32; 2]>,
    },
    EndTurn,
    PenaltyCell {
        cell: u8,
    },
    Place {
        restart: String,
        player: u32,
        target: [i32; 2],
        cover: Option<([i32; 2], [i32; 2])>,
    },
    SkipSetup {
        restart: String,
    },
}
pub trait Host {
    fn state(&self) -> &TeamSnapshot;
    fn continuation_complete(&self) -> bool;
    fn state_mut(&mut self) -> &mut TeamSnapshot;
    fn phase(&self) -> Phase;
    /// Complete native execute_advance, with the captured private AI RNG.
    fn advance(&mut self) -> Result<()>;
    /// Native tactic_tablo.show_hint occurs after selection and before execution.
    /// Its audited callbacks only update presentation; they do not change squads
    /// or reset an armed plan. Headless execution may omit this presentation.
    fn show_hint(&mut self) -> Result<()>;
    /// Execute against the cloned match/campaign RNG, applying native state
    /// resets to state_mut. This callback must not use AI RNG to roll a duel.
    fn execute(&mut self, operation: &Operation) -> Result<()>;
}
fn setup(state: &TeamSnapshot, phase: Phase) -> Result<Operation> {
    let restart = match phase {
        Phase::Corner { .. } => "corner",
        Phase::FreeKick => "free_kick",
        Phase::ThrowIn => "throw_in",
        Phase::Play => return Err("Not a native setup phase".into()),
    }
    .to_string();
    let Some(action) = &state.action else {
        return Ok(Operation::SkipSetup { restart });
    };
    let Some(Command::Place { player, target }) = action.commands.first() else {
        return Err(format!("Native AI chose a non-placement command during {restart} setup"));
    };
    let cover =
        if matches!(phase,Phase::Corner{move_count} if move_count>2) && action.commands.len() > 1 {
            match action.commands[1] {
                Command::Mark { origin, target } => Some((origin, target)),
                _ => return Err("Native AI corner has an unsupported marking command".into()),
            }
        } else {
            None
        };
    Ok(Operation::Place {
        restart,
        player: *player,
        target: *target,
        cover,
    })
}
/// One native AI action or placement. In the installed build review() returns
/// unconditionally before re-ranking. Armed plans continue without fresh
/// candidate generation or selection-noise draws until native execution resets
/// them. Re-evaluating after every play would predict a different opponent.
pub fn step(host: &mut impl Host) -> Result<Operation> {
    host.state().validate()?;
    if host.state().armed && !host.continuation_complete() {
        return Err("Native AI armed continuation was not captured completely".into());
    }
    // logic_advance2 returns without executing when a native selection is
    // accepted but unarmed. Its next UI frame calls advance again. Reproduce
    // these idle decisions (and private draws), never turn them into End turn.
    for attempt in 0..64 {
        if host.state().armed {
            break;
        }
        host.advance()?;
        if attempt == 63 && !host.state().armed {
            return Err("Native AI remained unarmed after 64 idle selections".into());
        }
    }
    host.state().validate()?;
    if !host.continuation_complete() {
        return Err(
            "Native AI selection did not produce a complete executable continuation".into(),
        );
    }
    let phase = host.phase();
    if phase != Phase::Play {
        let operation = setup(host.state(), phase)?;
        host.execute(&operation)?;
        // Setup handlers do not delete a plan command here. Their native
        // phase transitions/reset_logic_state determine the next selection.
        return Ok(operation);
    }
    if host.state().action.is_none() {
        let operation = Operation::EndTurn;
        host.execute(&operation)?;
        return Ok(operation);
    }
    host.show_hint()?;
    let command = host
        .state()
        .action
        .as_ref()
        .and_then(|a| a.commands.first())
        .cloned()
        .ok_or("Native AI selected action has no executable command")?;
    let Command::Play {
        native_id,
        origin,
        target,
        via,
    } = command
    else {
        return Err("Native AI selected a placement outside a setup phase".into());
    };
    let operation = Operation::Play {
        native_id,
        origin,
        target,
        via,
    };
    host.execute(&operation)?;
    // A foul, failed play, substitution or boundary can reset armed. The
    // installed executor only removes the command when armed survived.
    if host.state().armed {
        let action = host
            .state_mut()
            .action
            .as_mut()
            .ok_or("Native AI armed action disappeared during execution")?;
        if action.commands.is_empty() {
            return Err("Native AI execution consumed its plan twice".into());
        }
        action.commands.remove(0);
        let remaining = action.commands.len();
        host.state_mut().sequence_length = Some(remaining);
        if remaining == 0 {
            host.state_mut().armed = false;
        }
    }
    Ok(operation)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Recorded {
        state: TeamSnapshot,
        phase: Phase,
        calls: Vec<String>,
        reset: bool,
        missing: bool,
        complete: bool,
        idle_selections: usize,
    }
    fn play(id: &str) -> Command {
        Command::Play {
            native_id: id.into(),
            origin: [8, 3],
            target: [9, 3],
            via: None,
        }
    }
    fn host(armed: bool) -> Recorded {
        Recorded {
            state: TeamSnapshot {
                armed,
                action: Some(Action {
                    value: 90.,
                    commands: vec![play("move_ball"), play("aim_kick")],
                }),
                ..Default::default()
            },
            phase: Phase::Play,
            calls: vec![],
            reset: false,
            missing: false,
            complete: true,
            idle_selections: 0,
        }
    }
    impl Host for Recorded {
        fn state(&self) -> &TeamSnapshot {
            &self.state
        }
        fn continuation_complete(&self) -> bool {
            self.complete
        }
        fn state_mut(&mut self) -> &mut TeamSnapshot {
            &mut self.state
        }
        fn phase(&self) -> Phase {
            self.phase
        }
        fn advance(&mut self) -> Result<()> {
            self.calls.push("advance".into());
            if self.missing {
                return Err("Unported native finder".into());
            }
            if self.idle_selections > 0 {
                self.idle_selections -= 1;
                return Ok(());
            }
            self.state.armed = true;
            Ok(())
        }
        fn show_hint(&mut self) -> Result<()> {
            self.calls.push("hint".into());
            Ok(())
        }
        fn execute(&mut self, op: &Operation) -> Result<()> {
            self.calls.push(format!("execute:{op:?}"));
            if self.reset {
                self.state.armed = false;
            }
            Ok(())
        }
    }
    #[test]
    fn accepted_unarmed_decisions_repeat_native_frames_without_playing_or_ending() {
        let mut h = host(false);
        h.idle_selections = 3;
        assert!(matches!(step(&mut h).unwrap(), Operation::Play { .. }));
        assert_eq!(&h.calls[..4], ["advance", "advance", "advance", "advance"]);
        assert_eq!(
            h.calls.iter().filter(|s| s.starts_with("execute:")).count(),
            1
        );
        let mut h = host(false);
        h.idle_selections = 65;
        assert!(step(&mut h).unwrap_err().contains("64 idle selections"));
        assert!(h.calls.iter().all(|s| s == "advance"));
    }
    #[test]
    fn native_armed_sequence_continues_without_replanning_then_disarms() {
        let mut h = host(true);
        assert!(
            matches!(step(&mut h).unwrap(),Operation::Play{native_id,..} if native_id=="move_ball")
        );
        assert!(h.state.armed);
        assert_eq!(h.state.action.as_ref().unwrap().commands.len(), 1);
        assert!(
            matches!(step(&mut h).unwrap(),Operation::Play{native_id,..} if native_id=="aim_kick")
        );
        assert!(!h.state.armed);
        assert!(!h.calls.iter().any(|c| c == "advance"));
        assert_eq!(h.calls.iter().filter(|c| *c == "hint").count(), 2);
    }
    #[test]
    fn execution_reset_retains_stale_command_until_a_fresh_native_selection() {
        let mut h = host(true);
        h.reset = true;
        step(&mut h).unwrap();
        assert!(!h.state.armed);
        assert_eq!(h.state.action.as_ref().unwrap().commands.len(), 2);
        step(&mut h).unwrap();
        assert_eq!(h.calls[2], "advance");
    }
    #[test]
    fn unavailable_finders_never_become_end_turn_or_a_sampled_fallback() {
        let mut h = host(false);
        h.missing = true;
        assert_eq!(step(&mut h).unwrap_err(), "Unported native finder");
        assert_eq!(h.calls, vec!["advance"]);
    }
    #[test]
    fn missing_armed_queue_never_becomes_a_false_native_end_turn() {
        let mut h = host(true);
        h.complete = false;
        h.state.action = None;
        assert!(step(&mut h)
            .unwrap_err()
            .contains("not captured completely"));
        assert!(h.calls.is_empty());
    }
    #[test]
    fn explicit_native_skip_and_restart_skip_are_different_operations() {
        let mut h = host(true);
        h.state.action = None;
        assert_eq!(step(&mut h).unwrap(), Operation::EndTurn);
        assert!(!h.calls.iter().any(|c| c == "hint"));
        h.phase = Phase::FreeKick;
        assert_eq!(
            step(&mut h).unwrap(),
            Operation::SkipSetup {
                restart: "free_kick".into()
            }
        );
    }
    #[test]
    fn corner_marking_combines_native_placement_and_cover_without_popping() {
        let mut h = host(true);
        h.phase = Phase::Corner { move_count: 3 };
        h.state.action.as_mut().unwrap().commands = vec![
            Command::Place {
                player: 102,
                target: [1, 2],
            },
            Command::Mark {
                origin: [1, 2],
                target: [1, 3],
            },
        ];
        assert_eq!(
            step(&mut h).unwrap(),
            Operation::Place {
                restart: "corner".into(),
                player: 102,
                target: [1, 2],
                cover: Some(([1, 2], [1, 3]))
            }
        );
        assert_eq!(h.state.action.as_ref().unwrap().commands.len(), 2);
    }
}
