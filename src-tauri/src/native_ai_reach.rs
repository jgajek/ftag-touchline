//! Installed ai/reach.find and expand. This is the native probability reach
//! map, not the human recommender's perfect-RNG beam search. Action enumerators
//! must be supplied in native merge.filter_action order; missing enumerators
//! are errors. This module alone does not make the full native policy runnable.
use crate::{
    draw_forecast::Generator,
    format::Result,
    native_ai_map::{position, Map, Move},
};

#[derive(Clone, Debug)]
pub struct Command<T> {
    pub destination: [i32; 2],
    pub chance: f32,
    pub bonus: f32,
    pub payload: T,
    /// Native expand_pass annotates move.man with the receiving player object.
    pub receiver: Option<usize>,
}
#[derive(Clone, Debug)]
pub struct Path<T> {
    pub commands: Vec<Command<T>>,
    /// Native rmap uses percent units, not a fraction.
    pub value: f32,
}
pub struct Reach<T> {
    pub values: [[f32; 7]; 12],
    pub plans: Vec<Vec<Option<Path<T>>>>,
    pub raw: Vec<u32>,
}
impl<T> Reach<T> {
    /// merge.find_join_map accepts only the exact requested command count.
    /// A shorter best route is not expanded into an alternative longer route.
    pub fn join_exact(&self, point: [i32; 2], depth: usize) -> Result<Option<&Path<T>>> {
        if !valid(point) {
            return Err("Invalid native reach join point".into());
        }
        Ok(self.plans[point[0] as usize][point[1] as usize]
            .as_ref()
            .filter(|p| p.commands.len() == depth))
    }
}
/// The native list includes bonus moves and skills. A host must never silently
/// omit an unported action and return a smaller list as though it were complete.
pub trait Host<T> {
    fn enumerate(
        &mut self,
        map: &Map,
        actor: usize,
        ball: bool,
        fast: bool,
        depth: usize,
    ) -> Result<Vec<Command<T>>>;
}
#[derive(Clone, Copy, Default)]
pub struct PassContext {
    pub first_move: bool,
    pub out_kick: bool,
    pub corner_kick: bool,
    pub maximum: Option<[i32; 2]>,
    pub restricted_receiver: Option<usize>,
}
/// Native pass_list in action order and team-list receiver order, followed by
/// pass_forward and its ordered offsets. first/out/corner flags filter actions
/// before joining. maximum restricts receiver position, not delivery position.
pub trait PassHost<T>: Host<T> {
    fn passes(
        &mut self,
        map: &Map,
        source: usize,
        depth: usize,
        context: PassContext,
    ) -> Result<Vec<Command<T>>>;
    /// reach.trace_plan: ordinary passes move nobody; pass_forward relocates
    /// the receiver; ball movement relocates the actor and displaces occupants.
    fn project(&mut self, map: &mut Map, source: usize, command: &Command<T>) -> Result<()>;
}
/// trace_plan_result reads the starting map occupant, then the last explicit
/// move.man annotation. Movement commands do not infer a new recipient.
pub fn trace_plan_result<T>(
    map: &Map,
    plan: &[Command<T>],
    point: [i32; 2],
) -> Result<Option<usize>> {
    let mut recipient = map.at(point);
    for command in plan {
        if let Some(receiver) = command.receiver {
            if receiver >= map.players.len() {
                return Err("Invalid native reach recipient identity".into());
            }
            recipient = Some(receiver);
        }
    }
    Ok(recipient)
}

