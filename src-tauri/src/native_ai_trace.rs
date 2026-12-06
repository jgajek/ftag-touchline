//! Native trace.plan_stat and trace.trace_plan aggregation. Action-specific
//! probability/map callbacks are supplied by the native candidate-generation host.
//! This is probability tracing, not seeded execution of a proposed match action.
use crate::{format::Result, native_ai_values::Features};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    Isolate,
    Link,
    Select,
    Pressing,
    Capture,
    CornerCover,
    Move,
    Kick,
    #[default]
    Other,
}
#[derive(Clone, Debug)]
pub struct Command {
    pub kind: Kind,
    pub id: String,
    pub chance: f32,
    pub bonus: f32,
    pub free: f32,
    pub project: bool,
    pub extra: f32,
    pub defense: f32,
    pub kick: f32,
    pub bounce: f32,
    pub ball_position: Option<[f32; 2]>,
}
/// Fields which native planning helpers attach to an existing action object.
#[derive(Clone,Copy,Debug,Default)]
pub struct Overrides{pub extra:Option<f32>,pub defense:Option<f32>,pub project:Option<bool>,pub bonus:Option<f32>,pub chance:Option<f32>}
impl Overrides{
    pub fn apply(self,command:&mut Command)->Result<()>{
        if self.extra.is_some_and(|v|!v.is_finite()) || self.defense.is_some_and(|v|!v.is_finite()) || self.bonus.is_some_and(|v|!v.is_finite()) || self.chance.is_some_and(|v|!v.is_finite()){
            return Err("Invalid native planning action annotation".into());
        }
        if let Some(v)=self.extra{command.extra=v;}
        if let Some(v)=self.defense{command.defense=v;}
        if let Some(v)=self.project{command.project=v;}
        if let Some(v)=self.bonus{command.bonus=v;}
        if let Some(v)=self.chance{command.chance=v;}
        Ok(())
    }
}
impl Default for Command {
    fn default() -> Self {
        Self {
            kind: Kind::Other,
            id: String::new(),
            chance: 1.,
            bonus: 0.,
            free: 0.,
            project: false,
            extra: 0.,
            defense: 0.,
            kick: 0.,
            bounce: 0.,
            ball_position: None,
        }
    }
}
impl Command {
    fn validate(&self) -> Result<()> {
        if [
            self.chance,
            self.bonus,
            self.free,
            self.extra,
            self.defense,
            self.kick,
            self.bounce,
        ]
        .into_iter()
        .chain(self.ball_position.into_iter().flatten())
        .any(|v| !v.is_finite())
        {
            return Err("Non-finite native AI trace command".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy)]
pub struct Context {
    pub points: f32,
    pub ball_position: [f32; 2],
    pub capture_pressing: f32,
}
pub trait Host {
    /// Revert the temporary projected map, then find the opposing sweeper.
    fn reset(&mut self) -> Result<()>;
    /// Native update_map_param; trace_sw if present; update_map_param again.
    fn advance_map(&mut self, ball_position: [f32; 2]) -> Result<()>;
    /// Add the select command's virtual move to the map without its trace callback.
    fn select(&mut self, index: usize) -> Result<()>;
    /// Run the actual command trace callback at base.trace_age = age. A negative
    /// chance or trace_error rejects the plan. Missing callbacks must be errors.
    fn trace(&mut self, index: usize, age: f32, command: &mut Command) -> Result<()>;
    fn trace_error(&self) -> bool;
}
#[derive(Clone, Copy)]
pub struct Outcome {
    pub failed: bool,
    pub features: Features,
}

/// plan_stat stops at the first exhausted-point command even if it is projected.
/// Select/isolate markers are skipped here, but not by trace_plan's point guard.
pub fn plan_stat(plan: &[Command], points: f32) -> Result<bool> {
    Ok(plan_budget(plan, points)?.failed)
}
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub remaining: f32,
    pub failed: bool,
}
pub fn plan_budget(plan: &[Command], mut points: f32) -> Result<Budget> {
    // Native projected budgets may be negative. Its test is act == 0, not <= 0.
    if !points.is_finite() {
        return Err("Invalid native AI trace points".into());
    }
    for item in plan {
        item.validate()?;
        if matches!(item.kind, Kind::Select | Kind::Isolate) {
            continue;
        }
        if points == 0. {
            return Ok(Budget {
                remaining: points,
                failed: !item.project,
            });
        }
        points = (points - 1.) + item.bonus;
    }
    Ok(Budget {
        remaining: points,
        failed: false,
    })
}

pub fn trace_plan(plan: &mut [Command], context: Context, host: &mut impl Host) -> Result<Outcome> {
    if context.ball_position.iter().any(|v| !v.is_finite()) || !context.capture_pressing.is_finite()
    {
        return Err("Invalid native AI trace context".into());
    }
    let mut out = Outcome {
        failed: plan_stat(plan, context.points)?,
        features: Features {
            chance: 1.,
            ..Default::default()
        },
    };
    if out.failed {
        return Ok(out);
    }
    host.reset()?;
    out.features.act = context.points;
    let mut ball_position = context.ball_position;
    let mut age = 0.;
    let mut pressing = 0.;
    let mut lofted_pass = false;
    for (index, item) in plan.iter_mut().enumerate() {
        if out.features.act == 0. {
            out.failed = !item.project;
            return Ok(out);
        }
        if index > 0 {
            host.advance_map(ball_position)?;
        }
        if item.kind == Kind::Isolate {
            continue;
        }
        if item.kind == Kind::Link {
            out.failed = true;
            return Ok(out);
        }
        if item.kind == Kind::Select {
            host.select(index)?;
        } else {
            host.trace(index, age, item)?;
        }
        item.validate()?;
        if item.chance < 0. || host.trace_error() {
            out.failed = true;
            return Ok(out);
        }
        if item.id == "lofted_pass" {
            lofted_pass = true;
        }
        if item.id == "aim_kick" && lofted_pass {
            out.failed = true;
            return Ok(out);
        }
        match item.kind {
            Kind::Pressing => {
                pressing += 1.;
                out.features.extra += item.extra;
            }
            Kind::Capture => {
                out.features.extra += pressing * context.capture_pressing;
                out.features.extra += item.extra;
            }
            Kind::CornerCover | Kind::Select | Kind::Move => out.features.extra += item.extra,
            _ => (),
        }
        if item.kind == Kind::Kick {
            out.features.kick = item.chance;
            out.features.bounce = item.bounce;
        } else {
            out.features.chance *= item.chance;
        }
        if let Some(p) = item.ball_position {
            ball_position = p;
        }
        out.features.act = (out.features.act - 1.) + item.bonus;
        age = (age + 1.) - item.free;
        out.features.defense += item.defense;
        out.features.kick += item.kick;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negative_projected_budget_is_not_the_native_exact_zero_boundary() {
        let commands = [Command::default(), Command::default()];
        assert!(!plan_stat(&commands, -1.).unwrap());
        assert!(plan_stat(&commands, 0.).unwrap());
        assert!(plan_stat(&commands, f32::NAN).is_err());
    }
    #[derive(Default)]
    struct Map {
        resets: usize,
        traced: Vec<(usize, f32)>,
        updates: Vec<[f32; 2]>,
        selects: Vec<usize>,
        error: bool,
        negative: bool,
    }
    impl Host for Map {
        fn reset(&mut self) -> Result<()> {
            self.resets += 1;
            Ok(())
        }
        fn advance_map(&mut self, p: [f32; 2]) -> Result<()> {
            self.updates.push(p);
            Ok(())
        }
        fn select(&mut self, i: usize) -> Result<()> {
            self.selects.push(i);
            Ok(())
        }
        fn trace(&mut self, i: usize, age: f32, item: &mut Command) -> Result<()> {
            self.traced.push((i, age));
            if self.negative {
                item.chance = -1.;
            }
            Ok(())
        }
        fn trace_error(&self) -> bool {
            self.error
        }
    }
    fn context(points: f32) -> Context {
        Context {
            points,
            ball_position: [2., 3.],
            capture_pressing: 4.,
        }
    }
    #[test]
    fn chance_kick_and_pressing_accumulate_in_native_order() {
        let mut plan = vec![
            Command {
                kind: Kind::Pressing,
                chance: 0.5,
                extra: 2.,
                free: 1.,
                ..Default::default()
            },
            Command {
                kind: Kind::Capture,
                chance: 0.5,
                extra: 3.,
                defense: 2.,
                ball_position: Some([5., 6.]),
                ..Default::default()
            },
            Command {
                kind: Kind::Kick,
                chance: 0.75,
                bounce: 1.,
                kick: 0.1,
                ..Default::default()
            },
        ];
        let mut map = Map::default();
        let r = trace_plan(&mut plan, context(3.), &mut map).unwrap();
        assert!(!r.failed);
        assert_eq!(r.features.chance, 0.25);
        assert_eq!(r.features.kick, 0.85);
        assert_eq!(r.features.extra, 9.);
        assert_eq!(r.features.defense, 2.);
        assert_eq!(r.features.act, 0.);
        assert_eq!(r.features.bounce, 1.);
        assert_eq!(map.traced, [(0, 0.), (1, 0.), (2, 1.)]);
        assert_eq!(map.updates, [[2., 3.], [5., 6.]]);
    }
    #[test]
    fn projections_stop_without_executing_future_commands() {
        let mut plan = vec![
            Command::default(),
            Command {
                project: true,
                ..Default::default()
            },
            Command::default(),
        ];
        assert!(!plan_stat(&plan, 1.).unwrap());
        let mut map = Map::default();
        let r = trace_plan(&mut plan, context(1.), &mut map).unwrap();
        assert!(!r.failed);
        assert_eq!(map.traced, [(0, 0.)]);
        assert_eq!(r.features.act, 0.);
        plan[1].project = false;
        let mut map = Map::default();
        assert!(trace_plan(&mut plan, context(1.), &mut map).unwrap().failed);
        assert_eq!(map.resets, 0);
    }
    #[test]
    fn select_has_map_effect_and_spends_points_but_isolate_does_not() {
        let mut plan = vec![
            Command {
                kind: Kind::Isolate,
                ..Default::default()
            },
            Command {
                kind: Kind::Select,
                bonus: 1.,
                ..Default::default()
            },
            Command::default(),
        ];
        let mut map = Map::default();
        let r = trace_plan(&mut plan, context(1.), &mut map).unwrap();
        assert!(!r.failed);
        assert_eq!(map.selects, [1]);
        assert_eq!(map.traced, [(2, 1.)]);
        assert_eq!(r.features.act, 0.);
    }
    #[test]
    fn lofted_pass_cannot_be_followed_by_precision_shot() {
        let mut plan = vec![
            Command {
                id: "lofted_pass".into(),
                ..Default::default()
            },
            Command {
                id: "aim_kick".into(),
                kind: Kind::Kick,
                ..Default::default()
            },
        ];
        assert!(
            trace_plan(&mut plan, context(2.), &mut Map::default())
                .unwrap()
                .failed
        );
        plan[1].id = "strong_kick".into();
        assert!(
            !trace_plan(&mut plan, context(2.), &mut Map::default())
                .unwrap()
                .failed
        );
    }
    #[test]
    fn bad_trace_and_unresolved_links_reject_the_plan() {
        for map in [
            Map {
                error: true,
                ..Default::default()
            },
            Map {
                negative: true,
                ..Default::default()
            },
        ] {
            assert!(
                trace_plan(&mut [Command::default()], context(1.), &mut { map })
                    .unwrap()
                    .failed
            );
        }
        let mut map = Map::default();
        assert!(
            trace_plan(
                &mut [Command {
                    kind: Kind::Link,
                    ..Default::default()
                }],
                context(1.),
                &mut map
            )
            .unwrap()
            .failed
        );
        assert!(map.traced.is_empty());
    }
}
