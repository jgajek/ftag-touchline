//! Installed logic_state.execute_advance control flow (normal, non-tutorial mode).
//! Candidate production and execution deliberately remain behind a fallible host
//! interface. An unavailable native generator must fail, never become a rejection.
use crate::{format::Result, native_ai_values::Category};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Rejected,
    Accepted,
    Armed,
}
impl Choice {
    fn accepted(self) -> bool {
        self != Self::Rejected
    }
}

/// Finder and scoring category are separate: throw placement uses out_kick's
/// parameters, and isolate3 calls isolate.find with move_depth = 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finder {
    Kick,
    Capture,
    Isolate,
    IsolateOneMove,
    Improve,
    Defense,
    Terminate,
    OutKick,
    CornerKick,
    CornerDefend,
    BreachKick,
    BreachDefend,
    OutSetupKick,
    OutDefend,
    OutThrow,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Request {
    pub finder: Finder,
    pub category: Category,
}

#[derive(Clone, Copy, Default)]
pub struct Context {
    pub first_move: bool,
    pub enemy_has_ball: bool,
    pub own_has_ball: bool,
    pub own_keeper_has_ball: bool,
    pub out_kick: bool,
    pub turn_left: f32,
    pub corner_moves: Option<f32>,
    pub breach_moves: Option<f32>,
    pub out_moves: Option<f32>,
}
impl Context {
    fn validate(self) -> Result<()> {
        if self.enemy_has_ball && self.own_has_ball
            || self.own_keeper_has_ball && !self.own_has_ball
            || !self.turn_left.is_finite()
            || self.turn_left < 0.
            || [self.corner_moves, self.breach_moves, self.out_moves]
                .into_iter()
                .flatten()
                .any(|v| !v.is_finite() || v < 0.)
        {
            return Err("Invalid native AI dispatch context".into());
        }
        Ok(())
    }
}

/// A host owns native logic state and the private RNG. select must apply the
/// native find/reject/trace-error/set_action semantics, including RNG advances.
/// begin resets action, armed, log, rmap and initializes the trace map. skip
/// clears the selected action and arms a pass; it does not itself return from
/// execute_advance. remember_corner_idea copies the first command's idea.
pub trait Host {
    fn begin(&mut self) -> Result<()>;
    fn select(&mut self, request: Request) -> Result<Choice>;
    fn skip(&mut self) -> Result<()>;
    fn remember_corner_idea(&mut self) -> Result<()>;
}