/// One native random comparison per enumerated item, even if rejected. The
/// frontier retains insertion order when a later route replaces the same tile.
fn insert<T: Clone>(
    out: &mut Reach<T>,
    next: Option<&mut Vec<([i32; 2], Path<T>)>>,
    prefix: &Path<T>,
    command: Command<T>,
    rng: &mut Generator,
) -> Result<()> {
    let p = command.destination;
    if !valid(p) || !command.chance.is_finite() || !command.bonus.is_finite() {
        return Err("Invalid native reach enumerator result".into());
    }
    let noise = (1. - 1. / 16.) + rng.float(1. / 8., &mut out.raw);
    let value = prefix.value * command.chance;
    if !value.is_finite() {
        return Err("Native reach probability overflow".into());
    }
    let (x, y) = (p[0] as usize, p[1] as usize);
    if out.values[x][y] >= value * noise {
        return Ok(());
    }
    let mut path = prefix.clone();
    path.commands.push(command);
    path.value = value;
    out.values[x][y] = value;
    out.plans[x][y] = Some(path.clone());
    if let Some(next) = next {
        if let Some(existing) = next.iter_mut().find(|v| v.0 == p) {
            existing.1 = path;
        } else {
            next.push((p, path));
        }
    }
    Ok(())
}
fn empty<T: Clone>() -> Reach<T> {
    Reach {
        values: [[0.; 7]; 12],
        plans: vec![vec![None; 7]; 12],
        raw: vec![],
    }
}
fn remaining<T>(prefix: &Path<T>, mut points: f32) -> f32 {
    for command in &prefix.commands {
        if points == 0. {
            break;
        }
        points = (points - 1.) + command.bonus;
    }
    points
}
fn expand<T: Clone>(
    out: &mut Reach<T>,
    next: Option<&mut Vec<([i32; 2], Path<T>)>>,
    map: &Map,
    actor: usize,
    ball: bool,
    level: usize,
    points: f32,
    prefix: &Path<T>,
    rng: &mut Generator,
    host: &mut impl Host<T>,
) -> Result<()> {
    let fast = remaining(prefix, points) == 0.;
    if fast && !ball {
        return Ok(());
    }
    let commands = host.enumerate(map, actor, ball, fast, level)?;
    let mut next = next;
    for command in commands {
        insert(out, next.as_deref_mut(), prefix, command, rng)?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub struct PassSearch {
    pub source: usize,
    pub receiver: usize,
    pub depth: usize,
    /// Native optional depth argument; distinguishes initial kickoff joins.
    pub route_depth: usize,
    pub points: f32,
    pub first_move: bool,
    pub out_kick: bool,
    pub corner_kick: bool,
    pub maximum: Option<[i32; 2]>,
    pub force_move: bool,
}

/// Installed reach.find_pass deliberately expands at most two layers. The
/// source's next3 allocation is guarded by `find_depth > 2 && 0`; treating it
/// as a general BFS changes candidate sets and all subsequent private RNG.
pub fn find_pass<T: Clone>(
    map: &Map,
    c: PassSearch,
    rng: &mut Generator,
    host: &mut impl PassHost<T>,
) -> Result<Reach<T>> {
    rng.validate()?;
    if !c.points.is_finite()
        || c.receiver >= map.players.len()
        || c.maximum.is_some_and(|p| !valid(p))
    {
        return Err("Invalid native pass reach context".into());
    }
    let origin = position(
        &map.players
            .get(c.source)
            .ok_or("Missing native pass reach source")?
            .values,
    )?;
    let initial = Path {
        commands: vec![],
        value: 100.,
    };
    let mut out = empty();
    if !c.out_kick {
        if !valid(origin) {
            return Err("Native pass reach source is outside the field".into());
        }
        out.values[origin[0] as usize][origin[1] as usize] = 100.;
        out.plans[origin[0] as usize][origin[1] as usize] = Some(initial.clone());
    }
    if c.depth == 0 {
        return Ok(out);
    }
    let mut next_rng = rng.clone();
    let mut frontier = vec![];
    let first_move = c.first_move && c.route_depth == 0;
    let sweeper = map.opposing_sweeper()?;
    if !first_move && !c.out_kick {
        expand(
            &mut out,
            (c.depth > 1).then_some(&mut frontier),
            map,
            c.source,
            true,
            0,
            c.points,
            &initial,
            &mut next_rng,
            host,
        )?;
    }
    if !c.force_move {
        let context = PassContext {
            first_move: c.first_move,
            out_kick: c.out_kick,
            corner_kick: c.corner_kick,
            maximum: c.maximum,
            restricted_receiver: (c.depth == 1).then_some(c.receiver),
        };
        for command in host.passes(map, c.source, 0, context)? {
            insert(
                &mut out,
                (c.depth > 1).then_some(&mut frontier),
                &initial,
                command,
                &mut next_rng,
            )?;
        }
    }
    for (p, prefix) in frontier {
        let mut board = map.clone();
        for command in &prefix.commands {
            host.project(&mut board, c.source, command)?;
        }
        board.update()?;
        if let Some(sw) = sweeper {
            board.trace_sweeper(sw, p)?;
            board.update()?;
        }
        let source = board
            .at(p)
            .ok_or("Native pass reach has no projected carrier")?;
        let restricted_receiver = (c.depth == 2).then_some(c.receiver);
        if restricted_receiver.is_none() || restricted_receiver == Some(source) {
            expand(
                &mut out,
                None,
                &board,
                source,
                true,
                1,
                c.points,
                &prefix,
                &mut next_rng,
                host,
            )?;
        }
        let context = PassContext {
            maximum: c.maximum,
            restricted_receiver,
            ..Default::default()
        };
        for command in host.passes(&board, source, 1, context)? {
            insert(&mut out, None, &prefix, command, &mut next_rng)?;
        }
    }
    *rng = next_rng;
    Ok(out)
}
fn valid(p: [i32; 2]) -> bool {
    (0..12).contains(&p[0]) && (0..7).contains(&p[1])
}
/// reach.trace_move swaps an occupied target back to the actor's original
/// square and disables it. reach.find projects straight to each frontier
/// destination; it does NOT execute every command in the stored path.
pub fn project_actor(map: &mut Map, actor: usize, destination: [i32; 2]) -> Result<usize> {
    if !valid(destination) {
        return Err("Invalid native reach projection destination".into());
    }
    let man = map.players.get(actor).ok_or("Missing native reach actor")?;
    let origin = position(&man.values)?;
    let other = map.at(destination);
    map.queue(Move::new(actor, origin, destination, true))?;
    if let Some(other) = other {
        map.queue(Move::new(other, destination, origin, false))?;
    }
    map.update()?;
    Ok(1 + usize::from(other.is_some()))
}

/// Return a reach map without changing the input board. Private AI RNG is
/// committed only after a successful find; a missing callback invalidates the
/// whole forecast rather than leaving a partially advanced usable result.
pub fn find<T: Clone>(
    map: &Map,
    actor: usize,
    ball: bool,
    depth: usize,
    points: f32,
    rng: &mut Generator,
    host: &mut impl Host<T>,
) -> Result<Reach<T>> {
    rng.validate()?;
    // Native projected budgets can be negative after reserving a shot/pass.
    // Only exact zero selects fast/exhausted behavior in trace.plan_stat.
    if !points.is_finite() {
        return Err("Invalid native reach action points".into());
    }
    let origin = position(
        &map.players
            .get(actor)
            .ok_or("Missing native reach actor")?
            .values,
    )?;
    if !valid(origin) {
        return Err("Native reach actor is outside the field".into());
    }
    let mut next_rng = rng.clone();
    let mut out = Reach {
        values: [[0.; 7]; 12],
        plans: vec![vec![None; 7]; 12],
        raw: vec![],
    };
    let initial = Path {
        commands: vec![],
        value: 100.,
    };
    out.values[origin[0] as usize][origin[1] as usize] = 100.;
    out.plans[origin[0] as usize][origin[1] as usize] = Some(initial.clone());
    if depth == 0 {
        return Ok(out);
    }
    let sweeper = if ball { map.opposing_sweeper()? } else { None };
    let mut frontier = vec![(origin, initial)];
    for level in 0..depth.min(3) {
        let mut next: Vec<([i32; 2], Path<T>)> = vec![];
        for (p, prefix) in frontier {
            if level > 0 && [0, 11].contains(&p[0]) {
                continue;
            }
            let mut board = map.clone();
            if level > 0 {
                project_actor(&mut board, actor, p)?;
                if let Some(sw) = sweeper {
                    board.trace_sweeper(sw, p)?;
                    board.update()?;
                }
            }
            // All reach.find commands are movement commands. plan_stat skips
            // select/isolate markers, which cannot occur in this find's paths.
            expand(
                &mut out,
                (level + 1 < depth.min(3)).then_some(&mut next),
                &board,
                actor,
                ball,
                level,
                points,
                &prefix,
                &mut next_rng,
                host,
            )?;
        }
        frontier = next;
        if frontier.is_empty() {
            break;
        }
    }
    *rng = next_rng;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{native_ai_map::Man, roster::Value};
    fn map() -> Map {
        let mut players = vec![];
        for (i, p) in [[3, 3], [4, 3]].into_iter().enumerate() {
            let team = i as u8;
            let mut values = crate::field_player::create(0, team).unwrap();
            values
                .put("p", Value::Vector(p.map(|v| v as f32).to_vec()))
                .unwrap();
            values.put("class", Value::Text("cm".into())).unwrap();
            values.put("on", Value::Number(1.)).unwrap();
            for key in ["prec", "pass", "atak", "cont"] {
                values
                    .member_mut("param")
                    .unwrap()
                    .put(key, Value::Number(1.))
                    .unwrap();
            }

            players.push(Man {
                field_id: team as u32 * 100 + 1,
                values: values.into(),
            });
        }
        Map::new(players, 0).unwrap()
    }
    fn command(destination: [i32; 2], chance: f32, bonus: f32) -> Command<()> {
        Command {
            destination,
            chance,
            bonus,
            payload: (),
            receiver: None,
        }
    }
    struct Graph {
        calls: Vec<([i32; 2], bool, usize)>,
        fail: bool,
    }
    impl Host<()> for Graph {
        fn enumerate(
            &mut self,
            map: &Map,
            actor: usize,
            _ball: bool,
            fast: bool,
            depth: usize,
        ) -> Result<Vec<Command<()>>> {
            let p = position(&map.players[actor].values)?;
            self.calls.push((p, fast, depth));
            if self.fail && depth == 1 {
                return Err("Unported native enumerator".into());
            }
            Ok(match depth {
                0 => vec![
                    command([4, 3], 0.5, 0.),
                    command([4, 4], 0.8, 0.),
                    command([3, 3], 0., 0.),
                ],
                1 => vec![command([5, 3], 0.5, 1.)],
                _ => vec![],
            })
        }
    }
    #[test]
    fn ordered_native_expansion_preserves_best_path_draws_and_original_map() {
        let map = map();
        let before = serde_json::to_value(&map).unwrap();
        let mut rng = Generator::from_native_seed(23);
        let mut host = Graph {
            calls: vec![],
            fail: false,
        };
        let out = find(&map, 0, true, 3, 1., &mut rng, &mut host).unwrap();
        assert_eq!(out.values[5][3], 40.);
        assert_eq!(
            out.plans[5][3].as_ref().unwrap().commands[0].destination,
            [4, 4]
        );
        assert_eq!(out.raw.len(), 5); // Includes rejected zero-chance origin.
        assert_eq!(rng.index, 5);
        assert_eq!(
            host.calls,
            vec![
                ([3, 3], false, 0),
                ([4, 3], true, 1),
                ([4, 4], true, 1),
                ([5, 3], true, 2)
            ]
        );
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn occupied_projection_disables_displaced_player_and_reverts_exactly() {
        let mut map = map();
        let before = serde_json::to_value(&map).unwrap();
        assert_eq!(project_actor(&mut map, 0, [4, 3]).unwrap(), 2);
        assert_eq!(map.at([4, 3]), Some(0));
        assert_eq!(map.at([3, 3]), Some(1));
        assert!(!map.players[1].values.required("on").unwrap().truthy());
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn projection_keeps_native_self_occupancy_semantics_for_cyclic_routes() {
        let mut map = map();
        let before = serde_json::to_value(&map).unwrap();
        // reach.trace_move does not special-case a noisy cyclic route that
        // returns to the original square: its second command disables itself.
        assert_eq!(project_actor(&mut map, 0, [3, 3]).unwrap(), 2);
        assert!(!map.players[0].values.required("on").unwrap().truthy());
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn missing_callbacks_never_return_an_incomplete_native_map_or_commit_rng() {
        let map = map();
        let mut rng = Generator::from_native_seed(4);
        let before = serde_json::to_value(&rng).unwrap();
        let mut host = Graph {
            calls: vec![],
            fail: true,
        };
        let err = find(&map, 0, true, 2, 3., &mut rng, &mut host)
            .err()
            .unwrap();
        assert_eq!(err, "Unported native enumerator");
        assert_eq!(serde_json::to_value(&rng).unwrap(), before);
    }
    #[test]
    fn exhausted_off_ball_paths_stop_but_ball_paths_request_the_fast_list() {
        let map = map();
        let mut rng = Generator::from_native_seed(4);
        let mut host = Graph {
            calls: vec![],
            fail: false,
        };
        let out = find(&map, 0, false, 3, 1., &mut rng, &mut host).unwrap();
        assert_eq!(host.calls.len(), 1);
        assert_eq!(out.values[5][3], 0.);
    }

    struct Passing {
        calls: Vec<(usize, usize, bool)>,
    }
    impl Host<bool> for Passing {
        fn enumerate(
            &mut self,
            map: &Map,
            actor: usize,
            _ball: bool,
            _fast: bool,
            depth: usize,
        ) -> Result<Vec<Command<bool>>> {
            self.calls.push((actor, depth, false));
            let p = position(&map.players[actor].values)?;
            Ok(vec![Command {
                destination: [p[0] + 1, p[1]],
                chance: 1.,
                bonus: 0.,
                payload: true,
                receiver: None,
            }])
        }
    }
    impl PassHost<bool> for Passing {
        fn passes(
            &mut self,
            map: &Map,
            source: usize,
            depth: usize,
            context: PassContext,
        ) -> Result<Vec<Command<bool>>> {
            self.calls.push((source, depth, context.first_move));
            let receiver = 1 - source;
            if context.restricted_receiver.is_some_and(|i| i != receiver) {
                return Ok(vec![]);
            }
            Ok(vec![Command {
                destination: position(&map.players[receiver].values)?,
                chance: 0.8,
                bonus: 0.,
                payload: false,
                receiver: Some(receiver),
            }])
        }
        fn project(&mut self, map: &mut Map, source: usize, command: &Command<bool>) -> Result<()> {
            if command.payload {
                project_actor(map, source, command.destination)?;
            }
            Ok(())
        }
    }
    fn pass_map() -> Map {
        let mut first = map().players.remove(0);
        let mut second = first.clone();
        first.field_id = 1;
        second.field_id = 2;
        second.values.put("p", Value::Vector(vec![5., 3.])).unwrap();
        Map::new(vec![first, second], 0).unwrap()
    }
    fn pass_context(depth: usize) -> PassSearch {
        PassSearch {
            source: 0,
            receiver: 1,
            depth,
            route_depth: 0,
            points: 3.,
            first_move: true,
            out_kick: false,
            corner_kick: false,
            maximum: None,
            force_move: false,
        }
    }
    #[test]
    fn kickoff_pass_reach_projects_receiver_and_keeps_the_two_layer_native_limit() {
        let map = pass_map();
        let before = serde_json::to_value(&map).unwrap();
        let mut rng = Generator::from_native_seed(12);
        let mut host = Passing { calls: vec![] };
        let out = find_pass(&map, pass_context(3), &mut rng, &mut host).unwrap();
        assert_eq!(host.calls, vec![(0, 0, true), (1, 1, false), (1, 1, false)]);
        assert_eq!(out.values[6][3], 80.);
        assert_eq!(out.plans[6][3].as_ref().unwrap().commands.len(), 2);
        assert_eq!(out.values[7][3], 0.); // No third layer in installed find_pass.
        assert_eq!(out.raw.len(), 3); // Includes rejected pass back to the origin.
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn kickoff_restricted_receiver_and_force_move_do_not_invent_legal_actions() {
        let map = pass_map();
        let mut rng = Generator::from_native_seed(12);
        let mut host = Passing { calls: vec![] };
        let mut context = pass_context(1);
        context.receiver = 0;
        let out = find_pass(&map, context, &mut rng, &mut host).unwrap();
        assert_eq!(out.raw.len(), 0);
        assert_eq!(out.values[5][3], 0.);
        host.calls.clear();
        context.force_move = true;
        find_pass(&map, context, &mut rng, &mut host).unwrap();
        assert!(host.calls.is_empty()); // Kickoff cannot substitute a carry.
    }
    #[test]
    fn outer_route_depth_does_not_override_expand_pass_own_depth_flags() {
        let map = pass_map();
        let mut rng = Generator::from_native_seed(12);
        let mut host = Passing { calls: vec![] };
        let mut context = pass_context(1);
        context.route_depth = 1;
        find_pass(&map, context, &mut rng, &mut host).unwrap();
        // Native find_pass's optional depth enables the initial movement
        // expansion. expand_pass separately receives depth=0 and still sees
        // the kickoff flag. Conflating those two variables changes the policy.
        assert_eq!(host.calls, vec![(0, 0, false), (0, 0, true)]);
    }
    #[test]
    fn negative_projected_budget_keeps_normal_off_ball_expansion_and_private_draws() {
        let map = map();
        let mut rng = Generator::from_native_seed(23);
        let mut host = Graph {
            calls: vec![],
            fail: false,
        };
        let negative = find(&map, 0, false, 2, -1., &mut rng, &mut host).unwrap();
        assert_eq!(negative.raw.len(), 5);
        assert_eq!(host.calls.len(), 3);
        assert!(host.calls.iter().all(|(_, fast, _)| !fast));
        host.calls.clear();
        assert!(find(&map, 0, false, 2, 0., &mut rng, &mut host)
            .unwrap()
            .raw
            .is_empty());
        assert!(host.calls.is_empty());
    }
    #[test]
    fn trace_result_uses_last_explicit_recipient_and_preserves_it_through_carries() {
        let map = pass_map();
        let command = |receiver| Command {
            destination: [6, 3],
            chance: 1.,
            bonus: 0.,
            payload: (),
            receiver,
        };
        assert_eq!(trace_plan_result::<()>(&map, &[], [5, 3]).unwrap(), Some(1));
        assert_eq!(
            trace_plan_result(&map, &[command(Some(1)), command(None)], [3, 3]).unwrap(),
            Some(1)
        );
        assert_eq!(
            trace_plan_result(&map, &[command(Some(1)), command(Some(0))], [6, 3]).unwrap(),
            Some(0)
        );
        assert!(trace_plan_result(&map, &[command(Some(2))], [6, 3]).is_err());
    }
}
