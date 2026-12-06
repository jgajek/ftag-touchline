//! Installed trace.sort/filter_empty/sort_list4/compare_sequence. Ranking uses
//! native probability callbacks and logic_param; it never inspects future RNG.
use crate::{
    format::Result,
    native_ai_trace::Outcome,
    native_ai_values::{self as values, Category, Features},
};
pub fn kick_maximum() -> f32 {
    static VALUE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| {
        let r: serde_json::Value =
            serde_json::from_str(include_str!("../data/native-ai-ranking.json"))
                .expect("native ranking parameters");
        r["kick"]["max_value"].as_f64().unwrap() as f32
    })
}
fn penalties() -> (f32, f32) {
    static PARAMETERS: std::sync::OnceLock<(f32, f32)> = std::sync::OnceLock::new();
    *PARAMETERS.get_or_init(|| {
        let r: serde_json::Value =
            serde_json::from_str(include_str!("../data/native-ai-ranking.json"))
                .expect("native AI ranking definitions");
        (
            r["kick"]["trick_threshold"].as_f64().unwrap() as f32,
            r["kick"]["trick_fine"].as_f64().unwrap() as f32,
        )
    })
}

#[derive(Clone, Copy, Default)]
pub struct Restart {
    pub corner: bool,
    pub breach: bool,
    pub out: bool,
}
#[derive(Clone, Copy, Default)]
pub enum Kind {
    #[default]
    Ordinary,
    TrickMove,
    Isolate {
        value: f32,
        keeper: bool,
    },
}
#[derive(Clone)]
pub struct Step<T> {
    pub overrides:crate::native_ai_trace::Overrides,
    /// Identity of the actual global action object, not the command's id text.
    /// In particular avoid_trick and avoid_trick_kick are distinct objects.
    pub action: String,
    pub kind: Kind,
    pub destination: Option<[i32; 2]>,
    pub allows: Restart,
    pub payload: Option<T>,
}
#[derive(Clone, Copy)]
pub struct Context {
    pub category: Category,
    pub turn_left: f32,
    pub own_goal: [i32; 2],
    pub restart: Restart,
}
pub struct Ranked<T> {
    pub input_index: usize,
    pub value: f32,
    pub steps: Vec<Step<T>>,
    pub terminal: Option<Step<T>>,
    pub features: Option<Features>,
}
pub trait Host<T> {
    fn revert_map(&mut self) -> Result<()>;
    /// Each trace resets its projection. Missing callbacks are errors; native
    /// trace_error is reported separately so counterfactuals can skip it.
    fn trace(&mut self, plan: &[Step<T>]) -> Result<Outcome>;
    /// trace.sort resets base.trace_age after every probability trace.
    fn reset_age(&mut self) -> Result<()>;
    fn trace_error(&self) -> bool;
    fn rate(&mut self,c:Context,features:Features)->Result<f32>{values::evaluate(c.category,features,c.turn_left)}
}
fn score<T>(
    host: &mut impl Host<T>,
    plan: &[Step<T>],
    c: Context,
    line: f32,
    isolate: f32,
    counterfactual: bool,
) -> Result<Option<(f32, Features)>> {
    let traced = host.trace(plan);
    host.reset_age()?;
    let out = traced?;
    if host.trace_error() {
        if counterfactual {
            return Ok(None);
        }
        return Err("Native AI ranking trace_error".into());
    }
    if out.failed {
        return Ok(None);
    }
    let mut f = out.features;
    f.line = line;
    f.isolate = isolate;
    Ok(Some((host.rate(c,f)?, f)))
}
pub fn sort<T: Clone>(
    plans: &[Vec<Step<T>>],
    c: Context,
    host: &mut impl Host<T>,
) -> Result<Vec<Ranked<T>>> {
    if !c.turn_left.is_finite()
        || c.turn_left < 0.
        || ![0, 11].contains(&c.own_goal[0])
        || c.own_goal[1] != 3
    {
        return Err("Invalid native AI ranking context".into());
    }
    for plan in plans {
        if plan.is_empty() {
            return Err("Empty native AI candidate plan".into());
        }
        for (i, s) in plan.iter().enumerate() {
            match s.kind {
                Kind::Isolate { value, .. } if !value.is_finite() || i + 1 != plan.len() => {
                    return Err("Invalid native AI terminal isolation marker".into())
                }
                Kind::Isolate { .. } => (),
                _ if s.payload.is_none() => return Err("Missing native AI ranking command".into()),
                _ => (),
            }
        }
    }
    host.revert_map()?;
    let mut ranked = Vec::with_capacity(plans.len());
    for (input_index, source) in plans.iter().enumerate() {
        let mut steps = source.clone();
        let first = &steps[0];
        let fail = c.restart.corner && !first.allows.corner
            || c.restart.breach && !first.allows.breach
            || c.restart.out && !first.allows.out;
        let last = steps.last().unwrap();
        let mut line = last
            .destination
            .map_or(0., |p| (p[0] as f32 - c.own_goal[0] as f32).abs());
        let mut isolate = 0.;
        let terminal = if let Kind::Isolate { value, keeper } = last.kind {
            isolate = -value;
            if keeper {
                line = -line;
            }
            steps.pop()
        } else {
            None
        };
        let mut value = -100.;
        let mut features = None;
        if !fail {
            let mut have_trick = false;
            let mut without_trick = -100.;
            for (index, step) in steps.iter().enumerate() {
                if !matches!(step.kind, Kind::TrickMove) {
                    continue;
                }
                have_trick = true;
                let mut alternative = steps.clone();
                alternative.remove(index);
                if let Some((v, _)) = score(host, &alternative, c, line, isolate, true)? {
                    // Native code retains the LAST successful counterfactual,
                    // not the best of them.
                    without_trick = v;
                }
            }
            if let Some((v, f)) = score(host, &steps, c, line, isolate, false)? {
                value = v;
                features = Some(f);
                let (threshold, fine) = penalties();
                if v > 0. && have_trick && (v - without_trick).abs() < threshold {
                    value += fine;
                }
            }
        }
        ranked.push(Ranked {
            input_index,
            value,
            steps,
            terminal,
            features,
        });
    }
    sort_list4(&mut ranked);
    Ok(ranked)
}
pub fn sort_list4<T>(list: &mut [Ranked<T>]) {
    // Installed table/vector sort (0x1401bd150) swaps adjacent keys only on >.
    // A stable O(n log n) sort preserves that finite-key order, including ±0,
    // while avoiding native bubble sort's quadratic cost. See VM evidence JSON.
    list.sort_by(|a, b| {
        b.value
            .partial_cmp(&a.value)
            .expect("finite native AI rank")
    });
}
pub fn filter_empty<T>(list: &mut Vec<Ranked<T>>, minimum: f32) -> Result<()> {
    if !minimum.is_finite() {
        return Err("Invalid native AI ranking minimum".into());
    }
    list.retain(|item| item.value >= minimum);
    Ok(())
}
/// Native equivalence deliberately ignores origins, targets and player identity.
/// It compares integer score, command count, and global action-object identity.
pub fn compare_sequence<T>(a: &Ranked<T>, b: &Ranked<T>) -> bool {
    a.value.trunc() == b.value.trunc()
        && a.steps.len() == b.steps.len()
        && a.steps
            .iter()
            .zip(&b.steps)
            .all(|(a, b)| a.action == b.action)
}
/// Native filter_list4 compares adjacent retained rows, with a select-object
/// identity exemption. That sentinel is provided by the caller's native list.
/// The exempt row does not replace the comparison baseline.
pub fn filter_list4<T>(
    list: &[Ranked<T>],
    select_input_index: Option<usize>,
) -> Result<Vec<usize>> {
    if list.is_empty() {
        return Err("Empty native filter_list4 input".into());
    }
    let mut result = vec![0];
    let mut previous = 0;
    for i in 1..list.len() {
        if Some(list[i].input_index) == select_input_index {
            result.push(i);
        } else if !compare_sequence(&list[previous], &list[i]) {
            result.push(i);
            previous = i;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Mock {
        results: std::collections::VecDeque<(f32, bool, bool)>,
        traced: Vec<Vec<u8>>,
        resets: usize,
        ages: usize,
        error: bool,
    }
    impl Mock {
        fn new(results: &[(f32, bool, bool)]) -> Self {
            Self {
                results: results.iter().copied().collect(),
                traced: vec![],
                resets: 0,
                ages: 0,
                error: false,
            }
        }
    }
    impl Host<u8> for Mock {
        fn revert_map(&mut self) -> Result<()> {
            self.resets += 1;
            Ok(())
        }
        fn trace(&mut self, p: &[Step<u8>]) -> Result<Outcome> {
            self.traced
                .push(p.iter().filter_map(|s| s.payload).collect());
            let (v, failed, error) = self.results.pop_front().expect("unexpected trace");
            self.error = error;
            Ok(Outcome {
                failed,
                features: Features {
                    extra: v,
                    chance: 0.8,
                    act: 2.,
                    ..Default::default()
                },
            })
        }
        fn reset_age(&mut self) -> Result<()> {
            self.ages += 1;
            Ok(())
        }
        fn trace_error(&self) -> bool {
            self.error
        }
    }
    fn context() -> Context {
        Context {
            category: Category::Terminate,
            turn_left: 5.,
            own_goal: [0, 3],
            restart: Restart::default(),
        }
    }
    fn step(id: u8) -> Step<u8> {
        Step {
            overrides:Default::default(),
            action: format!("action_{id}"),
            kind: Kind::Ordinary,
            destination: Some([8, 3]),
            allows: Restart::default(),
            payload: Some(id),
        }
    }
    #[test]
    fn ranks_descending_keeps_ties_and_filters_at_inclusive_threshold() {
        let mut host = Mock::new(&[(12., false, false), (3., false, false), (12., false, false)]);
        let mut ranked = sort(
            &[vec![step(0)], vec![step(1)], vec![step(2)]],
            context(),
            &mut host,
        )
        .unwrap();
        assert_eq!(
            ranked.iter().map(|r| r.input_index).collect::<Vec<_>>(),
            [0, 2, 1]
        );
        assert_eq!((host.resets, host.ages), (1, 3));
        filter_empty(&mut ranked, 12.).unwrap();
        assert_eq!(ranked.len(), 2);
    }
    #[test]
    fn rejects_restart_incompatible_first_command_before_any_trace() {
        for restart in [
            Restart {
                corner: true,
                ..Default::default()
            },
            Restart {
                breach: true,
                ..Default::default()
            },
            Restart {
                out: true,
                ..Default::default()
            },
        ] {
            let mut host = Mock::new(&[(20., false, false)]);
            let a = step(0);
            let mut b = step(1);
            b.allows = restart;
            let c = Context {
                restart,
                ..context()
            };
            let ranked = sort(&[vec![a], vec![b]], c, &mut host).unwrap();
            assert_eq!(ranked[0].value, 20.);
            assert_eq!(ranked[1].value, -100.);
            assert_eq!(host.traced, [vec![1]]);
        }
    }
    #[test]
    fn isolate_terminal_is_removed_and_negates_its_value_and_keeper_line() {
        for team in 0..2 {
            for keeper in [false, true] {
                let mut end = step(1);
                end.kind = Kind::Isolate { value: 17., keeper };
                end.payload = None;
                end.destination = Some([if team == 0 { 8 } else { 3 }, 6]);
                let mut host = Mock::new(&[(0., false, false)]);
                let c = Context {
                    own_goal: [if team == 0 { 0 } else { 11 }, 3],
                    category: Category::Isolate,
                    ..context()
                };
                let r = sort(&[vec![step(0), end]], c, &mut host)
                    .unwrap()
                    .pop()
                    .unwrap();
                assert_eq!(host.traced, [vec![0]]);
                assert_eq!(r.steps.len(), 1);
                assert!(r.terminal.is_some());
                let f = r.features.unwrap();
                assert_eq!((f.line, f.isolate), (if keeper { -8. } else { 8. }, -17.));
                assert_eq!(r.value, values::evaluate(Category::Isolate, f, 5.).unwrap());
            }
        }
    }
    #[test]
    fn removes_each_trick_by_index_and_uses_last_counterfactual_for_fine() {
        let mut a = step(0);
        a.kind = Kind::TrickMove;
        let mut b = step(1);
        b.kind = Kind::TrickMove;
        let mut host = Mock::new(&[
            (30., false, false),
            (9.5, false, false),
            (10., false, false),
        ]);
        let r = sort(&[vec![a, b, step(2)]], context(), &mut host).unwrap();
        assert_eq!(host.traced, [vec![1, 2], vec![0, 2], vec![0, 1, 2]]);
        assert_eq!(r[0].value, 0.);
        assert_eq!(host.ages, 3);
    }
    #[test]
    fn trick_fine_requires_positive_value_and_strict_threshold() {
        for (baseline, full, expected) in [(9., 10., 10.), (9.5, 10., 0.), (-0.5, 0., 0.)] {
            let mut a = step(0);
            a.kind = Kind::TrickMove;
            let mut host = Mock::new(&[(baseline, false, false), (full, false, false)]);
            let r = sort(&[vec![a, step(1)]], context(), &mut host).unwrap();
            assert_eq!(r[0].value, expected);
        }
    }
    #[test]
    fn failed_counterfactual_does_not_replace_prior_success_and_main_failure_scores_minus_hundred()
    {
        let mut a = step(0);
        a.kind = Kind::TrickMove;
        let mut b = step(1);
        b.kind = Kind::TrickMove;
        let mut host = Mock::new(&[(9.5, false, false), (55., true, false), (10., false, false)]);
        assert_eq!(
            sort(&[vec![a, b]], context(), &mut host).unwrap()[0].value,
            0.
        );
        let mut host = Mock::new(&[(200., true, false)]);
        let r = sort(&[vec![step(0)]], context(), &mut host).unwrap();
        assert_eq!(r[0].value, -100.);
        assert!(r[0].features.is_none());
    }
    #[test]
    fn native_counterfactual_trace_error_is_skipped_but_main_trace_error_is_fatal() {
        let mut a = step(0);
        a.kind = Kind::TrickMove;
        let mut host = Mock::new(&[(9.5, false, true), (10., false, false)]);
        assert_eq!(
            sort(&[vec![a, step(1)]], context(), &mut host).unwrap()[0].value,
            10.
        );
        let mut host = Mock::new(&[(10., false, true)]);
        assert!(sort(&[vec![step(0)]], context(), &mut host).is_err());
        assert_eq!(host.ages, 1);
    }
    #[test]
    fn sequence_equivalence_ignores_positions_but_compares_global_identity_and_truncated_score() {
        let row = |v, s| Ranked {
            input_index: 0,
            value: v,
            steps: vec![s],
            terminal: None,
            features: None,
        };
        let a = row(10.1, step(0));
        let mut moved = step(0);
        moved.destination = Some([2, 6]);
        moved.payload = Some(99);
        assert!(compare_sequence(&a, &row(10.9, moved)));
        assert!(!compare_sequence(&a, &row(10.1, step(1))));
        assert!(!compare_sequence(&a, &row(11., step(0))));
        assert!(compare_sequence(&row(-0.9, step(0)), &row(0., step(0))));
    }
    #[test]
    fn filter_list4_exempts_select_identity_without_replacing_previous_retained_baseline() {
        let mut rows = vec![];
        for (i, v, action) in [
            (0, 10.9, 0),
            (1, 10.5, 1),
            (2, 10.1, 0),
            (3, 9., 0),
            (4, 8., 1),
            (5, 8., 1),
        ] {
            rows.push(Ranked {
                input_index: i,
                value: v,
                steps: vec![step(action)],
                terminal: None,
                features: None,
            });
        }
        assert_eq!(filter_list4(&rows, Some(1)).unwrap(), [0, 1, 3, 4]);
        assert!(filter_list4::<u8>(&[], None).is_err());
    }
    #[test]
    fn malformed_plans_are_rejected_before_map_callbacks() {
        let mut host = Mock::new(&[]);
        assert!(sort(&[vec![]], context(), &mut host).is_err());
        let mut s = step(0);
        s.kind = Kind::Isolate {
            value: f32::NAN,
            keeper: false,
        };
        assert!(sort(&[vec![s]], context(), &mut host).is_err());
        assert_eq!(host.resets, 0);
    }
}