/// No candidate menus, random noise, or opponent objectives are invented here.
/// The call order is significant because failed selections also consume RNG.
pub fn advance(context: Context, host: &mut impl Host) -> Result<()> {
    context.validate()?;
    host.begin()?;
    let select = |host: &mut _, finder, category| Host::select(host, Request { finder, category });
    use Category as C;
    use Finder as F;
    if let Some(moves) = context.corner_moves {
        if moves > 2. {
            if select(host, F::CornerDefend, C::CornerDefend)?.accepted() {
                return Ok(());
            }
        } else if select(host, F::CornerKick, C::CornerKick)?.accepted() {
            if moves == 0. {
                host.remember_corner_idea()?;
            }
            return Ok(());
        }
        host.skip()?;
    }
    if let Some(moves) = context.breach_moves {
        let (finder, category) = if moves > 3. {
            (F::BreachKick, C::BreachKick)
        } else {
            (F::BreachDefend, C::BreachDefend)
        };
        if select(host, finder, category)?.accepted() {
            return Ok(());
        }
        host.skip()?;
    }
    if let Some(moves) = context.out_moves {
        if moves > 1. {
            if select(host, F::OutDefend, C::OutDefend)?.accepted() {
                return Ok(());
            }
        } else {
            if select(host, F::OutSetupKick, C::OutKick)?.accepted() {
                return Ok(());
            }
            if select(host, F::OutThrow, C::OutKick)?.accepted() {
                return Ok(());
            }
        }
        host.skip()?;
    }
    if context.first_move {
        if !select(host, F::Kick, C::Kick2)?.accepted() {
            select(host, F::Isolate, C::Isolate2)?;
        }
        return Ok(());
    }
    if context.enemy_has_ball {
        if select(host, F::Capture, C::Capture)?.accepted() {
            return Ok(());
        }
    } else {
        if select(host, F::Kick, C::Kick)?.accepted() {
            return Ok(());
        }
        if select(host, F::Isolate, C::Isolate)? == Choice::Armed {
            return Ok(());
        }
        if context.out_kick {
            select(host, F::OutKick, C::OutKick)?;
            return Ok(());
        }
    }
    if context.enemy_has_ball {
        if select(host, F::Defense, C::Defense)?.accepted()
            || select(host, F::Improve, C::Improve)?.accepted()
        {
            return Ok(());
        }
    } else {
        if select(host, F::Improve, C::Improve)?.accepted() {
            return Ok(());
        }
        if !context.own_has_ball && select(host, F::IsolateOneMove, C::Isolate3)?.accepted() {
            return Ok(());
        }
        if select(host, F::Defense, C::Defense)?.accepted() {
            return Ok(());
        }
    }
    if !context.enemy_has_ball && select(host, F::Kick, C::Kick2)?.accepted() {
        return Ok(());
    }
    if context.own_keeper_has_ball && select(host, F::Isolate, C::Isolate2)?.accepted() {
        return Ok(());
    }
    if context.turn_left == 0. && select(host, F::Terminate, C::Terminate)?.accepted() {
        return Ok(());
    }
    host.skip()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Recorder {
        calls: Vec<String>,
        answer: Option<(usize, Choice)>,
        selections: usize,
        fail: bool,
    }
    impl Host for Recorder {
        fn begin(&mut self) -> Result<()> {
            self.calls.push("begin".into());
            Ok(())
        }
        fn select(&mut self, request: Request) -> Result<Choice> {
            self.calls
                .push(format!("{:?}/{:?}", request.finder, request.category));
            if self.fail {
                return Err("Native finder unavailable".into());
            }
            let i = self.selections;
            self.selections += 1;
            Ok(self
                .answer
                .filter(|(at, _)| *at == i)
                .map_or(Choice::Rejected, |(_, a)| a))
        }
        fn skip(&mut self) -> Result<()> {
            self.calls.push("skip".into());
            Ok(())
        }
        fn remember_corner_idea(&mut self) -> Result<()> {
            self.calls.push("idea".into());
            Ok(())
        }
    }
    fn record(context: Context, answer: Option<(usize, Choice)>) -> Vec<String> {
        let mut host = Recorder {
            answer,
            ..Recorder::default()
        };
        advance(context, &mut host).unwrap();
        host.calls
    }
    #[test]
    fn possession_paths_preserve_native_order() {
        assert_eq!(
            record(
                Context {
                    enemy_has_ball: true,
                    ..Context::default()
                },
                None
            ),
            [
                "begin",
                "Capture/Capture",
                "Defense/Defense",
                "Improve/Improve",
                "Terminate/Terminate",
                "skip"
            ]
        );
        assert_eq!(
            record(
                Context {
                    own_has_ball: true,
                    own_keeper_has_ball: true,
                    ..Context::default()
                },
                None
            ),
            [
                "begin",
                "Kick/Kick",
                "Isolate/Isolate",
                "Improve/Improve",
                "Defense/Defense",
                "Kick/Kick2",
                "Isolate/Isolate2",
                "Terminate/Terminate",
                "skip"
            ]
        );
        assert_eq!(
            record(
                Context {
                    turn_left: 1.,
                    ..Context::default()
                },
                None
            ),
            [
                "begin",
                "Kick/Kick",
                "Isolate/Isolate",
                "Improve/Improve",
                "IsolateOneMove/Isolate3",
                "Defense/Defense",
                "Kick/Kick2",
                "skip"
            ]
        );
    }
    #[test]
    fn unarmed_isolation_continues_but_other_acceptance_returns() {
        let context = Context {
            own_has_ball: true,
            out_kick: true,
            ..Context::default()
        };
        assert_eq!(
            record(context, Some((1, Choice::Accepted))),
            ["begin", "Kick/Kick", "Isolate/Isolate", "OutKick/OutKick"]
        );
        assert_eq!(
            record(context, Some((1, Choice::Armed))),
            ["begin", "Kick/Kick", "Isolate/Isolate"]
        );
        assert_eq!(
            record(context, Some((0, Choice::Accepted))),
            ["begin", "Kick/Kick"]
        );
    }
    #[test]
    fn kickoff_returns_after_fallback_even_when_rejected() {
        assert_eq!(
            record(
                Context {
                    first_move: true,
                    ..Context::default()
                },
                None
            ),
            ["begin", "Kick/Kick2", "Isolate/Isolate2"]
        );
        assert_eq!(
            record(
                Context {
                    first_move: true,
                    ..Context::default()
                },
                Some((0, Choice::Accepted))
            ),
            ["begin", "Kick/Kick2"]
        );
    }
    #[test]
    fn restarts_have_exact_boundaries_and_rejection_falls_through() {
        for (moves, finder) in [
            (2., "CornerKick/CornerKick"),
            (3., "CornerDefend/CornerDefend"),
        ] {
            let calls = record(
                Context {
                    corner_moves: Some(moves),
                    first_move: true,
                    ..Context::default()
                },
                None,
            );
            assert_eq!(
                calls,
                ["begin", finder, "skip", "Kick/Kick2", "Isolate/Isolate2"]
            );
        }
        for (moves, finder) in [
            (3., "BreachDefend/BreachDefend"),
            (4., "BreachKick/BreachKick"),
        ] {
            assert_eq!(
                record(
                    Context {
                        breach_moves: Some(moves),
                        ..Context::default()
                    },
                    Some((0, Choice::Accepted))
                ),
                ["begin", finder]
            );
        }
        assert_eq!(
            record(
                Context {
                    corner_moves: Some(0.),
                    ..Context::default()
                },
                Some((0, Choice::Armed))
            ),
            ["begin", "CornerKick/CornerKick", "idea"]
        );
        assert_eq!(
            record(
                Context {
                    out_moves: Some(1.),
                    ..Context::default()
                },
                Some((1, Choice::Accepted))
            ),
            ["begin", "OutSetupKick/OutKick", "OutThrow/OutKick"]
        );
        assert_eq!(
            record(
                Context {
                    out_moves: Some(2.),
                    ..Context::default()
                },
                Some((0, Choice::Accepted))
            ),
            ["begin", "OutDefend/OutDefend"]
        );
    }
    #[test]
    fn unsupported_finders_fail_without_skipping_or_falling_back() {
        let mut host = Recorder {
            fail: true,
            ..Recorder::default()
        };
        assert!(advance(Context::default(), &mut host)
            .unwrap_err()
            .contains("unavailable"));
        assert_eq!(host.calls, ["begin", "Kick/Kick"]);
    }
    #[test]
    fn inconsistent_context_is_rejected_before_host_mutation() {
        let mut host = Recorder::default();
        assert!(advance(
            Context {
                enemy_has_ball: true,
                own_has_ball: true,
                ..Context::default()
            },
            &mut host
        )
        .is_err());
        assert!(host.calls.is_empty());
    }
}
