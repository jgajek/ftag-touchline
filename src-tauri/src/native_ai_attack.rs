//! Native kick origins and process_man, including both process_man2 delivery
//! branches, process_man3 and loose-ball pickup. Full kick.find still needs
//! crossing and final finder selection.
use crate::{
    format::Result,
    native_ai_map::{attributes, position, Map},
    native_ai_plan::Item,
    native_ai_skill as skill,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Crossing supplies targets through its own native finder, not kick.find_kick.
    Crossing,
    Cannon,
    Feint,
    Precision,
    Power,
    Dribble,
    Run,
    CornerMaple,
}
#[derive(Clone)]
pub struct Context {
    pub actor: usize,
    pub keeper: usize,
    pub carrier: Option<usize>,
    pub out_kick: bool,
    pub first_move: bool,
    pub breach_kick: bool,
    pub trick_used: bool,
    pub corner_kick: bool,
    pub enable_skill: bool,
    pub use_kick: bool,
    pub use_corner_kick: bool,
    pub wall: Option<[i32; 2]>,
    pub walls: Vec<[i32; 2]>,
    pub age: f32,
    pub local: Option<skill::LocalContext>,
}
#[derive(Clone, Copy)]
pub struct Candidate {
    pub action: Action,
    pub origin: [i32; 2],
    pub chance: f32,
    pub bonus: f32,
    pub item: Item,
}
#[derive(Clone, Copy)]
pub struct Corner {
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    pub chance: f32,
    pub bonus: f32,
}
fn validate(map: &Map, c: &Context) -> Result<()> {
    if !c.age.is_finite()
        || map
            .players
            .get(c.actor)
            .is_none_or(|p| p.field_id / 100 != map.own_team as u32)
        || map
            .players
            .get(c.keeper)
            .is_none_or(|p| p.field_id / 100 == map.own_team as u32)
        || c.carrier.is_some_and(|i| {
            map.players
                .get(i)
                .is_none_or(|p| p.field_id / 100 != map.own_team as u32)
        })
    {
        return Err("Invalid native attacking-origin context".into());
    }
    Ok(())
}
fn learned(map: &Map, c: &Context, key: &str) -> Result<bool> {
    Ok(c.enable_skill
        && map.players[c.actor]
            .values
            .required("skill")?
            .required(key)?
            .number()?
            != 0.)
}
/// Original global order. Keeper luck suppresses learned shooting skills using
/// the current luck_bonus field, rather than the age-adjusted get_luck callback.
pub fn gather(map: &Map, c: &Context) -> Result<Vec<Action>> {
    validate(map, c)?;
    let own_carrier = c.carrier == Some(c.actor);
    if own_carrier && c.out_kick {
        return Ok(vec![]);
    }
    let luck = map.players[c.keeper]
        .values
        .required("luck_bonus")?
        .truthy();
    if own_carrier && c.corner_kick {
        // Installed use_corner_kick is a declared but unread argument. The
        // corner branch tests enable_corner_kick alone; preserve that behavior.
        return Ok(if !luck && learned(map, c, "crm")? {
            vec![Action::CornerMaple]
        } else {
            vec![]
        });
    }
    if !c.use_kick {
        return Ok(vec![]);
    }
    let mut actions = vec![];
    if !luck && learned(map, c, "cnk")? {
        actions.push(Action::Cannon);
    }
    if !luck && learned(map, c, "atr")? {
        actions.push(Action::Feint);
    }
    actions.extend([Action::Precision, Action::Power, Action::Dribble]);
    // merge.filter_action runs move_ball_kick.reject before enumeration.
    if crate::native_ai_movement_extra::kick_eligible(map, c.actor, c.keeper)? {
        actions.push(Action::Run);
    }
    Ok(actions)
}
fn origins(map: &Map, c: &Context, action: Action, level: u8) -> Result<Vec<[i32; 2]>> {
    use crate::{native_ai_evade as evade, native_ai_flight as flight};
    match action {
        Action::Crossing => Err("Crossing requires its separate native origin finder".into()),
        Action::Cannon => crate::native_ai_cannon::origins(map, c.keeper, level, &c.walls),
        Action::Feint => {
            evade::kick_origins(map, c.actor, c.keeper, evade::Action::FeintKick, level)
        }
        Action::Precision | Action::Power => flight::shot_origins(
            map,
            c.actor,
            if action == Action::Precision {
                flight::Action::Precision
            } else {
                flight::Action::Power
            },
            level,
        ),
        Action::Dribble => {
            evade::kick_origins(map, c.actor, c.keeper, evade::Action::DribbleKick, level)
        }
        Action::Run => crate::native_ai_movement_extra::kick_origins(map, c.actor, c.keeper, level),
        Action::CornerMaple => Ok(vec![[if map.own_team == 0 { 11 } else { 0 }, 0]]), // Native ignores level.
    }
}
fn append(map: &Map, c: &Context, action: Action, points: &[[i32; 2]]) -> Result<Vec<Candidate>> {
    use crate::{native_ai_evade as evade, native_ai_flight as flight};
    if points.is_empty() {
        return Ok(vec![]);
    }
    let goal = [if map.own_team == 0 { 11 } else { 0 }, 3];
    let mut scalar = 1.;
    let mut bonus = 0.;
    let estimates = if matches!(action, Action::Precision | Action::Power) {
        Some(flight::origin_chances(
            map,
            c.actor,
            c.keeper,
            points,
            if action == Action::Precision {
                flight::Action::Precision
            } else {
                flight::Action::Power
            },
        )?)
    } else {
        None
    };
    if action == Action::Feint {
        let local = c
            .local
            .as_ref()
            .ok_or("Native attacking feint requires captured local context")?;
        let r = skill::chance(
            map,
            c.actor,
            c.keeper,
            "atr",
            c.age,
            Some(local),
            &mut vec![],
        )?;
        scalar = r.chance;
        bonus = r.bonus;
    }
    if action == Action::Dribble {
        let a =
            crate::native_math::round(attributes(&map.players[c.actor].values)?[3] * 100.).max(1.);
        let b =
            crate::native_math::round(attributes(&map.players[c.keeper].values)?[2] * 100.).max(1.);
        scalar = (a + 1.) / (a + b);
    }
    if action == Action::CornerMaple {
        let p = points[0];
        let d = if p[0] == 0 { 1 } else { -1 };
        let rows = if p[1] == 0 { [1, 2] } else { [5, 4] };
        let mut counter = 0.;
        let mut chances = vec![];
        for at in [[p[0] + d, rows[0]], [p[0] + d, rows[1]], [p[0], 3]] {
            if let Some(other) = map
                .at(at)
                .filter(|i| map.players[*i].field_id / 100 != map.own_team as u32)
            {
                let local = c
                    .local
                    .as_ref()
                    .ok_or("Native Olympic kick requires captured local context")?;
                let r = skill::chance_counter(
                    map,
                    c.actor,
                    other,
                    "crm",
                    &mut counter,
                    c.age,
                    Some(local),
                    &mut vec![],
                )?;
                chances.push(r.chance);
                bonus = r.bonus;
            }
        }
        scalar = skill::merge_chance(1., &chances)?;
    }
    points
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let chance = estimates.as_ref().map_or(scalar, |v| v[i]);
            let item = match action {
                Action::Crossing => {
                    return Err("Crossing requires its separate native chance callback".into())
                }
                Action::Cannon => Item::Cannon(crate::native_ai_cannon::Candidate {
                    p0: p,
                    p1: goal,
                    keeper: c.keeper,
                }),
                Action::Precision | Action::Power => Item::Shot(flight::Shot {
                    p0: p,
                    p1: goal,
                    action: if action == Action::Precision {
                        flight::Action::Precision
                    } else {
                        flight::Action::Power
                    },
                    free_kick: false,
                }),
                Action::Feint | Action::Dribble => Item::Evade(evade::Candidate {
                    action: if action == Action::Feint {
                        evade::Action::FeintKick
                    } else {
                        evade::Action::DribbleKick
                    },
                    p0: p,
                    p1: goal,
                    chance,
                    bonus,
                    free: 0.,
                }),
                Action::Run => Item::SpecialMove(crate::native_ai_movement_extra::Candidate {
                    action: crate::native_ai_movement_extra::Action::CarryKick,
                    movement: crate::native_ai_movement::Movement {
                        p0: p,
                        p1: goal,
                        carries_ball: true,
                        checks_path: true,
                    },
                    chance,
                }),
                Action::CornerMaple => Item::CornerMaple(Corner {
                    p0: p,
                    p1: goal,
                    chance,
                    bonus,
                }),
            };
            Ok(Candidate {
                action,
                origin: p,
                chance,
                bonus,
                item,
            })
        })
        .collect()
}
/// Native find_kick filters origin points BEFORE chance callbacks. no_replace
/// allows the actor's own occupied origin but rejects all other occupied cells.
pub fn find_kick(
    map: &Map,
    c: &Context,
    actions: &[Action],
    level: u8,
    no_replace: bool,
) -> Result<Vec<Candidate>> {
    validate(map, c)?;
    if level > 2 {
        return Err("Invalid native shooting-origin level".into());
    }
    let own = position(&map.players[c.actor].values)?;
    let mut result = vec![];
    for &action in actions {
        // Native find_kick skips action objects without an enum callback.
        if action==Action::Crossing {continue;}
        let points = origins(map, c, action, level)?
            .into_iter()
            .filter(|p| Some(*p) != c.wall && (!no_replace || *p == own || map.at(*p).is_none()))
            .collect::<Vec<_>>();
        result.extend(append(map, c, action, &points)?);
    }
    Ok(result)
}
/// Native process_man accumulates levels 0,1,2, sorting each level separately
/// by preliminary chance. It does not globally sort the combined origin list.
pub fn staged(map: &Map, c: &Context) -> Result<Vec<Candidate>> {
    let actions = gather(map, c)?;
    staged_actions(map, c, &actions)
}
fn staged_actions(map: &Map, c: &Context, actions: &[Action]) -> Result<Vec<Candidate>> {
    let mut result = vec![];
    for level in 0..=2 {
        let mut candidates = find_kick(map, c, actions, level, false)?;
        candidates.sort_by(|a, b| {
            b.chance
                .partial_cmp(&a.chance)
                .expect("finite native origin chance")
        });
        result.extend(candidates);
    }
    Ok(result)
}
pub fn refine(map: &Map, c: &Context, previous: Candidate, level: u8) -> Result<Vec<Candidate>> {
    validate(map, c)?;
    if level > 2 {
        return Err("Invalid native shooting-origin refinement level".into());
    }
    let points = origins(map, c, previous.action, level)?
        .into_iter()
        .filter(|p| Some(*p) != c.wall && *p != previous.origin && map.at(*p).is_none())
        .collect::<Vec<_>>();
    append(map, c, previous.action, &points)
}
pub fn attack_maximum(map: &Map, c: &Context) -> Result<[i32; 2]> {
    validate(map, c)?;
    maximum(map, c.carrier, c.out_kick)
}
pub(crate) fn maximum(map: &Map, carrier: Option<usize>, out_kick: bool) -> Result<[i32; 2]> {
    if carrier.is_some_and(|i| {
        map.players
            .get(i)
            .is_none_or(|m| m.field_id / 100 != map.own_team as u32)
    }) {
        return Err("Invalid native attack-maximum carrier".into());
    }
    if out_kick {
        return Ok([if map.own_team == 0 { 11 } else { 0 }, 3]);
    }
    let mut p = if let Some(i) = carrier {
        position(&map.players[i].values)?
    } else {
        [if map.own_team == 0 { 0 } else { 11 }, 3]
    };
    let direction = if map.own_team == 0 { 1 } else { -1 };
    for m in &map.players {
        if m.field_id / 100 == map.own_team as u32
            || m.values.required("role")?.text() == Some("gk")
        {
            continue;
        }
        let at = position(&m.values)?;
        if (at[0] - p[0]) * direction > 0 {
            p = at;
        }
    }
    Ok(p)
}
pub struct Routes {
    pub plans: Vec<Vec<Item>>,
    pub raw: Vec<u32>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct CheckLists {
    pub take: Vec<usize>,
    pub shoot: Vec<usize>,
}
/// Installed kick.find's two ordered player lists. Pickup distance is
/// Chebyshev range minus one for MF/FW basic specialists. Shooting priority is
/// carrier, FW, MF, then everyone else; ties retain native team-list order.
/// An explicitly selected player replaces the final shooting list, including
/// a goalkeeper or unavailable player, as in the installed callback.
pub fn check_lists(
    map: &Map,
    carrier: Option<usize>,
    ball: [i32; 2],
    selected: Option<usize>,
) -> Result<CheckLists> {
    for index in carrier.into_iter().chain(selected) {
        if map
            .players
            .get(index)
            .is_none_or(|m| m.field_id / 100 != map.own_team as u32)
        {
            return Err("Invalid native attacking checklist player".into());
        }
    }
    let mut take = vec![];
    let mut shoot = vec![];
    for (index, man) in map.players.iter().enumerate() {
        if man.field_id / 100 != map.own_team as u32
            || !man.values.required("on")?.truthy()
            || man.values.required("role")?.text() == Some("gk")
        {
            continue;
        }
        let basic = man.values.required("skill2")?;
        let mf = basic.required("mf")?.truthy();
        let fw = basic.required("fw")?.truthy();
        if carrier.is_none() {
            let p = position(&man.values)?;
            let distance = (ball[0] - p[0]).abs().max((ball[1] - p[1]).abs()) - i32::from(mf || fw);
            take.push((distance, index));
        }
        let priority = if carrier == Some(index) {
            5
        } else if fw {
            4
        } else if mf {
            3
        } else {
            0
        };
        shoot.push((-priority, index));
    }
    take.sort_by_key(|(key, _)| *key);
    shoot.sort_by_key(|(key, _)| *key);
    Ok(CheckLists {
        take: take.into_iter().map(|(_, index)| index).collect(),
        shoot: selected
            .map(|index| vec![index])
            .unwrap_or_else(|| shoot.into_iter().map(|(_, index)| index).collect()),
    })
}
#[derive(Clone, Copy)]
pub struct Process<'a> {
    pub points: f32,
    pub ball_position: [i32; 2],
    /// Installed kick.find supplies this already ordered pickup list. The
    /// wrapper does not reorder, filter or replace it with the focal player.
    pub take_check_list: &'a [usize],
    pub thrower: Option<usize>,
}
pub struct AttackPlans {
    pub actions: Vec<Action>,
    pub routes: Routes,
}
#[derive(Clone, Copy)]
pub struct Finder<'a> {
    pub points: f32,
    /// Used only for a loose ball. A carrier's current position takes priority.
    pub ball_position: [i32; 2],
    pub turn_left: f32,
    pub selected: Option<usize>,
    pub idea: Option<&'a str>,
    pub invert: bool,
    pub corner: bool,
}
pub struct Found {
    pub ranked: Vec<crate::native_ai_rank::Ranked<Item>>,
    pub raw: Vec<u32>,
    pub reject: bool,
}
/// Complete installed kick.find: crossing first, then ordered per-shooter
/// generation/ranking with a strict native max-value early exit. No selection
/// noise is applied here; logic_state.set_action owns that later private draw.
pub fn find(
    map: &Map,
    context: &Context,
    f: Finder<'_>,
    flight: &crate::native_ai_flight::Context,
    rng: &mut crate::draw_forecast::Generator,
) -> Result<Found> {
    use crate::{native_ai_plan as plan, native_ai_rank as rank};
    validate(map, context)?;
    if !f.points.is_finite() || f.points < 0. || !f.turn_left.is_finite() || f.turn_left < 0. {
        return Err("Invalid native attacking finder time".into());
    }
    let local = context
        .local
        .as_ref()
        .ok_or("Native attacking finder requires captured possession context")?;
    local.validate(map)?;
    if local.ball[map.own_team as usize] != context.carrier {
        return Err("Native attacking finder possession markers disagree".into());
    }
    let designated = context.carrier.or(local.ball[1 - map.own_team as usize]);
    if let Some(i) = designated {
        if !map.players[i].values.required("on")?.truthy() {
            return Ok(Found {
                ranked: vec![],
                raw: vec![],
                reject: true,
            });
        }
    }
    let ball = designated
        .map(|i| position(&map.players[i].values))
        .transpose()?
        .unwrap_or(f.ball_position);
    let idea = if f.invert { None } else { f.idea };
    let mut base = context.clone();
    base.use_kick = !matches!(idea, Some("corner_kick" | "crossing"));
    base.use_corner_kick = !matches!(idea, Some("pass_kick" | "crossing"));
    base.age = 0.;
    let use_crossing = !matches!(idea, Some("corner_kick" | "pass_kick"));
    let lists = check_lists(map, context.carrier, ball, f.selected)?;
    let process = Process {
        points: f.points,
        ball_position: ball,
        take_check_list: &lists.take,
        thrower: designated,
    };
    let mut next = rng.clone();
    let mut raw = vec![];
    let mut ranked = vec![];
    if use_crossing {
        let crossings = crate::native_ai_crossing::find(
            map,
            &base,
            process,
            f.corner,
            f.turn_left,
            f.selected,
            flight,
            &mut next,
        )?;
        raw.extend(crossings.raw);
        ranked.extend(crossings.ranked);
    }
    let mut board = map.clone();
    board.initialize(&[])?;
    for actor in lists.shoot {
        board.revert(None)?;
        let mut c = base.clone();
        c.actor = actor;
        let generated = process_man(&board, &c, process, flight, &mut next)?;
        raw.extend(generated.routes.raw);
        if generated.routes.plans.is_empty() {
            continue;
        }
        let scored = plan::rank(
            &mut board,
            &generated.routes.plans,
            &plan::Context {
                points: f.points,
                initial_ball: ball,
                focal_player: actor,
                flight: flight.clone(),
                skill: c.local.clone(),
                capture: None,
            },
            rank::Context {
                category: crate::native_ai_values::Category::Kick,
                turn_left: f.turn_left,
                own_goal: [if map.own_team == 0 { 0 } else { 11 }, 3],
                restart: rank::Restart {
                    corner: c.corner_kick,
                    breach: c.breach_kick,
                    out: c.out_kick,
                },
            },
        )?;
        let done = scored
            .first()
            .is_some_and(|p| p.value > rank::kick_maximum());
        ranked.extend(scored);
        if done {
            break;
        }
    }
    rank::sort_list4(&mut ranked);
    *rng = next;
    Ok(Found {
        ranked,
        raw,
        reject: false,
    })
}
/// Complete installed kick.process_man. Shooting origins are gathered once on
/// the original map, before projecting any pickup. The native team.ball marker
/// is not changed by a hypothetical pickup, nor is the captured local context.
pub fn process_man(
    map: &Map,
    c: &Context,
    p: Process<'_>,
    flight: &crate::native_ai_flight::Context,
    rng: &mut crate::draw_forecast::Generator,
) -> Result<AttackPlans> {
    validate(map, c)?;
    if !p.points.is_finite() || p.points < 0. {
        return Err("Invalid native attacking finder points".into());
    }
    let actions = gather(map, c)?;
    let maximum = attack_maximum(map, c)?;
    let targets = staged_actions(map, c, &actions)?;
    let routes = assemble(
        map,
        c,
        p,
        flight,
        rng,
        &targets,
        maximum,
        Assembly {
            refine: true,
            three: true,
            pickup_reserve: 1.,
        },
    )?;
    Ok(AttackPlans { actions, routes })
}
pub(crate) struct Assembly {
    pub refine: bool,
    pub three: bool,
    pub pickup_reserve: f32,
}
/// Shared native short-branch orchestration. Crossing differs in all three
/// switches: no refinement, no process_man3, and no reserved pickup point.
pub(crate) fn assemble(
    map: &Map,
    c: &Context,
    p: Process<'_>,
    flight: &crate::native_ai_flight::Context,
    rng: &mut crate::draw_forecast::Generator,
    targets: &[Candidate],
    maximum: [i32; 2],
    options: Assembly,
) -> Result<Routes> {
    validate(map, c)?;
    if !p.points.is_finite() || p.points < 0. {
        return Err("Invalid native attacking finder points".into());
    }
    let mut routes = Routes {
        plans: vec![],
        raw: vec![],
    };
    if targets.is_empty() {
        return Ok(routes);
    }
    let mut next = rng.clone();
    let short = |board: &Map, source, depth, next: &mut crate::draw_forecast::Generator| {
        if source == c.actor {
            same_player_short(board, c, &targets, p.points, depth, next)
        } else {
            teammate_short(
                board,
                c,
                &targets,
                Delivery {
                    source,
                    maximum,
                    points: p.points,
                    depth,
                    thrower: p.thrower,
                    refine: options.refine,
                },
                flight,
                next,
            )
        }
    };
    if let Some(source) = c.carrier {
        routes = short(map, source, 0, &mut next)?;
        if source == c.actor && options.three {
            let three = three_step(map, c, &targets, p.points, 0, &mut next)?;
            routes.raw.extend(three.raw);
            routes.plans.extend(three.plans);
        }
    } else {
        let mut host = crate::native_ai_menu::MovementHost {
            enable_skill: c.enable_skill,
            age: c.age,
            local: c.local.clone(),
        };
        for &source in p.take_check_list {
            if map
                .players
                .get(source)
                .is_none_or(|m| m.field_id / 100 != map.own_team as u32)
            {
                return Err("Invalid native attacking pickup player".into());
            }
            let reached = crate::native_ai_reach::find(
                map,
                source,
                false,
                1,
                p.points - options.pickup_reserve,
                &mut next,
                &mut host,
            )?;
            routes.raw.extend_from_slice(&reached.raw);
            let Some(pickup) = reached.join_exact(p.ball_position, 1)? else {
                continue;
            };
            let mut board = map.clone();
            board.queue(crate::native_ai_map::Move::new(
                source,
                position(&map.players[source].values)?,
                p.ball_position,
                true,
            ))?;
            board.update()?;
            let after = short(&board, source, 1, &mut next)?;
            routes.raw.extend(after.raw);
            let prefixes = vec![pickup.commands.iter().map(|c| c.payload).collect()];
            routes
                .plans
                .extend(crate::native_ai_merge::combine(&prefixes, &after.plans));
            // Native process_man3 is not invoked after a pickup.
        }
    }
    *rng = next;
    Ok(routes)
}
/// The same-player (man == src) part of installed process_man2: direct shots,
/// one/two-command carry joins and the AM trick variants of those plans.
/// The caller supplies the native shooting-origin order. Teammate delivery and
/// off-ball receiver preparation are separate process_man2 branches.
pub fn same_player_short(
    map: &Map,
    c: &Context,
    targets: &[Candidate],
    points: f32,
    depth: usize,
    rng: &mut crate::draw_forecast::Generator,
) -> Result<Routes> {
    validate(map, c)?;
    if !points.is_finite() || points < 0. {
        return Err("Invalid native short attacking action points".into());
    }
    let begin = depth > 0 || !(c.first_move || c.breach_kick || c.corner_kick || c.out_kick);
    let trick = if begin {
        crate::native_ai_trick::find(map, c.actor, c.trick_used, !c.walls.is_empty())?
    } else {
        crate::native_ai_trick::Generated {
            enabled: false,
            candidates: vec![],
        }
    };
    let turn = points - depth as f32;
    // This allowance tests learned pfw even if enable_skill is false.
    let bonus = f32::from(
        map.players[c.actor]
            .values
            .required("skill")?
            .required("pfw")?
            .number()?
            != 0.,
    );
    let mut next = rng.clone();
    let mut host = crate::native_ai_menu::MovementHost {
        enable_skill: c.enable_skill,
        age: c.age,
        local: c.local.clone(),
    };
    // Native executes both searches before checking begin_move in the target
    // loop. Skipping them at kickoff would change every later private draw.
    let one = crate::native_ai_reach::find(
        map,
        c.actor,
        true,
        1,
        (turn - 1.) + bonus,
        &mut next,
        &mut host,
    )?;
    let two = crate::native_ai_reach::find(
        map,
        c.actor,
        true,
        2,
        (turn - 1.) + bonus,
        &mut next,
        &mut host,
    )?;
    let plans = local_shooting(map, c, targets, &one, &two, &trick, begin, depth)?;
    let mut raw = one.raw;
    raw.extend(two.raw);
    *rng = next;
    Ok(Routes { plans, raw })
}
fn local_shooting(
    map: &Map,
    c: &Context,
    targets: &[Candidate],
    one: &crate::native_ai_reach::Reach<Item>,
    two: &crate::native_ai_reach::Reach<Item>,
    trick: &crate::native_ai_trick::Generated,
    allow_moves: bool,
    depth: usize,
) -> Result<Vec<Vec<Item>>> {
    let mut plans = vec![];
    let origin = position(&map.players[c.actor].values)?;
    for target in targets {
        if target.origin == origin {
            let mut item = target.item;
            if c.breach_kick && depth == 0 {
                if let Item::Shot(ref mut shot) = item {
                    shot.free_kick = true;
                }
            }
            plans.push(vec![item]);
            plans.extend(crate::native_ai_trick::prepend(&trick.candidates, &[item]));
            continue;
        }
        if !allow_moves {
            continue;
        }
        let paths = [
            one.join_exact(target.origin, 1)?,
            two.join_exact(target.origin, 2)?,
        ];
        for path in paths.into_iter().flatten() {
            let mut plan = path.commands.iter().map(|c| c.payload).collect::<Vec<_>>();
            plan.push(target.item);
            plans.push(plan);
        }
        // Installed bytecode is (enabled && one) || two, not
        // enabled && (one || two). A two-step arrival may enter the AM zone.
        if (trick.enabled && paths[0].is_some()) || paths[1].is_some() {
            let mut projected = map.clone();
            crate::native_ai_reach::project_actor(&mut projected, c.actor, target.origin)?;
            let moved = crate::native_ai_trick::find(
                &projected,
                c.actor,
                c.trick_used,
                !c.walls.is_empty(),
            )?;
            let suffixes = crate::native_ai_trick::prepend(&moved.candidates, &[target.item]);
            for path in paths.into_iter().flatten() {
                for suffix in &suffixes {
                    plans.push(
                        path.commands
                            .iter()
                            .map(|c| c.payload)
                            .chain(suffix.iter().copied())
                            .collect(),
                    );
                }
            }
        }
    }
    Ok(plans)
}
#[derive(Clone, Copy)]
pub struct Delivery {
    pub source: usize,
    pub maximum: [i32; 2],
    pub points: f32,
    pub depth: usize,
    pub thrower: Option<usize>,
    pub refine: bool,
}
/// The complete man != src part of process_man2: forced carry/pass reach,
/// pass/relay delivery into receiver carry/shoot plans, off-ball preparation,
/// and optional refinement after preparing the receiver's position.
pub fn teammate_short(
    map: &Map,
    c: &Context,
    targets: &[Candidate],
    d: Delivery,
    flight: &crate::native_ai_flight::Context,
    rng: &mut crate::draw_forecast::Generator,
) -> Result<Routes> {
    use crate::{native_ai_merge as merge, native_ai_reach as reach};
    use reach::PassHost as _;
    validate(map, c)?;
    if d.source == c.actor
        || map
            .players
            .get(d.source)
            .is_none_or(|p| p.field_id / 100 != map.own_team as u32)
        || !d.points.is_finite()
        || d.points < 0.
    {
        return Err("Invalid native teammate attacking context".into());
    }
    let begin = d.depth > 0 || !(c.first_move || c.breach_kick || c.corner_kick || c.out_kick);
    let trick = if begin {
        crate::native_ai_trick::find(map, c.actor, c.trick_used, !c.walls.is_empty())?
    } else {
        crate::native_ai_trick::Generated {
            enabled: false,
            candidates: vec![],
        }
    };
    let turn = d.points - d.depth as f32;
    let flags = merge::Flags {
        first_move: c.first_move,
        out_kick: c.out_kick,
    };
    let mut host = crate::native_ai_menu::PassHost {
        movement: crate::native_ai_menu::MovementHost {
            enable_skill: c.enable_skill,
            age: c.age,
            local: c.local.clone(),
        },
        flight: flight.clone(),
        thrower: d.thrower,
        wall: c.wall,
    };
    let mut next = rng.clone();
    let mut raw = vec![];
    let mut plans = vec![];
    let receiver_position = position(&map.players[c.actor].values)?;
    if begin {
        let mut delivery = reach::find_pass(
            map,
            reach::PassSearch {
                source: d.source,
                receiver: c.actor,
                depth: 2,
                route_depth: 0,
                points: turn - 1.,
                first_move: c.first_move,
                out_kick: c.out_kick,
                corner_kick: c.corner_kick,
                maximum: Some(d.maximum),
                force_move: true,
            },
            &mut next,
            &mut host,
        )?;
        raw.extend_from_slice(&delivery.raw);
        // reach.find_pass assigns base.man=src and does not restore it. The
        // native skip here therefore compares the SENDER position, not man.p.
        let sender_position = position(&map.players[d.source].values)?;
        for target in targets {
            let p = target.origin;
            if p == sender_position || !(0..12).contains(&p[0]) || !(0..7).contains(&p[1]) {
                continue;
            }
            if delivery.values[p[0] as usize][p[1] as usize] <= 0. {
                continue;
            }
            let prefix = &delivery.plans[p[0] as usize][p[1] as usize]
                .as_ref()
                .ok_or("Missing native pass-reach plan")?
                .commands;
            if reach::trace_plan_result(map, prefix, p)? != Some(c.actor) {
                delivery.values[p[0] as usize][p[1] as usize] = 0.;
                continue;
            }
            plans.push(
                prefix
                    .iter()
                    .map(|c| c.payload)
                    .chain(std::iter::once(target.item))
                    .collect(),
            );
            if trick.enabled {
                let variants = if p == receiver_position {
                    crate::native_ai_trick::prepend(&trick.candidates, &[target.item])
                } else {
                    let mut board = map.clone();
                    for command in prefix {
                        host.project(&mut board, d.source, command)?;
                    }
                    board.update()?;
                    let moved = crate::native_ai_trick::find(
                        &board,
                        c.actor,
                        c.trick_used,
                        !c.walls.is_empty(),
                    )?;
                    crate::native_ai_trick::prepend(&moved.candidates, &[target.item])
                };
                for suffix in variants {
                    plans.push(prefix.iter().map(|c| c.payload).chain(suffix).collect());
                }
            }
        }
    }
    let bonus = f32::from(
        map.players[d.source]
            .values
            .required("skill")?
            .required("pfw")?
            .number()?
            != 0.,
    );
    let one = reach::find(
        map,
        c.actor,
        true,
        1,
        (turn - 1.) + bonus,
        &mut next,
        &mut host,
    )?;
    let two = reach::find(
        map,
        c.actor,
        true,
        2,
        (turn - 1.) + bonus,
        &mut next,
        &mut host,
    )?;
    raw.extend_from_slice(&one.raw);
    raw.extend_from_slice(&two.raw);
    // Receiver movement after delivery is allowed even when begin_move=false.
    // Only the man==src case suppresses those non-direct origins at kickoff.
    let local = local_shooting(map, c, targets, &one, &two, &trick, true, d.depth)?;
    let merge_context = merge::Context {
        source: d.source,
        receiver: c.actor,
        maximum: d.maximum,
        points: d.points,
        projected: Some(turn - 1.),
        flags,
    };
    if !local.is_empty() {
        plans.extend(merge::merge_pass2(map, &host, merge_context, &local)?);
    }
    if !begin || d.depth > 0 {
        *rng = next;
        return Ok(Routes { plans, raw });
    }
    let off_ball = reach::find(map, c.actor, false, 1, turn - 1., &mut next, &mut host)?;
    raw.extend_from_slice(&off_ball.raw);
    for target in targets {
        if target.origin == receiver_position || map.at(target.origin).is_some() {
            continue;
        }
        let Some(preparation) = off_ball.join_exact(target.origin, 1)? else {
            continue;
        };
        let first = preparation
            .commands
            .first()
            .ok_or("Empty native receiver preparation")?;
        let turn2 = (turn - 1.) + first.bonus;
        let mut board = map.clone();
        board.queue(crate::native_ai_map::Move::new(
            c.actor,
            receiver_position,
            target.origin,
            true,
        ))?;
        board.update()?;
        let prepared_context = merge::Context {
            projected: Some(turn2 - 1.),
            ..merge_context
        };
        let delivered = merge::merge_pass2(&board, &host, prepared_context, &[vec![target.item]])?;
        let prefix = vec![preparation
            .commands
            .iter()
            .map(|c| c.payload)
            .collect::<Vec<_>>()];
        plans.extend(merge::combine(&prefix, &delivered));
        if d.refine {
            let refined = refine(&board, c, *target, 0)?;
            // This reach call occurs even when refined is empty.
            let carried = reach::find(&board, c.actor, true, 1, turn - 1., &mut next, &mut host)?;
            raw.extend_from_slice(&carried.raw);
            for shot in refined {
                let suffixes = if let Some(path) = carried.join_exact(shot.origin, 1)? {
                    vec![path
                        .commands
                        .iter()
                        .map(|c| c.payload)
                        .chain(std::iter::once(shot.item))
                        .collect()]
                } else {
                    vec![]
                };
                // Native append_array_action can return an empty list; the
                // merge still runs and returns deliveries without a shot.
                let delivered = merge::merge_pass2(&board, &host, prepared_context, &suffixes)?;
                plans.extend(merge::combine(&prefix, &delivered));
            }
        }
    }
    *rng = next;
    Ok(Routes { plans, raw })
}
/// Complete installed process_man3 branch for a ball carrier. It reserves one
/// point for the shot, generates a three-layer carry reach map, and appends
/// shots only to best paths whose command count is EXACTLY three.
pub fn three_step(
    map: &Map,
    c: &Context,
    targets: &[Candidate],
    points: f32,
    depth: usize,
    rng: &mut crate::draw_forecast::Generator,
) -> Result<Routes> {
    validate(map, c)?;
    if c.carrier != Some(c.actor) {
        return Err("Native process_man3 requires the ball carrier".into());
    }
    if depth == 0 && (c.first_move || c.breach_kick || c.corner_kick || c.out_kick) {
        return Ok(Routes {
            plans: vec![],
            raw: vec![],
        });
    }
    if !points.is_finite() || points < 0. {
        return Err("Invalid native shooting route action points".into());
    }
    let mut next = rng.clone();
    let mut host = crate::native_ai_menu::MovementHost {
        enable_skill: c.enable_skill,
        age: c.age,
        local: c.local.clone(),
    };
    let reached =
        crate::native_ai_reach::find(map, c.actor, true, 3, points - 1., &mut next, &mut host)?;
    let mut plans = vec![];
    for target in targets {
        if let Some(path) = reached.join_exact(target.origin, 3)? {
            let mut plan = path.commands.iter().map(|c| c.payload).collect::<Vec<_>>();
            plan.push(target.item);
            plans.push(plan);
        }
    }
    *rng = next;
    Ok(Routes {
        plans,
        raw: reached.raw,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        draw_forecast::Generator, native_ai_movement_extra::tests::man, native_ai_plan as plan,
    };
    fn fixture() -> (Map, Context) {
        let mut map = Map::new(vec![man(0, 0, [8, 3], "cm"), man(1, 0, [11, 3], "gk")], 0).unwrap();
        for (key, level) in [("cnk", 1.), ("atr", 2.), ("crm", 2.)] {
            map.players[0]
                .values
                .member_mut("skill")
                .unwrap()
                .put(key, crate::roster::Value::Number(level))
                .unwrap();
        }
        let c = Context {
            actor: 0,
            keeper: 1,
            carrier: Some(0),
            out_kick: false,
            first_move: false,
            breach_kick: false,
            trick_used: false,
            corner_kick: false,
            enable_skill: true,
            use_kick: true,
            use_corner_kick: true,
            wall: None,
            walls: vec![],
            age: 0.,
            local: Some(skill::LocalContext {
                genius_factor: 3.,
                ball: [Some(0), None],
                pressing: Default::default(),
                wall: [None, None],
            }),
        };
        (map, c)
    }
    fn finder_fixture() -> (Map, Context) {
        let (_, mut c) = fixture();
        let mut map = Map::new(
            vec![
                man(0, 0, [8, 3], "cm"),
                man(0, 1, [9, 3], "cm"),
                man(1, 0, [11, 6], "gk"),
                man(1, 1, [10, 6], "cm"),
            ],
            0,
        )
        .unwrap();
        for i in [0, 1] {
            for key in ["mf", "fw"] {
                map.players[i]
                    .values
                    .member_mut("skill2")
                    .unwrap()
                    .put(key, crate::roster::Value::Number(0.))
                    .unwrap();
            }
        }
        c.keeper = 2;
        c.enable_skill = false;
        map.players[1]
            .values
            .member_mut("talent")
            .unwrap()
            .put("head_play", crate::roster::Value::Number(1.))
            .unwrap();
        (map, c)
    }
    fn finder(idea: Option<&str>, invert: bool) -> Finder<'_> {
        Finder {
            points: 3.,
            ball_position: [1, 1],
            turn_left: 5.,
            selected: Some(0),
            idea,
            invert,
            corner: false,
        }
    }
    #[test]
    fn full_finder_orders_crossing_before_shooting_draws_and_applies_native_ideas() {
        let (map, c) = finder_fixture();
        let initial = Generator::from_native_seed(42);
        let mut rng = initial.clone();
        let out = find(&map, &c, finder(None, false), &Default::default(), &mut rng).unwrap();
        assert!(!out.reject);
        assert!(!out.ranked.is_empty());
        assert!(out.ranked.windows(2).all(|p| p[0].value >= p[1].value));
        let mut expected_rng = initial.clone();
        let process = Process {
            points: 3.,
            ball_position: [8, 3],
            take_check_list: &[],
            thrower: Some(0),
        };
        let crosses = crate::native_ai_crossing::find(
            &map,
            &c,
            process,
            false,
            5.,
            Some(0),
            &Default::default(),
            &mut expected_rng,
        )
        .unwrap();
        let shots = process_man(&map, &c, process, &Default::default(), &mut expected_rng).unwrap();
        assert_eq!(
            out.raw,
            crosses
                .raw
                .iter()
                .chain(&shots.routes.raw)
                .copied()
                .collect::<Vec<_>>()
        );
        assert_eq!(
            serde_json::to_value(&rng).unwrap(),
            serde_json::to_value(&expected_rng).unwrap()
        );
        let before = serde_json::to_value(&map).unwrap();
        for (idea, expected_crossing, expected_shooting) in [
            ("crossing", true, false),
            ("pass_kick", false, true),
            ("corner_kick", false, false),
        ] {
            let plans = find(
                &map,
                &c,
                finder(Some(idea), false),
                &Default::default(),
                &mut initial.clone(),
            )
            .unwrap();
            let crossing = plans.ranked.iter().any(|p| {
                p.steps
                    .iter()
                    .any(|s| matches!(s.payload, Some(Item::Crossing(_))))
            });
            let shooting = plans.ranked.iter().any(|p| {
                p.steps
                    .iter()
                    .any(|s| matches!(s.payload, Some(Item::Shot(_))))
            });
            assert_eq!(
                (crossing, shooting),
                (expected_crossing, expected_shooting),
                "idea {idea}"
            );
        }
        let ignored = find(
            &map,
            &c,
            finder(Some("crossing"), true),
            &Default::default(),
            &mut initial.clone(),
        )
        .unwrap();
        assert_eq!(ignored.raw, out.raw);
        assert_eq!(
            ignored.ranked.iter().map(|p| p.value).collect::<Vec<_>>(),
            out.ranked.iter().map(|p| p.value).collect::<Vec<_>>()
        );
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn full_finder_rejects_disabled_carrier_and_rolls_back_missing_native_context() {
        let (mut map, mut c) = finder_fixture();
        let mut rng = Generator::from_native_seed(42);
        let initial = serde_json::to_value(&rng).unwrap();
        map.players[0]
            .values
            .put("on", crate::roster::Value::Number(0.))
            .unwrap();
        let out = find(&map, &c, finder(None, false), &Default::default(), &mut rng).unwrap();
        assert!(out.reject && out.raw.is_empty() && out.ranked.is_empty());
        assert_eq!(serde_json::to_value(&rng).unwrap(), initial);
        map.players[0]
            .values
            .put("on", crate::roster::Value::Number(1.))
            .unwrap();
        c.local = None;
        assert!(find(&map, &c, finder(None, false), &Default::default(), &mut rng).is_err());
        assert_eq!(serde_json::to_value(&rng).unwrap(), initial);
        let (map, c) = finder_fixture();
        let mut players = map.players;
        players[2]
            .values
            .put("p", crate::roster::Value::Vector(vec![11., 3.]))
            .unwrap();
        let map = Map::new(players, 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        assert!(
            find(&map, &c, finder(None, false), &Default::default(), &mut rng)
                .err()
                .unwrap()
                .contains("refresh environment")
        );
        assert_eq!(serde_json::to_value(&rng).unwrap(), initial);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn full_finder_continues_at_exact_maximum_and_stops_strictly_above_it() {
        let (map, c) = finder_fixture();
        let mut players = map.players;
        players[0]
            .values
            .put("p", crate::roster::Value::Vector(vec![10., 3.]))
            .unwrap();
        let map = Map::new(players, 0).unwrap();
        for points in [11., 12.] {
            let mut rng = Generator::from_native_seed(42);
            let mut expected_rng = rng.clone();
            let first = process_man(
                &map,
                &c,
                Process {
                    points,
                    ball_position: [10, 3],
                    take_check_list: &[],
                    thrower: Some(0),
                },
                &Default::default(),
                &mut expected_rng,
            )
            .unwrap();
            let out = find(
                &map,
                &c,
                Finder {
                    points,
                    selected: None,
                    ..finder(Some("pass_kick"), false)
                },
                &Default::default(),
                &mut rng,
            )
            .unwrap();
            if points == 11. {
                assert_eq!(out.ranked[0].value, crate::native_ai_rank::kick_maximum());
                assert!(out.raw.len() > first.routes.raw.len());
            } else {
                assert!(out.ranked[0].value > crate::native_ai_rank::kick_maximum());
                assert_eq!(out.raw, first.routes.raw);
                assert_eq!(
                    serde_json::to_value(&rng).unwrap(),
                    serde_json::to_value(&expected_rng).unwrap()
                );
            }
        }
    }
    fn identities(plans: &[Vec<Item>]) -> Vec<Vec<(String, Option<[i32; 2]>)>> {
        plans
            .iter()
            .map(|p| {
                p.iter()
                    .map(|&i| {
                        let step = plan::ranking_step(i);
                        (step.action, step.destination)
                    })
                    .collect()
            })
            .collect()
    }
    #[test]
    fn checklists_keep_native_specialist_priorities_ties_and_selected_override() {
        for team in 0..2 {
            let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
            let mut players = vec![
                man(team, 0, mirror([0, 3]), "gk"),
                man(team, 1, mirror([5, 2]), "cm"),
                man(team, 2, mirror([4, 3]), "cm"),
                man(team, 3, mirror([6, 3]), "cm"),
                man(team, 4, mirror([7, 5]), "cm"),
                man(team, 5, mirror([7, 2]), "cm"),
                man(1 - team, 0, mirror([8, 3]), "cm"),
            ];
            for index in [0, 5] {
                players[index]
                    .values
                    .put("on", crate::roster::Value::Number(0.))
                    .unwrap();
            }
            for index in 1..=4 {
                for (key, yes) in [("mf", index >= 3), ("fw", index == 2 || index == 4)] {
                    players[index]
                        .values
                        .member_mut("skill2")
                        .unwrap()
                        .put(key, crate::roster::Value::Number(f64::from(yes)))
                        .unwrap();
                }
            }
            let map = Map::new(players, team).unwrap();
            let ball = mirror([7, 3]);
            let out = check_lists(&map, None, ball, None).unwrap();
            assert_eq!(out.take, [3, 4, 1, 2]);
            assert_eq!(out.shoot, [2, 4, 3, 1]);
            let carrier = check_lists(&map, Some(1), ball, None).unwrap();
            assert!(carrier.take.is_empty());
            assert_eq!(carrier.shoot, [1, 2, 4, 3]);
            assert_eq!(check_lists(&map, None, ball, Some(0)).unwrap().shoot, [0]);
            assert!(check_lists(&map, None, ball, Some(6)).is_err());
        }
    }
    #[test]
    fn process_loose_ball_keeps_supplied_pickup_order() {
        let (_, mut c) = fixture();
        let map = Map::new(
            vec![
                man(0, 0, [8, 3], "cm"),
                man(0, 1, [8, 5], "cm"),
                man(1, 0, [11, 3], "gk"),
                man(1, 1, [10, 6], "cm"),
            ],
            0,
        )
        .unwrap();
        c.keeper = 2;
        c.carrier = None;
        c.enable_skill = false;
        c.local.as_mut().unwrap().ball = [None, None];
        for order in [[0, 1], [1, 0]] {
            let out = process_man(
                &map,
                &c,
                Process {
                    points: 3.,
                    ball_position: [9, 4],
                    take_check_list: &order,
                    thrower: None,
                },
                &Default::default(),
                &mut Generator::from_native_seed(42),
            )
            .unwrap();
            let starts = out
                .routes
                .plans
                .iter()
                .map(|p| match p.first() {
                    Some(Item::Movement(m)) => m.movement.p0,
                    _ => panic!("Pickup plan must start with its off-ball movement"),
                })
                .collect::<Vec<_>>();
            let first = position(&map.players[order[0]].values).unwrap();
            let second = position(&map.players[order[1]].values).unwrap();
            assert_eq!(starts.first(), Some(&first));
            assert_eq!(starts.last(), Some(&second));
            let boundary = starts.iter().position(|p| *p == second).unwrap();
            assert!(starts[..boundary].iter().all(|p| *p == first));
            assert!(starts[boundary..].iter().all(|p| *p == second));
        }
    }
    #[test]
    fn process_carrier_keeps_short_then_three_step_order_and_private_draws() {
        let (map, mut c) = fixture();
        for kickoff in [false, true] {
            c.first_move = kickoff;
            let before = serde_json::to_value(&map).unwrap();
            let targets = staged(&map, &c).unwrap();
            let mut rng = Generator::from_native_seed(42);
            let mut expected_rng = rng.clone();
            let mut expected =
                same_player_short(&map, &c, &targets, 3., 0, &mut expected_rng).unwrap();
            let three = three_step(&map, &c, &targets, 3., 0, &mut expected_rng).unwrap();
            expected.plans.extend(three.plans);
            expected.raw.extend(three.raw);
            let out = process_man(
                &map,
                &c,
                Process {
                    points: 3.,
                    ball_position: [8, 3],
                    take_check_list: &[usize::MAX],
                    thrower: None,
                },
                &Default::default(),
                &mut rng,
            )
            .unwrap();
            assert_eq!(out.actions, gather(&map, &c).unwrap());
            assert_eq!(identities(&out.routes.plans), identities(&expected.plans));
            assert_eq!(out.routes.raw, expected.raw);
            assert_eq!(
                serde_json::to_value(&rng).unwrap(),
                serde_json::to_value(&expected_rng).unwrap()
            );
            assert_eq!(serde_json::to_value(&map).unwrap(), before);
        }
    }
    #[test]
    fn process_loose_ball_pickup_can_finish_for_both_sides_without_changing_possession_context() {
        for team in 0..2 {
            let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
            let (_, mut c) = fixture();
            let map = Map::new(
                vec![
                    man(team, 0, mirror([8, 3]), "cm"),
                    man(1 - team, 0, mirror([11, 3]), "gk"),
                ],
                team,
            )
            .unwrap();
            c.carrier = None;
            c.enable_skill = false;
            c.local.as_mut().unwrap().ball = [None, None];
            let before = serde_json::to_value(&map).unwrap();
            let ball = mirror([9, 3]);
            let mut rng = Generator::from_native_seed(42);
            let out = process_man(
                &map,
                &c,
                Process {
                    points: 3.,
                    ball_position: ball,
                    take_check_list: &[0],
                    thrower: None,
                },
                &Default::default(),
                &mut rng,
            )
            .unwrap();
            assert!(out.routes.plans.iter().any(|p| matches!(p.as_slice(),
                [Item::Movement(m), Item::Shot(s)] if !m.movement.carries_ball && m.movement.p1 == ball && s.p0 == ball)));
            assert!(out
                .routes
                .plans
                .iter()
                .all(|p| matches!(p.first(), Some(Item::Movement(m)) if !m.movement.carries_ball)));
            let ranked = plan::rank(
                &mut map.clone(),
                &out.routes.plans,
                &plan::Context {
                    points: 3.,
                    initial_ball: ball,
                    focal_player: 0,
                    flight: Default::default(),
                    skill: c.local.clone(),
                    capture: None,
                },
                crate::native_ai_rank::Context {
                    category: crate::native_ai_values::Category::Kick,
                    turn_left: 5.,
                    own_goal: mirror([0, 3]),
                    restart: Default::default(),
                },
            )
            .unwrap();
            assert!(ranked.iter().any(|p| p.value > 0.));
            assert_eq!(c.carrier, None);
            assert_eq!(c.local.as_ref().unwrap().ball, [None, None]);
            assert_eq!(serde_json::to_value(&map).unwrap(), before);
        }
    }
    #[test]
    fn process_teammate_pickup_delivers_to_original_shooter_and_rolls_back_late_errors() {
        let (_, mut c) = fixture();
        let map = Map::new(
            vec![
                man(0, 0, [7, 3], "cm"),
                man(0, 1, [9, 2], "cm"),
                man(1, 0, [11, 3], "gk"),
                man(1, 1, [10, 6], "cm"),
            ],
            0,
        )
        .unwrap();
        c.actor = 1;
        c.keeper = 2;
        c.carrier = None;
        c.enable_skill = false;
        c.local.as_mut().unwrap().ball = [None, None];
        let before = serde_json::to_value(&map).unwrap();
        let mut rng = Generator::from_native_seed(42);
        let initial = rng.clone();
        let setup = Process {
            points: 3.,
            ball_position: [8, 3],
            take_check_list: &[0],
            thrower: None,
        };
        let out = process_man(&map, &c, setup, &Default::default(), &mut rng).unwrap();
        assert!(out.routes.plans.iter().any(|p| matches!(p.as_slice(),
            [Item::Movement(m), Item::Pass(pass), Item::Shot(shot)] if m.movement.p0 == [7, 3] && m.movement.p1 == [8, 3] && pass.p0 == [8, 3] && pass.p1 == [9, 2] && shot.p0 == [9, 2])));
        rng = initial.clone();
        assert!(process_man(
            &map,
            &c,
            Process {
                take_check_list: &[0, usize::MAX],
                ..setup
            },
            &Default::default(),
            &mut rng
        )
        .is_err());
        assert_eq!(
            serde_json::to_value(&rng).unwrap(),
            serde_json::to_value(&initial).unwrap()
        );
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        c.use_kick = false;
        let empty = process_man(
            &map,
            &c,
            Process {
                take_check_list: &[usize::MAX],
                ..setup
            },
            &Default::default(),
            &mut rng,
        )
        .unwrap();
        assert!(empty.routes.raw.is_empty() && empty.routes.plans.is_empty());
        assert_eq!(
            serde_json::to_value(&rng).unwrap(),
            serde_json::to_value(&initial).unwrap()
        );
    }
    #[test]
    fn teammate_delivery_builds_scoreable_plans_and_preserves_inputs() {
        let (_, mut c) = fixture();
        let map = Map::new(
            vec![
                man(0, 0, [5, 3], "cm"),
                man(0, 1, [8, 3], "cm"),
                man(1, 0, [11, 3], "gk"),
            ],
            0,
        )
        .unwrap();
        c.actor = 1;
        c.keeper = 2;
        c.enable_skill = false;
        let targets = staged(&map, &c).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let mut rng = Generator::from_native_seed(42);
        let initial = serde_json::to_value(&rng).unwrap();
        let out = teammate_short(
            &map,
            &c,
            &targets,
            Delivery {
                source: 0,
                maximum: [11, 3],
                points: 3.,
                depth: 0,
                thrower: None,
                refine: true,
            },
            &Default::default(),
            &mut rng,
        )
        .unwrap();
        assert!(!out.raw.is_empty());
        assert!(!out.plans.is_empty());
        assert!(out
            .plans
            .iter()
            .any(|p| matches!(p.first(), Some(Item::Pass(_)))
                && matches!(p.last(), Some(Item::Shot(_)))));
        assert!(out
            .plans
            .iter()
            .any(|p| matches!(p.first(), Some(Item::Movement(c)) if !c.movement.carries_ball)));
        assert_ne!(serde_json::to_value(&rng).unwrap(), initial);
        let ranked = plan::rank(
            &mut map.clone(),
            &out.plans,
            &plan::Context {
                points: 3.,
                initial_ball: [5, 3],
                focal_player: 1,
                flight: Default::default(),
                skill: c.local.clone(),
                capture: None,
            },
            crate::native_ai_rank::Context {
                category: crate::native_ai_values::Category::Kick,
                turn_left: 5.,
                own_goal: [0, 3],
                restart: Default::default(),
            },
        )
        .unwrap();
        assert!(ranked.iter().any(|p| p.value > 0.));
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        let initial_rng = rng.clone();
        let mut invalid = Delivery {
            source: 1,
            maximum: [11, 3],
            points: 3.,
            depth: 0,
            thrower: None,
            refine: true,
        };
        assert!(
            teammate_short(&map, &c, &targets, invalid, &Default::default(), &mut rng).is_err()
        );
        invalid.source = 0;
        invalid.points = f32::NAN;
        assert!(
            teammate_short(&map, &c, &targets, invalid, &Default::default(), &mut rng).is_err()
        );
        assert_eq!(
            serde_json::to_value(&rng).unwrap(),
            serde_json::to_value(initial_rng).unwrap()
        );
    }
    #[test]
    fn second_carry_search_can_enable_trick_after_entering_am_zone() {
        let (_, mut c) = fixture();
        let map = Map::new(
            vec![
                man(0, 0, [4, 3], "am"),
                man(1, 0, [11, 3], "gk"),
                man(1, 1, [8, 5], "cm"),
            ],
            0,
        )
        .unwrap();
        c.enable_skill = false;
        assert!(
            !crate::native_ai_trick::find(&map, 0, false, false)
                .unwrap()
                .enabled
        );
        let targets = append(&map, &c, Action::Power, &[[6, 3]]).unwrap();
        let out = same_player_short(
            &map,
            &c,
            &targets,
            3.,
            0,
            &mut Generator::from_native_seed(42),
        )
        .unwrap();
        assert!(out
            .plans
            .iter()
            .any(|p| p.len() == 4 && matches!(p[2], Item::Trick(_))));
    }
    #[test]
    fn unreachable_refined_shot_keeps_native_delivery_only_alternatives() {
        let (_, mut c) = fixture();
        let map = Map::new(
            vec![
                man(0, 0, [5, 3], "cm"),
                man(0, 1, [8, 3], "cm"),
                man(1, 0, [11, 3], "gk"),
            ],
            0,
        )
        .unwrap();
        c.actor = 1;
        c.keeper = 2;
        c.enable_skill = false;
        // Cannon refinement enumerates a ray, including origins farther than
        // one carry from the prepared receiver. Ordinary shot level zero only
        // returns the prepared square and therefore cannot exercise this case.
        let targets = append(&map, &c, Action::Cannon, &[[9, 3]]).unwrap();
        let mut d = Delivery {
            source: 0,
            maximum: [11, 3],
            points: 3.,
            depth: 0,
            thrower: None,
            refine: false,
        };
        let mut first = Generator::from_native_seed(42);
        let mut second = first.clone();
        let plain = teammate_short(&map, &c, &targets, d, &Default::default(), &mut first).unwrap();
        d.refine = true;
        let refined =
            teammate_short(&map, &c, &targets, d, &Default::default(), &mut second).unwrap();
        let delivery_only =
            |p: &Vec<Item>| matches!(p.last(), Some(Item::Pass(_)) | Some(Item::AerialPass(_)));
        assert!(!plain.plans.iter().any(delivery_only));
        assert!(refined.plans.iter().any(delivery_only));
        assert!(refined.raw.len() > plain.raw.len());
    }
    #[test]
    fn gather_preserves_order_skill_gates_keeper_luck_and_unread_corner_argument() {
        let (mut map, mut c) = fixture();
        assert_eq!(
            gather(&map, &c).unwrap(),
            [
                Action::Cannon,
                Action::Feint,
                Action::Precision,
                Action::Power,
                Action::Dribble
            ]
        );
        c.enable_skill = false;
        assert_eq!(
            gather(&map, &c).unwrap(),
            [Action::Precision, Action::Power, Action::Dribble]
        );
        c.enable_skill = true;
        map.players[1]
            .values
            .put("luck_bonus", crate::roster::Value::Number(1.))
            .unwrap();
        assert_eq!(
            gather(&map, &c).unwrap(),
            [Action::Precision, Action::Power, Action::Dribble]
        );
        c.corner_kick = true;
        assert!(gather(&map, &c).unwrap().is_empty());
        map.players[1]
            .values
            .put("luck_bonus", crate::roster::Value::Number(0.))
            .unwrap();
        c.use_corner_kick = false;
        c.use_kick = false;
        assert_eq!(gather(&map, &c).unwrap(), [Action::CornerMaple]);
        c.out_kick = true;
        assert!(gather(&map, &c).unwrap().is_empty());
        c.carrier = None;
        c.use_kick = true;
        assert!(gather(&map, &c).unwrap().contains(&Action::Precision));
    }
    #[test]
    fn running_kick_gather_uses_reject_callback_not_origin_availability() {
        let (map, c) = fixture();
        let mut players = map.players;
        players[1]
            .values
            .put("p", crate::roster::Value::Vector(vec![10., 3.]))
            .unwrap();
        players.insert(1, man(0, 1, [11, 3], "cm"));
        let map = Map::new(players, 0).unwrap();
        let c = Context { keeper: 2, ..c };
        assert!(gather(&map, &c).unwrap().contains(&Action::Run));
        assert!(find_kick(&map, &c, &[Action::Run], 0, false)
            .unwrap()
            .is_empty());
    }
    #[test]
    fn no_replace_keeps_actor_origin_but_excludes_all_other_occupied_points_and_wall() {
        let (map, mut c) = fixture();
        let mut players = map.players;
        players.insert(1, man(0, 1, [9, 2], "cm"));
        players.push(man(1, 1, [9, 3], "cm"));
        let map = Map::new(players, 0).unwrap();
        c.keeper = 2;
        c.wall = Some([9, 4]);
        let unfiltered = find_kick(&map, &c, &[Action::Precision], 1, false).unwrap();
        assert!(unfiltered.iter().any(|x| x.origin == [9, 2]));
        assert!(unfiltered.iter().any(|x| x.origin == [9, 3]));
        assert!(unfiltered.iter().all(|x| x.origin != [9, 4]));
        let filtered = find_kick(&map, &c, &[Action::Precision], 1, true).unwrap();
        assert!(filtered
            .iter()
            .all(|x| ![[9, 2], [9, 3], [9, 4]].contains(&x.origin)));
        assert_eq!(
            find_kick(&map, &c, &[Action::Precision], 0, true).unwrap()[0].origin,
            [8, 3]
        );
    }
    #[test]
    fn removed_origins_do_not_invoke_unavailable_chance_callback_and_refinement_is_empty_only() {
        let (map, mut c) = fixture();
        c.wall = Some([10, 3]);
        c.local = None;
        assert!(find_kick(&map, &c, &[Action::Feint], 0, false)
            .unwrap()
            .is_empty());
        assert!(find_kick(&map, &c, &[Action::Feint], 1, false).is_err());
        let (_, c) = fixture();
        let previous = find_kick(&map, &c, &[Action::Feint], 0, false).unwrap()[0];
        assert!(refine(&map, &c, previous, 0).unwrap().is_empty());
        assert_eq!(
            refine(&map, &c, previous, 1)
                .unwrap()
                .iter()
                .map(|c| c.origin)
                .collect::<Vec<_>>(),
            [[10, 2], [10, 4]]
        );
    }
    #[test]
    fn cannon_preliminary_is_one_without_skill_trace_or_local_context() {
        let (map, mut c) = fixture();
        c.local = None;
        let list = find_kick(&map, &c, &[Action::Cannon], 0, false).unwrap();
        assert!(!list.is_empty());
        assert!(list.iter().all(|c| c.chance == 1. && c.bonus == 0.));
        let mut board = map.clone();
        assert!(plan::evaluate(
            &mut board,
            &[list.iter().find(|c| c.origin == [8, 3]).unwrap().item],
            &crate::native_ai_movement_extra::tests::context([8, 3])
        )
        .is_err());
    }
    #[test]
    fn olympic_curve_counter_order_and_empty_trace_keep_native_probability_and_bonus() {
        let (map, mut c) = fixture();
        let mut players = map.players;
        players.push(man(1, 1, [10, 1], "cm"));
        let mut map = Map::new(players, 0).unwrap();
        c.corner_kick = true;
        let list = staged(&map, &c).unwrap();
        assert_eq!(list.len(), 3); // enum_corner_basic ignores origin level.
        assert!(list.iter().all(|c| c.origin == [11, 0]));
        assert_eq!(
            (list[0].chance, list[0].bonus),
            ((11f32 / 20.) * (11f32 / 20.), 1.)
        );
        let before = serde_json::to_value(&map).unwrap();
        let out = plan::evaluate(
            &mut map,
            &[list[0].item],
            &crate::native_ai_movement_extra::tests::context([8, 3]),
        )
        .unwrap();
        assert!(!out.failed);
        assert_eq!(out.features.kick, list[0].chance);
        assert_eq!(out.features.chance, 1.);
        assert_eq!(out.features.act, 3.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn attack_maximum_ignores_keeper_and_keeps_native_last_farthest_row() {
        for team in 0..2 {
            let mirror = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
            let map = Map::new(
                vec![
                    man(team, 0, mirror([5, 3]), "cm"),
                    man(1 - team, 0, mirror([11, 3]), "gk"),
                    man(1 - team, 1, mirror([9, 1]), "cm"),
                    man(1 - team, 2, mirror([9, 5]), "cm"),
                ],
                team,
            )
            .unwrap();
            let (_, mut c) = fixture();
            assert_eq!(attack_maximum(&map, &c).unwrap(), mirror([9, 1]));
            c.out_kick = true;
            assert_eq!(attack_maximum(&map, &c).unwrap(), mirror([11, 3]));
        }
    }
    #[test]
    fn third_layer_branch_preserves_rng_map_and_exact_route_length() {
        let (map, mut c) = fixture();
        c.enable_skill = false;
        let before = serde_json::to_value(&map).unwrap();
        let targets = staged(&map, &c).unwrap();
        let mut rng = Generator::from_native_seed(42);
        let mut expected = rng.clone();
        let mut host = crate::native_ai_menu::MovementHost {
            enable_skill: false,
            age: 0.,
            local: c.local.clone(),
        };
        let reached =
            crate::native_ai_reach::find(&map, 0, true, 3, 3., &mut expected, &mut host).unwrap();
        let count = targets
            .iter()
            .filter(|c| reached.join_exact(c.origin, 3).unwrap().is_some())
            .count();
        let out = three_step(&map, &c, &targets, 4., 0, &mut rng).unwrap();
        assert!(count > 0);
        assert_eq!(out.plans.len(), count);
        assert!(out.plans.iter().all(|p| p.len() == 4));
        assert_eq!(out.raw, reached.raw);
        assert_eq!(
            serde_json::to_value(&rng).unwrap(),
            serde_json::to_value(&expected).unwrap()
        );
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        let scored = plan::rank(
            &mut map.clone(),
            &out.plans,
            &plan::Context {
                points: 4.,
                initial_ball: [8, 3],
                focal_player: 0,
                flight: Default::default(),
                skill: c.local.clone(),
                capture: None,
            },
            crate::native_ai_rank::Context {
                category: crate::native_ai_values::Category::Kick,
                turn_left: 5.,
                own_goal: [0, 3],
                restart: Default::default(),
            },
        )
        .unwrap();
        assert!(scored.iter().any(|s| s.value > 0.));
        c.first_move = true;
        let unchanged = serde_json::to_value(&rng).unwrap();
        assert!(three_step(&map, &c, &targets, 3., 0, &mut rng)
            .unwrap()
            .plans
            .is_empty());
        assert_eq!(serde_json::to_value(&rng).unwrap(), unchanged);
    }
    #[test]
    fn opening_short_branch_still_consumes_both_reach_searches_and_keeps_only_direct_shots() {
        let (map, mut c) = fixture();
        c.enable_skill = false;
        c.first_move = true;
        let before = serde_json::to_value(&map).unwrap();
        let targets = staged(&map, &c).unwrap();
        let mut rng = Generator::from_native_seed(12);
        let mut expected = rng.clone();
        let mut host = crate::native_ai_menu::MovementHost {
            enable_skill: false,
            age: 0.,
            local: c.local.clone(),
        };
        let one =
            crate::native_ai_reach::find(&map, 0, true, 1, 2., &mut expected, &mut host).unwrap();
        let two =
            crate::native_ai_reach::find(&map, 0, true, 2, 2., &mut expected, &mut host).unwrap();
        let out = same_player_short(&map, &c, &targets, 3., 0, &mut rng).unwrap();
        assert!(!out.plans.is_empty());
        assert!(out.plans.iter().all(|p| p.len() == 1));
        assert!(!out.raw.is_empty());
        assert_eq!(
            out.raw,
            one.raw.into_iter().chain(two.raw).collect::<Vec<_>>()
        );
        assert_eq!(
            serde_json::to_value(&rng).unwrap(),
            serde_json::to_value(&expected).unwrap()
        );
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        c.first_move = false;
        c.breach_kick = true;
        let out = same_player_short(&map, &c, &targets, 3., 0, &mut rng).unwrap();
        assert!(out
            .plans
            .iter()
            .all(|p| matches!(p[0],Item::Shot(s) if s.free_kick)));
        assert!(targets
            .iter()
            .all(|c| !matches!(c.item,Item::Shot(s) if s.free_kick)));
    }
    #[test]
    fn learned_layoff_allows_projected_move_even_when_global_skills_are_disabled() {
        let (mut map, mut c) = fixture();
        c.enable_skill = false;
        let targets = staged(&map, &c).unwrap();
        let mut rng = Generator::from_native_seed(12);
        let without = same_player_short(&map, &c, &targets, 1., 0, &mut rng).unwrap();
        assert!(without.raw.is_empty());
        assert!(without.plans.iter().all(|p| p.len() == 1));
        map.players[0]
            .values
            .member_mut("skill")
            .unwrap()
            .put("pfw", crate::roster::Value::Number(1.))
            .unwrap();
        let with = same_player_short(&map, &c, &targets, 1., 0, &mut rng).unwrap();
        assert!(!with.raw.is_empty());
        assert!(with.plans.iter().any(|p| p.len() > 1));
        // Native ranking, rather than the constructor, rejects an over-budget
        // move/shot candidate produced by this preparation allowance.
        let plans = with
            .plans
            .into_iter()
            .filter(|p| p.len() > 1)
            .collect::<Vec<_>>();
        let out = plan::rank(
            &mut map,
            &plans,
            &plan::Context {
                points: 1.,
                initial_ball: [8, 3],
                focal_player: 0,
                flight: Default::default(),
                skill: c.local.clone(),
                capture: None,
            },
            crate::native_ai_rank::Context {
                category: crate::native_ai_values::Category::Kick,
                turn_left: 5.,
                own_goal: [0, 3],
                restart: Default::default(),
            },
        )
        .unwrap();
        assert!(out.iter().all(|p| p.value == -100.));
    }
    #[test]
    fn short_branch_prepends_tricks_at_original_and_projected_origins_without_extra_rng() {
        let (map, mut c) = fixture();
        let mut players = map.players;
        players[0]
            .values
            .put("class", crate::roster::Value::Text("am".into()))
            .unwrap();
        players.push(man(1, 1, [10, 5], "cm"));
        let map = Map::new(players, 0).unwrap();
        let before = serde_json::to_value(&map).unwrap();
        let targets = staged(&map, &c).unwrap();
        let mut rng = Generator::from_native_seed(15);
        let mut other = rng.clone();
        let with = same_player_short(&map, &c, &targets, 3., 0, &mut rng).unwrap();
        assert!(with.plans.iter().any(|p| matches!(p[0], Item::Trick(_))));
        assert!(with
            .plans
            .iter()
            .any(|p| p.iter().skip(1).any(|c| matches!(c, Item::Trick(_)))));
        c.trick_used = true;
        let without = same_player_short(&map, &c, &targets, 3., 0, &mut other).unwrap();
        assert!(without
            .plans
            .iter()
            .all(|p| p.iter().all(|c| !matches!(c, Item::Trick(_)))));
        assert!(with.plans.len() > without.plans.len());
        assert_eq!(with.raw, without.raw);
        assert_eq!(
            serde_json::to_value(&rng).unwrap(),
            serde_json::to_value(&other).unwrap()
        );
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        let ranked = plan::rank(
            &mut map.clone(),
            &with.plans,
            &plan::Context {
                points: 3.,
                initial_ball: [8, 3],
                focal_player: 0,
                flight: Default::default(),
                skill: c.local.clone(),
                capture: None,
            },
            crate::native_ai_rank::Context {
                category: crate::native_ai_values::Category::Kick,
                turn_left: 5.,
                own_goal: [0, 3],
                restart: Default::default(),
            },
        )
        .unwrap();
        assert!(ranked.iter().any(|p| p.value > 0.));
    }
    #[test]
    fn short_branch_keeps_negative_projected_budget_after_a_loose_ball_pickup() {
        let (map, mut c) = fixture();
        c.enable_skill = false;
        let targets = staged(&map, &c).unwrap();
        let mut rng = Generator::from_native_seed(12);
        let mut expected = rng.clone();
        let mut host = crate::native_ai_menu::MovementHost {
            enable_skill: false,
            age: 0.,
            local: c.local.clone(),
        };
        let one =
            crate::native_ai_reach::find(&map, 0, true, 1, -1., &mut expected, &mut host).unwrap();
        let two =
            crate::native_ai_reach::find(&map, 0, true, 2, -1., &mut expected, &mut host).unwrap();
        let out = same_player_short(&map, &c, &targets, 1., 1, &mut rng).unwrap();
        assert!(!out.raw.is_empty());
        assert_eq!(
            out.raw,
            one.raw.into_iter().chain(two.raw).collect::<Vec<_>>()
        );
        assert_eq!(
            serde_json::to_value(&rng).unwrap(),
            serde_json::to_value(&expected).unwrap()
        );
    }
}
