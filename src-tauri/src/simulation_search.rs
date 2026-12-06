//! Bounded human-side best-response search against the fixed native opponent.
//! Every candidate sees the same supplied checkpoints. No AI objective, lineup
//! or private selection rule is optimized on the opposing side.
use crate::{
    format::Result,
    roster::Value,
    simulation::{self, Objectives, Rules, State},
    simulation_adversarial::{self as adversarial, LineupEdit, SetupPlayer, Strategy},
    simulation_metrics::{self, TeamMetrics},
    turn_search::Priority,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Options {
    pub generations: usize,
    pub candidates_per_generation: usize,
    pub elites: usize,
    /// Counts actual full-match attempts, including incomplete native runs.
    pub match_budget: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            generations: 4,
            candidates_per_generation: 12,
            elites: 2,
            match_budget: 64,
        }
    }
}
#[derive(Clone, Serialize)]
pub struct Outcome {
    #[serde(skip)]
    pub(crate) setpiece_opportunity:bool,
    #[serde(skip)]
    pub(crate) opponent_corner_goal:bool,
    #[serde(skip)]
    pub(crate) rest_opportunity:bool,
    #[serde(skip)]
    pub(crate) late_rest_opportunity:bool,
    #[serde(skip)]
    pub(crate) late_lead_opportunity:bool,
    #[serde(skip)]
    pub(crate) late_chase_opportunity:bool,
    #[serde(skip)]
    pub(crate) reserve_choice_opportunity:bool,
    #[serde(skip)]
    pub(crate) manager_change_opportunity:bool,
    #[serde(skip)]
    pub(crate) possession_exit_opportunity:bool,
    #[serde(skip)]
    pub(crate) injury_formation:Option<crate::preparation_refinement::Evidence>,
    pub reused_scenario: Option<usize>,
    pub scenario: usize,
    pub complete: bool,
    pub stop: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<crate::simulation_failure::Failure>,
    pub score: [f32; 2],
    #[serde(skip_serializing_if="Option::is_none")]
    pub cup_result:Option<crate::cup_match::Outcome>,
    pub utility: f64,
    pub benefits: [f64; 11],
    pub metrics: TeamMetrics,
    pub decisions: usize,
    pub replays: usize,
    pub elapsed_ms: u64,
}
#[derive(Clone,Serialize)]
pub struct Evaluation {
    pub strategy: Strategy,
    pub generation: usize,
    pub outcomes: Vec<Outcome>,
    pub complete: bool,
    pub worst_utility: Option<f64>,
    pub mean_utility: Option<f64>,
    pub worst_benefits: Option<[f64; 11]>,
    pub invalid: Option<String>,
}
/// Keep the additional development objective in Pareto reports without changing
/// the legacy eleven-component native-stat vector.
pub(crate) fn dominates(a:&Evaluation,b:&Evaluation,weights:&Objectives)->bool {
    let (Some(x),Some(y))=(a.worst_benefits,b.worst_benefits) else{return false};
    if weights.development==0. {return simulation_metrics::dominates(&x,&y);}
    let development=|e:&Evaluation|e.outcomes.iter().map(|o|o.metrics.development_xp).fold(f64::INFINITY,f64::min);
    let loans=|e:&Evaluation|e.outcomes.iter().map(|o|o.metrics.loan_appearances).fold(f64::INFINITY,f64::min);
    let (d,e)=(development(a),development(b));
    let (l,m)=(loans(a),loans(b));
    x.iter().zip(&y).all(|(x,y)|x>=y) && d>=e && l>=m && (d>e||l>m||x.iter().zip(&y).any(|(x,y)|x>y))
}
#[derive(Clone,Serialize)]
pub struct Search {
    pub scenario_count: usize,
    pub scoring_objectives: Objectives,
    pub settings: Options,
    pub evaluations: Vec<Evaluation>,
    pub selected: Option<usize>,
    pub pareto_front: Vec<usize>,
    pub generations: Vec<Vec<usize>>,
    pub matches: usize,
    pub duplicate_candidates: usize,
    pub reused_matches: usize,
    pub stop: String,
    pub elapsed_ms: u64,
}
/// Physical side of reporting/policy club zero, which is the human subject of
/// this native-opponent search. Physical geometry and generator state stay put.
pub fn human_side(s:&State)->Result<usize> {
    if !matches!(s.sides,[0,1]|[1,0]) {return Err("Invalid preparation club mapping".into());}
    let side=s.sides.iter().position(|&club|club==0).unwrap();
    if !s.draw_snapshot.human[side] || s.draw_snapshot.human[1-side] {
        return Err("Preparation search must map the human team to policy club zero".into());
    }
    Ok(side)
}
fn roster(s: &State) -> Result<&crate::roster::Capture> {
    s.contact_context.restarts[human_side(s)?]
        .roster
        .as_ref()
        .ok_or("Missing human squad".into())
}
pub(crate) fn identity(s: &State) -> Result<Vec<u8>> {
    let r = roster(s)?;
    // Ignore placement, current energy and class-primary labels. Stable native
    // player order and immutable identity/base attributes must still agree.
    let fields = [
        "name", "team", "age", "genius", "param", "class", "number", "nation",
    ];
    let players = r
        .players
        .iter()
        .map(|p| {
            Value::Object(
                fields
                    .iter()
                    .filter_map(|k| p.member(k).map(|v| ((*k).into(), v.clone())))
                    .collect(),
            )
        })
        .collect::<Vec<_>>();
    serde_json::to_vec(&players).map_err(|e| e.to_string())
}
pub fn current_lineup(s: &State) -> Result<Vec<SetupPlayer>> {
    let r = roster(s)?;
    let mut out = vec![];
    for active in &r.active {
        let id = active.manage_id as usize;
        let p = r.players.get(id).ok_or("Invalid active squad identity")?;
        let Value::Vector(tile) = p.required("placement")? else {
            return Err("Missing squad placement".into());
        };
        let placement: [f32; 2] = tile
            .clone()
            .try_into()
            .map_err(|_| "Invalid squad placement")?;
        out.push(SetupPlayer {
            manage_id: id,
            placement,
            primary_class: p.selected_class()?,
        });
    }
    out.sort_by_key(|p| p.manage_id);
    Ok(out)
}
/// Native positional role counts (GK/D/M/F), independent of player identity.
pub(crate) fn formation_shape(state:&State,strategy:&Strategy)->Result<[usize;4]> {
    let deployed=deploy(state,strategy)?;let mut counts=[0;4];
    for player in current_lineup(&deployed)? {counts[crate::formation_placement::position(player.placement,0.)?.role]+=1;}
    Ok(counts)
}
/// One unseen legal shape change in the existing interleaved proposal order.
pub(crate) fn formation_candidate(state:&State,parent:&Strategy,seen:&BTreeSet<Vec<u8>>)->Result<Option<Strategy>> {
    let original=formation_shape(state,parent)?;
    Ok(first_distinct_formation(state,original,neighbors_filtered(state,parent,usize::MAX,seen,&mut 0,false,Some(4))?))
}
/// Additional role-count diversity, preferring coordinated native rebuilds.
/// Shape exclusion is separate from strategy exclusion: a different player
/// permutation with identical role counts must not consume this coverage pass.
pub(crate) fn distinct_formation_candidates(
    state: &State,
    parent: &Strategy,
    seen: &BTreeSet<Vec<u8>>,
    excluded: &BTreeSet<[usize; 4]>,
    limit: usize,
) -> Result<Vec<([usize; 4], Strategy)>> {
    if limit == 0 {
        return Ok(vec![]);
    }
    let mut candidates =
        neighbors_filtered(state, parent, usize::MAX, seen, &mut 0, false, Some(4))?;
    candidates.sort_by_key(|c| !matches!(c.edits.as_slice(), [LineupEdit::Setup { .. }]));
    let mut shapes = excluded.clone();
    let mut out = vec![];
    for candidate in candidates {
        let Ok(shape) = formation_shape(state, &candidate) else {
            continue;
        };
        if !shapes.insert(shape) {
            continue;
        }
        out.push((shape, candidate));
        if out.len() == limit {
            break;
        }
    }
    Ok(out)
}
fn first_distinct_formation(state:&State,original:[usize;4],candidates:Vec<Strategy>)->Option<Strategy> {
    candidates.into_iter().find(|candidate|formation_shape(state,candidate).is_ok_and(|shape|shape!=original))
}
pub(crate) fn canonical(s: &State, mut candidate: Strategy) -> Result<Strategy> {
    // None means retain each scenario's opponent-aware preparation. Turning
    // it into scenario zero's lineup silently freezes every other matchup.
    if candidate.lineup.is_none() { return Ok(candidate); }
    if !candidate.edits.is_empty() { return Err("Choose a fixed lineup or adaptive edits, not both".into()); }
    let r = roster(s)?;
    let mut lineup = candidate
        .lineup
        .take()
        .map(Ok)
        .unwrap_or_else(|| current_lineup(s))?;
    for p in &mut lineup {
        if p.primary_class.is_none() {
            p.primary_class = r
                .players
                .get(p.manage_id)
                .ok_or("Invalid squad identity")?
                .selected_class()?;
        }
    }
    lineup.sort_by_key(|p| p.manage_id);
    candidate.lineup = Some(lineup);
    Ok(candidate)
}
pub(crate) fn key(s: &Strategy) -> Result<Vec<u8>> {
    // Labels describe provenance, not behavior. Canonical lineups also make
    // two different mutation paths to the same deployment share one payoff.
    let bytes =
        serde_json::to_vec(&(&s.policy, &s.objectives, &s.lineup, &s.management, &s.edits, &s.talks)).map_err(|e| e.to_string())?;
    Ok(Sha256::digest(bytes).to_vec())
}
/// Apply a selected human deployment to a cloned pre-kickoff checkpoint.
/// This does not advance RNG, write a save, or replace the native opponent.
pub fn deploy(initial: &State, strategy: &Strategy) -> Result<State> {
    if human_side(initial).is_err()
        || initial
            .contact_context
            .restarts
            .iter()
            .any(|r| r.phase.is_some())
        || initial.contact_context.game.duration != 0.
        || initial.contact_context.turn_state.as_ref().is_none_or(|t| t.period != 1 || t.terminated)
    {
        return Err("Deployment requires the original human side at a pre-match checkpoint".into());
    }
    if initial
        .native_ai_snapshot
        .as_ref()
        .is_some_and(|ai| ai.teams.iter().any(|t| t.armed || t.idea.is_some()))
    {
        return Err(
            "Pre-match deployment cannot preserve an armed or persistent native match plan".into(),
        );
    }
    strategy.management.validate()?;
    let candidate = canonical(initial, strategy.clone())?;
    let fixed = Strategy {talks:None,
        label: "Fixed native AI".into(),
        policy: strategy.policy.clone(),
        objectives: strategy.objectives,
        management: Default::default(), edits: vec![], lineup: None,
    };
    adversarial::apply_lineups(initial, &[&candidate, &fixed])
}
fn eligible(p: &Value, match_id: &str) -> Result<bool> {
    Ok(!p.member("trauma").is_some_and(Value::truthy)
        && !crate::roster::card_status(p, match_id)?.banned)
}
pub(crate) fn development_candidates(state:&State,parent:&Strategy)->Result<Vec<Strategy>> {
    let mut development=parent.clone();development.objectives.development=1.;
    development.policy.priority=Priority::PlayerDevelopment;
    let mut candidates=neighbors_filtered(state,&development,2,&BTreeSet::new(),&mut 0,false,Some(3))?;
    let mut rotation=development;
    rotation.label.push_str(" / development rotation after halftime");
    rotation.management=crate::simulation_manager::Policy::TacticalRest{earliest_minute:46,below_energy:100,
        minimum_gain:0,reserve_choice:crate::simulation_manager::ReserveChoice::Development};
    if rotation.management!=parent.management {candidates.push(rotation);}
    Ok(candidates)
}
/// Deterministic, interleaved mutation families. A small batch therefore
/// considers tactics, classes, reserves, formation and player-position swaps.
/// Adaptive parents keep edits relative to each opponent's prepared lineup.
#[cfg(test)]
fn neighbors(state:&State,parent:&Strategy,limit:usize,seen:&BTreeSet<Vec<u8>>,duplicates:&mut usize)->Result<Vec<Strategy>> {
    neighbors_with_native_review(state,parent,limit,seen,duplicates,false)
}
#[cfg(test)]
fn neighbors_with_native_review(
    state: &State,
    parent: &Strategy,
    limit: usize,
    seen: &BTreeSet<Vec<u8>>,
    duplicates: &mut usize,
    allow_native_reply_review: bool,
) -> Result<Vec<Strategy>> {
    neighbors_filtered(state,parent,limit,seen,duplicates,allow_native_reply_review,None)
}
fn neighbors_filtered(
    state: &State,
    parent: &Strategy,
    limit: usize,
    seen: &BTreeSet<Vec<u8>>,
    duplicates: &mut usize,
    allow_native_reply_review: bool,
    family_filter: Option<usize>,
) -> Result<Vec<Strategy>> {
    neighbors_generated(
        state,
        parent,
        limit,
        seen,
        duplicates,
        allow_native_reply_review,
        family_filter,
        family_filter,
    )
}
// Separate generation from final selection so tests can compare the pruned
// implementation against the original eager generation path.
fn neighbors_generated(
    state: &State,
    parent: &Strategy,
    limit: usize,
    seen: &BTreeSet<Vec<u8>>,
    duplicates: &mut usize,
    allow_native_reply_review: bool,
    family_filter: Option<usize>,
    generate_filter: Option<usize>,
) -> Result<Vec<Strategy>> {
    let wants = |family| generate_filter.is_none_or(|selected| selected == family);
    let prepared = deploy(state, parent)?;
    let r = roster(&prepared)?;
    // Rank the actual parent deployment, including prior class changes.
    // Adaptive mutations remain relative to each scenario's prepared lineup.
    let mut fixed_parent = parent.clone();
    if fixed_parent.lineup.is_none() {
        fixed_parent.lineup = Some(current_lineup(&prepared)?);
        fixed_parent.edits.clear();
    }
    let fixed_parent = canonical(state, fixed_parent)?;
    let lineup = fixed_parent.lineup.as_ref().unwrap();
    let mut planning_rng = state.draw_snapshot.generator.clone();
    let parameters = crate::formation::ScoreParameters {
        match_id: r.match_id.clone().unwrap_or_default(),
        ..Default::default()
    };
    let scores = if wants(3) {
        r.players
            .iter()
            .map(|p| {
                crate::formation::evaluate(
                    p,
                    &parameters,
                    crate::formation::ScoreOptions {
                        repair: true,
                        ban: true,
                        ..Default::default()
                    },
                    None,
                    &mut planning_rng,
                    &mut vec![],
                )
                .map(|s| s.score)
            })
            .collect::<Result<Vec<_>>>()?
    } else {
        vec![]
    };
    let reserves = if wants(3) {
        r.players
            .iter()
            .enumerate()
            .filter_map(|(id, p)| {
                if lineup.iter().any(|x| x.manage_id == id) {
                    return None;
                }
                match eligible(p, r.match_id.as_deref().unwrap_or("")) {
                    Ok(true) => Some(Ok(id)),
                    Ok(false) => None,
                    Err(e) => Some(Err(e)),
                }
            })
            .collect::<Result<Vec<_>>>()?
    } else {
        vec![]
    };
    // Ordinals spread class/position proposals across players. Replacements
    // are separately ranked by role-score gain across the whole squad.
    let mut families: [Vec<(usize, Strategy)>; 7] = std::array::from_fn(|_| vec![]);
    // Quote on the unspent account before any full-match work. First try one
    // boundary at a time, then combinations. Locked/unaffordable choices and
    // Important replacements never consume a match attempt.
    if wants(1) {
        if let Some(manager) = &state.manager_motivation {
            if let Some(template) = &manager.preparation {
                use crate::{manager_motivation::Kind, simulation_adversarial::Talks};
                let baseline = parent.talks.unwrap_or(Talks {
                    kickoff: manager.account.selected[0].map(|m| m.id),
                    halftime: None,
                });
                let choices = [
                    None,
                    Some(Kind::Yell),
                    Some(Kind::Inspire),
                    Some(Kind::Relax),
                    Some(Kind::Important),
                ];
                let mut plans = vec![];
                for choice in choices {
                    plans.push(Talks {
                        kickoff: choice,
                        ..baseline
                    });
                    plans.push(Talks {
                        halftime: choice,
                        ..baseline
                    });
                }
                for kickoff in choices {
                    for halftime in choices {
                        plans.push(Talks { kickoff, halftime });
                    }
                }
                let mut unique = vec![baseline];
                for talks in plans {
                    if unique.contains(&talks) {
                        continue;
                    }
                    unique.push(talks);
                    let Ok((paid, _)) = template.kickoff_account(talks.kickoff) else {
                        continue;
                    };
                    if paid.commit(2, talks.halftime).is_err() {
                        continue;
                    }
                    let mut candidate = parent.clone();
                    candidate.talks = Some(talks);
                    candidate.label = format!(
                        "{} / talks {:?}/{:?}",
                        parent.label, talks.kickoff, talks.halftime
                    );
                    families[1].push((families[1].len(), candidate));
                }
            }
        }
    }
    // Spend scarce full-match attempts on the largest role-score gains first,
    // rather than always replacing the lowest campaign-index starter. These
    // native formation scores rank proposals only; completed matches decide.
    let mut replacements = vec![];
    // Joint proposals cross the one-player local-search barrier. Resolve each
    // against its own scenario, never freeze scenario zero's generated XI.
    // Only distinct legal deployments enter the full-match shortlist.
    if wants(4) {
        let mut deployments = BTreeSet::new();
        deployments.insert(serde_json::to_vec(lineup).map_err(|e| e.to_string())?);
        let mut setups = vec![];
        for (use_top, defense_preset) in [
            (true, 0),
            (false, 0),
            (false, 1),
            (false, 2),
            (false, 3),
            (false, 4),
        ] {
            let mut c = parent.clone();
            c.lineup = None;
            c.edits = vec![LineupEdit::Setup {
                use_top,
                defense_preset,
            }];
            c.label = if use_top {
                format!("{} / rebuild opponent-aware", parent.label)
            } else {
                format!("{} / rebuild preset {defense_preset}", parent.label)
            };
            if let Ok(deployed) = deploy(state, &c) {
                let deployment =
                    serde_json::to_vec(&current_lineup(&deployed)?).map_err(|e| e.to_string())?;
                if deployments.insert(deployment) {
                    // Geometry/skill opening analysis is cheap: no turns,
                    // forecasts or RNG draws. Rank every setup by its actual
                    // matchup, rather than granting the native template priority.
                    let matchup=crate::formation_matchup::assess(&deployed).ok();
                    setups.push((use_top,matchup,c));
                }
            }
        }
        setups.sort_by(|a,b|match (&a.1,&b.1) {
            (Some(a),Some(b))=>a.compare(b),
            (Some(_),None)=>std::cmp::Ordering::Less,
            (None,Some(_))=>std::cmp::Ordering::Greater,
            _=>std::cmp::Ordering::Equal,
        });
        for (ordinal,(_,_,candidate)) in setups.into_iter().enumerate() {
            families[4].push((ordinal*2,candidate));
        }
    }
    if wants(0) {
        if allow_native_reply_review {
            let mut c = parent.clone();
            c.policy.native_reply_review = !parent.policy.native_reply_review;
            if !c.policy.native_reply_review {
                c.policy.native_health_review = false;
            }
            c.label = format!(
                "{} / native goal veto {}",
                parent.label, c.policy.native_reply_review
            );
            families[0].push((0, c));
        }
        for priority in [
            Priority::Win,
            Priority::Balanced,
            Priority::PositionalXp,
            Priority::Energy,
            Priority::PlayerDevelopment,
        ] {
            if priority == parent.policy.priority {
                continue;
            }
            let mut c = parent.clone();
            c.label = format!("{} / {priority:?}", parent.label);
            c.policy.priority = priority;
            families[0].push((families[0].len(), c));
        }
        for (beam, depth, budget) in [(1, 1, 24), (2, 2, 48), (2, 3, 72)] {
            if (
                parent.policy.beam_width,
                parent.policy.max_actions,
                parent.policy.replay_budget,
            ) == (beam, depth, budget)
            {
                continue;
            }
            let mut c = parent.clone();
            c.label = format!("{} / search {beam}x{depth}/{budget}", parent.label);
            c.policy.beam_width = beam;
            c.policy.max_actions = depth;
            c.policy.replay_budget = budget;
            families[0].push((families[0].len(), c));
        }
    }
    if wants(6) {
        use crate::simulation_manager::Policy as Manager;
        for manager in [
            Manager::Tactical,
            Manager::Preserve,
            Manager::Rest {
                reserve_choice:Default::default(),
                earliest_minute: 46,
                below_energy: 80,
                minimum_gain: 10,
            },
            Manager::Rest {
                reserve_choice:Default::default(),
                earliest_minute: 60,
                below_energy: 65,
                minimum_gain: 10,
            },
            Manager::Rest {
                reserve_choice:Default::default(),
                earliest_minute: 75,
                below_energy: 50,
                minimum_gain: 15,
            },
        ] {
            if manager == parent.management {
                continue;
            }
            let mut c = parent.clone();
            c.management = manager;
            c.label = format!("{} / manager {manager:?}", parent.label);
            families[6].push((families[6].len(), c));
        }
    }
    for (slot, assigned) in lineup.iter().enumerate() {
        if wants(2) {
            if let Some(Value::Object(classes) | Value::Table(classes)) =
                r.players[assigned.manage_id].member("class2")
            {
                for (ordinal, (_, class)) in classes.iter().enumerate() {
                    let Some(class) = class.text() else {
                        continue;
                    };
                    if assigned.primary_class.as_deref() == Some(class) {
                        continue;
                    }
                    let mut c = fixed_parent.clone();
                    c.label = format!("{} / class {} {class}", parent.label, assigned.manage_id);
                    c.lineup.as_mut().unwrap()[slot].primary_class = Some(class.into());
                    if parent.lineup.is_none() {
                        c.lineup = None;
                        c.edits = parent.edits.clone();
                        c.edits.push(LineupEdit::Class {
                            manage_id: assigned.manage_id,
                            primary_class: class.into(),
                        });
                    }
                    families[2].push((ordinal, c));
                }
            }
        }
        if wants(3) {
            let role = crate::formation_placement::position(assigned.placement, 0.)?.role;
            let mut order = reserves.clone();
            order.sort_by(|&a, &b| scores[b][role].total_cmp(&scores[a][role]));
            for (ordinal, reserve) in order.into_iter().enumerate() {
                let p = &r.players[reserve];
                let mut c = fixed_parent.clone();
                c.label = format!(
                    "{} / replace {} with {reserve}",
                    parent.label, assigned.manage_id
                );
                c.lineup.as_mut().unwrap()[slot] = SetupPlayer {
                    manage_id: reserve,
                    placement: assigned.placement,
                    primary_class: p.selected_class()?,
                };
                c.lineup.as_mut().unwrap().sort_by_key(|p| p.manage_id);
                if parent.lineup.is_none() {
                    c.lineup = None;
                    c.edits = parent.edits.clone();
                    c.edits.push(LineupEdit::Replace {
                        outgoing: assigned.manage_id,
                        incoming: reserve,
                    });
                }
                let mut gain=scores[reserve][role] - scores[assigned.manage_id][role];
                if parent.objectives.development>0. {
                    let weights=crate::turn_search::development_weights(&state.contact_context,human_side(state)?);
                    // Shortlist usable replacements; full matches decide whether
                    // their opportunities outweigh the performance tradeoff.
                    let old=scores[assigned.manage_id][role];
                    if scores[reserve][role]<old*0.5 {continue;}
                    gain+=(weights[reserve]-weights[assigned.manage_id]) as f32*old.max(1.)*0.5;
                }
                replacements.push((
                    gain,
                    ordinal,
                    c,
                ));
            }
        }
        if assigned.placement == [3., 0.] {
            continue;
        }
        if wants(4) {
            for (ordinal, [dx, dy]) in [
                [-1., 0.],
                [1., 0.],
                [0., -1.],
                [0., 1.],
                [-1., -1.],
                [-1., 1.],
                [1., -1.],
                [1., 1.],
            ]
            .into_iter()
            .enumerate()
            {
                let tile = [assigned.placement[0] + dx, assigned.placement[1] + dy];
                if tile == [3., 0.]
                    || crate::formation_placement::position(tile, 0.).is_err()
                    || lineup.iter().any(|p| p.placement == tile)
                {
                    continue;
                }
                let mut c = fixed_parent.clone();
                c.label = format!(
                    "{} / move {} to {},{}",
                    parent.label, assigned.manage_id, tile[0], tile[1]
                );
                c.lineup.as_mut().unwrap()[slot].placement = tile;
                if parent.lineup.is_none() {
                    c.lineup = None;
                    c.edits = parent.edits.clone();
                    c.edits.push(LineupEdit::Move {
                        manage_id: assigned.manage_id,
                        offset: [dx as i8, dy as i8],
                    });
                }
                families[4].push((ordinal * 2 + 1, c));
            }
        }
        if wants(5) {
            for other in slot + 1..lineup.len() {
                if lineup[other].placement == [3., 0.] {
                    continue;
                }
                let mut c = fixed_parent.clone();
                c.label = format!(
                    "{} / swap {} and {}",
                    parent.label, assigned.manage_id, lineup[other].manage_id
                );
                let l = c.lineup.as_mut().unwrap();
                let first = l[slot].placement;
                l[slot].placement = l[other].placement;
                l[other].placement = first;
                if parent.lineup.is_none() {
                    c.lineup = None;
                    c.edits = parent.edits.clone();
                    c.edits.push(LineupEdit::Swap {
                        first: assigned.manage_id,
                        second: lineup[other].manage_id,
                    });
                }
                families[5].push((other - slot - 1, c));
            }
        }
    }
    replacements.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    families[3] = replacements
        .into_iter()
        .enumerate()
        .map(|(i, (_, _, c))| (i, c))
        .collect();
    if let Some(selected) = family_filter {
        for (index, family) in families.iter_mut().enumerate() {
            if index != selected {
                family.clear();
            }
        }
    }
    let mut out = vec![];
    for family in &mut families {
        family.sort_by_key(|(ordinal, _)| *ordinal);
    }
    let mut local = seen.clone();
    let max = families.iter().map(Vec::len).max().unwrap_or(0);
    for i in 0..max {
        for family in &families {
            if let Some((_, candidate)) = family.get(i) {
                if !local.insert(key(candidate)?) {
                    *duplicates += 1;
                    continue;
                }
                out.push(candidate.clone());
                if out.len() == limit {
                    return Ok(out);
                }
            }
        }
    }
    Ok(out)
}
pub(crate) fn ranked(evaluations: &[Evaluation]) -> Vec<usize> {
    let mut order = evaluations
        .iter()
        .enumerate()
        .filter_map(|(i, e)| e.complete.then_some(i))
        .collect::<Vec<_>>();
    order.sort_by(|&a, &b| {
        evaluations[b]
            .worst_utility
            .unwrap()
            .total_cmp(&evaluations[a].worst_utility.unwrap())
            .then_with(|| {
                evaluations[b]
                    .mean_utility
                    .unwrap()
                    .total_cmp(&evaluations[a].mean_utility.unwrap())
            })
            .then_with(|| {
                evaluations[a]
                    .outcomes
                    .iter()
                    .map(|o| o.replays)
                    .sum::<usize>()
                    .cmp(
                        &evaluations[b]
                            .outcomes
                            .iter()
                            .map(|o| o.replays)
                            .sum::<usize>(),
                    )
            })
            .then(a.cmp(&b))
    });
    order
}
pub(crate) fn evaluate(
    states: &[State],
    strategy: Strategy,
    generation: usize,
    rules: &Rules,
    weights: &Objectives,
    matches: &mut usize,
    budget: usize,
) -> Result<Evaluation> {
    evaluate_collecting(states,strategy,generation,rules,weights,matches,budget,false)
}
pub(crate) fn evaluate_collecting(
    states:&[State],strategy:Strategy,generation:usize,rules:&Rules,weights:&Objectives,
    matches:&mut usize,budget:usize,collect_health:bool,
) -> Result<Evaluation> {
    let fixed = Strategy {talks:None,
        label: "Fixed native AI".into(),
        policy: rules.policies[1].clone(),
        objectives: rules.objectives[1],
        management: Default::default(), edits: vec![], lineup: None,
    };
    let mut evaluation = Evaluation {
        strategy,
        generation,
        outcomes: vec![],
        complete: false,
        worst_utility: None,
        mean_utility: None,
        worst_benefits: None,
        invalid: None,
    };
    let mut cache: BTreeMap<Vec<u8>, Outcome> = BTreeMap::new();
    for (scenario, state) in states.iter().enumerate() {
        let prepared = match adversarial::apply_lineups(state, &[&evaluation.strategy, &fixed]) {
            Ok(s) => s,
            Err(e) => {
                evaluation.invalid = Some(format!("Scenario {scenario}: {e}"));
                break;
            }
        };
        let mut candidate_rules = rules.clone();
        evaluation.strategy.configure_rules(&mut candidate_rules);
        candidate_rules.track_development|=weights.development>0.;
        let input = serde_json::to_vec(&prepared).map_err(|e| e.to_string())?;
        let input_key = Sha256::digest(input).to_vec();
        if let Some(previous) = cache.get(&input_key) {
            let mut outcome = previous.clone();
            outcome.reused_scenario = Some(previous.scenario);
            outcome.scenario = scenario;
            outcome.elapsed_ms = 0;
            outcome.replays = 0;
            evaluation.outcomes.push(outcome);
            continue;
        }
        let retained_key=if crate::simulation_reuse::enabled() {
            simulation::validate(&prepared,&candidate_rules)?;
            Some(crate::simulation_reuse::key(&input_key,&candidate_rules,collect_health)?)
        }else{None};
        if let Some(key)=&retained_key {
            if let Some(outcome)=crate::simulation_reuse::get(key,weights,scenario)? {
                cache.insert(input_key,outcome.clone());evaluation.outcomes.push(outcome);continue;
            }
        }
        if *matches >= budget {
            break;
        }
        let start = Instant::now();
        *matches += 1;
        #[cfg(feature="setpiece-no-change-inspection")]
        crate::preparation_setpiece_inspection::begin(states.len()==1
            && !evaluation.strategy.policy.setpiece_route_review
            && !evaluation.strategy.policy.native_reply_review
            && !evaluation.strategy.policy.native_health_review
            && !evaluation.strategy.policy.corner_route_review);
        let mut report = simulation::run(&prepared, &candidate_rules)?;
        crate::simulation_metrics::include_preparation_energy(&prepared,&mut report.metrics)?;
        #[cfg(feature="setpiece-no-change-inspection")]
        crate::preparation_setpiece_inspection::finish(key(&evaluation.strategy)?,&report);
        let injury_formation=if collect_health {crate::preparation_refinement::capture(&prepared,&report)}else{None};
        let points=crate::cup_match::result_points(report.score,report.cup_result.as_ref(),0);
        evaluation.outcomes.push(Outcome {
            rest_opportunity:report.rest_opportunity,late_rest_opportunity:report.late_rest_opportunity,
            reserve_choice_opportunity:report.reserve_choice_opportunity,possession_exit_opportunity:report.possession_exit_opportunity,manager_change_opportunity:report.manager_change_opportunity,late_lead_opportunity:report.late_lead_opportunity,late_chase_opportunity:report.late_chase_opportunity,
            opponent_corner_goal:report.opponent_corner_goal,
            setpiece_opportunity:report.setpiece_opportunity,
            injury_formation,
            reused_scenario: None,
            scenario,
            complete: report.complete,
            stop: report.stop,
            failure: report.failure,
            score: report.score,
            cup_result:report.cup_result,
            utility: report.metrics[0].utility(weights, points),
            benefits: report.metrics[0].benefits(points),
            metrics: report.metrics[0].clone(),
            decisions: report.decisions,
            replays: report.replays,
            elapsed_ms: start.elapsed().as_millis() as u64,
        });
        cache.insert(input_key, evaluation.outcomes.last().unwrap().clone());
        if let Some(key)=retained_key {crate::simulation_reuse::insert(key,evaluation.outcomes.last().unwrap())?;}
        // A failed native callback is unknown performance, never a cheap win.
        if !report.complete {
            break;
        }
    }
    evaluation.complete =
        evaluation.outcomes.len() == states.len() && evaluation.outcomes.iter().all(|o| o.complete && o.failure.is_none());
    if evaluation.complete {
        evaluation.worst_utility = Some(
            evaluation
                .outcomes
                .iter()
                .map(|o| o.utility)
                .fold(f64::INFINITY, f64::min),
        );
        evaluation.mean_utility =
            Some(evaluation.outcomes.iter().map(|o| o.utility).sum::<f64>() / states.len() as f64);
        let mut benefits = [f64::INFINITY; 11];
        for o in &evaluation.outcomes {
            for (b, v) in benefits.iter_mut().zip(o.benefits) {
                *b = b.min(v);
            }
        }
        evaluation.worst_benefits = Some(benefits);
    }
    Ok(evaluation)
}
/// Local minimax search over legal deployments, using worst supplied-scenario
/// utility and a retained multi-objective frontier. No global optimum is claimed.
pub fn optimize(
    states: &[State],
    seed: &Strategy,
    rules: &Rules,
    weights: Objectives,
    options: &Options,
) -> Result<Search> {
    optimize_collecting(states,seed,rules,weights,options,false)
}
pub(crate) fn optimize_collecting(
    states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options,collect_health:bool,
) -> Result<Search> {
    optimize_using(states,seed,rules,weights,options,collect_health,None,&mut |states,strategy,generation,rules,weights,matches,budget,health| {
        evaluate_collecting(states,strategy,generation,rules,weights,matches,budget,health)
    })
}
/// Same candidate generation, legality checks and adversarial ranking with an
/// explicitly selected evaluator. Legacy preparation keeps its original path.
pub(crate) fn optimize_using<F>(
    states:&[State],seed:&Strategy,rules:&Rules,weights:Objectives,options:&Options,collect_health:bool,family_filter:Option<usize>,evaluator:&mut F,
) -> Result<Search> where F:FnMut(&[State],Strategy,usize,&Rules,&Objectives,&mut usize,usize,bool)->Result<Evaluation> {
    if states.is_empty()
        || states.len() > 16
        || rules.opponent != simulation::Opponent::NativeAi
        || !(1..=16).contains(&options.generations)
        || !(1..=64).contains(&options.candidates_per_generation)
        || !(1..=8).contains(&options.elites)
        || !(1..=512).contains(&options.match_budget)
    {
        return Err("Invalid native strategy-search limits".into());
    }
    weights.validate()?;
    let expected = identity(&states[0])?;
    for state in states {
        let c = &state.contact_context;
        if human_side(state).is_err()
            || c.game.duration != 0.
            || c.turn_state
                .as_ref()
                .is_none_or(|t| t.period != 1 || t.terminated)
            || c.restarts.iter().any(|r| r.phase.is_some())
            || identity(state)? != expected
        {
            return Err(
                "Strategy scenarios require the same human squad at pre-kickoff checkpoints".into(),
            );
        }
        let ai = state
            .native_ai_snapshot
            .as_ref()
            .ok_or("Strategy search requires native AI checkpoints")?;
        ai.validate()?;
        if !ai.warnings.is_empty()
            || ai.teams.iter().any(|t| t.armed)
            || ai.teams.iter().any(|t| t.idea.is_some())
        {
            return Err("Pre-match search requires complete, unarmed native AI checkpoints without persistent match ideas".into());
        }
    }
    let start = Instant::now();
    let seed = canonical(&states[0], seed.clone())?;
    seed.management.validate()?;
    // Reject malformed user seeds before indexing them in neighborhood
    // generation. Candidate failures on later scenarios remain unknown.
    let fixed = Strategy {talks:None,
        label: "Fixed native AI".into(),
        policy: rules.policies[1].clone(),
        objectives: rules.objectives[1],
        management: Default::default(), edits: vec![], lineup: None,
    };
    adversarial::apply_lineups(&states[0], &[&seed, &fixed])?;
    let mut seen = BTreeSet::new();
    seen.insert(key(&seed)?);
    let mut matches = 0;
    let mut duplicates = 0;
    let mut evaluations = vec![evaluator(
        states,
        seed.clone(),
        0,
        rules,
        &weights,
        &mut matches,
        options.match_budget,
        collect_health,
    )?];
    let mut history = vec![vec![0]];
    let mut stop = "Generation limit";
    for generation in 1..=options.generations {
        if matches >= options.match_budget {
            stop = "Match budget";
            break;
        }
        let elite = ranked(&evaluations)
            .into_iter()
            .take(options.elites)
            .collect::<Vec<_>>();
        let parents = if elite.is_empty() {
            vec![seed.clone()]
        } else {
            elite
                .iter()
                .map(|&i| evaluations[i].strategy.clone())
                .collect()
        };
        let lists = parents
            .iter()
            .map(|p| {
                neighbors_filtered(
                    &states[0],
                    p,
                    options.candidates_per_generation,
                    &seen,
                    &mut duplicates,
                    seed.policy.native_reply_review,
                    family_filter,
                )
            })
            .collect::<Result<Vec<_>>>()?;
        let mut candidates = vec![];
        for n in 0..options.candidates_per_generation {
            for list in &lists {
                if let Some(c) = list.get(n) {
                    if seen.insert(key(c)?) {
                        candidates.push(c.clone());
                    } else {
                        duplicates += 1;
                    }
                }
                if candidates.len() == options.candidates_per_generation {
                    break;
                }
            }
            if candidates.len() == options.candidates_per_generation {
                break;
            }
        }
        if candidates.is_empty() {
            stop = "Supplied local neighborhoods exhausted";
            break;
        }
        let mut indices = vec![];
        for candidate in candidates {
            if matches >= options.match_budget {
                stop = "Match budget";
                break;
            }
            indices.push(evaluations.len());
            evaluations.push(evaluator(
                states,
                candidate,
                generation,
                rules,
                &weights,
                &mut matches,
                options.match_budget,
                collect_health,
            )?);
        }
        history.push(indices);
    }
    if matches >= options.match_budget {
        stop = "Match budget";
    }
    let order = ranked(&evaluations);
    let selected = order.first().copied();
    let pareto_front = order
        .iter()
        .copied()
        .filter(|&a| {
            !order.iter().any(|&b| {
                dominates(&evaluations[b],&evaluations[a],&weights)
            })
        })
        .collect();
    let reused_matches = evaluations
        .iter()
        .flat_map(|e| &e.outcomes)
        .filter(|o| o.reused_scenario.is_some())
        .count();
    Ok(Search {
        scenario_count: states.len(),
        scoring_objectives: weights,
        settings: options.clone(),
        evaluations,
        selected,
        pareto_front,
        generations: history,
        matches,
        duplicate_candidates: duplicates,
        reused_matches,
        stop: stop.into(),
        elapsed_ms: start.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preparation_outcome_counts_kickoff_yell_squad_energy() {
        for away in [false,true] {
        let initial=crate::simulation_metrics::unlocked_preparation_fixture(away);
        let strategy=Strategy{label:"Yell accounting".into(),policy:crate::turn_search::Options{beam_width:1,max_actions:1,replay_budget:1,results:1,..Default::default()},
            objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![],
            talks:Some(crate::simulation_adversarial::Talks{kickoff:Some(crate::manager_motivation::Kind::Yell),halftime:None})};
        let prepared=deploy(&initial,&strategy).unwrap();let side=human_side(&prepared).unwrap();
        let cost=prepared.manager_motivation.as_ref().unwrap().boundaries[0].effects[side].squad_energy_spent;
        assert!(cost>0.);
        let mut rules=Rules{max_decisions:1,..Default::default()};strategy.configure_rules(&mut rules);
        let raw=crate::simulation::run(&prepared,&rules).unwrap();
        let result=evaluate_collecting(&[initial],strategy,0,&rules,&Objectives::default(),&mut 0,1,false).unwrap();
        assert_eq!(result.outcomes[0].metrics.energy_spent,raw.metrics[0].energy_spent+cost);
        }
    }
    #[test]
    fn captured_paid_kickoff_only_generates_compatible_halftime_choices() {
        use crate::{manager_motivation::Kind,motivation_effects::Motivation};
        let original:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-preparation-kickoff.json")).unwrap();
        for kind in [Kind::Yell,Kind::Inspire,Kind::Relax,Kind::Important] {
            let mut t=(**original.manager_motivation.as_ref().unwrap().preparation.as_ref().unwrap()).clone();
            t.account.levels=[2;4];t.account.fame=vec![100];t.account.important_used=[1.,0.];
            t.captured_kickoff=Some(Motivation{id:kind,level:1});t.kickoff=Some(kind);
            let t=std::sync::Arc::new(t);
            let manager=t.manager(Some(kind)).unwrap();
            let mut state=crate::simulation_save::initialize_kickoff((*t.base).clone(),Some(manager),Some(kind)).unwrap();
            state.native_ai_snapshot=original.native_ai_snapshot.clone();
            let parent=Strategy{label:"Captured paid talk".into(),policy:Default::default(),objectives:Default::default(),
                management:Default::default(),lineup:None,edits:vec![],talks:None};
            let candidates=neighbors_generated(&state,&parent,100,&BTreeSet::new(),&mut 0,false,Some(1),Some(1)).unwrap();
            if kind==Kind::Important {assert!(candidates.is_empty());}
            else {
                assert_eq!(candidates.len(),3);
                for candidate in candidates {
                    let talks=candidate.talks.unwrap();assert_eq!(talks.kickoff,Some(kind));
                    assert!(matches!(talks.halftime,Some(Kind::Yell|Kind::Inspire|Kind::Relax)));
                    assert!(deploy(&state,&candidate).is_ok());
                }
            }
        }
    }
    #[test]
    fn filtered_generation_matches_eager_candidates_and_preserves_state() {
        for source in [
            include_str!("../../tests/fixtures/native-continuous-kickoff-before.json"),
            include_str!("../../tests/fixtures/specialist-kickoff.json"),
        ] {
            let state: State = serde_json::from_str(source).unwrap();
            let before = crate::match_checkpoint::state_digest(&state).unwrap();
            for fixed in [false, true] {
                let parent = Strategy {
                    talks: None,
                    label: "Filtered differential".into(),
                    policy: Default::default(),
                    objectives: Default::default(),
                    management: Default::default(),
                    lineup: fixed.then(|| current_lineup(&state).unwrap()),
                    edits: vec![],
                };
                for family in 0..7 {
                    let mut seen = BTreeSet::from([key(&parent).unwrap()]);
                    let mut eager_duplicates = 0;
                    let eager = neighbors_generated(
                        &state,
                        &parent,
                        usize::MAX,
                        &seen,
                        &mut eager_duplicates,
                        true,
                        Some(family),
                        None,
                    )
                    .unwrap();
                    let mut pruned_duplicates = 0;
                    let pruned = neighbors_filtered(
                        &state,
                        &parent,
                        usize::MAX,
                        &seen,
                        &mut pruned_duplicates,
                        true,
                        Some(family),
                    )
                    .unwrap();
                    assert_eq!(
                        serde_json::to_value(&pruned).unwrap(),
                        serde_json::to_value(&eager).unwrap(),
                        "family {family}, fixed {fixed}"
                    );
                    assert_eq!(pruned_duplicates, eager_duplicates);
                    // Seen candidates and finite budgets must preserve the same
                    // ordering and duplicate accounting, not just membership.
                    if let Some(first) = eager.first() {
                        seen.insert(key(first).unwrap());
                    }
                    for limit in [1, 4] {
                        let mut a = 0;
                        let mut b = 0;
                        let eager = neighbors_generated(
                            &state,
                            &parent,
                            limit,
                            &seen,
                            &mut a,
                            true,
                            Some(family),
                            None,
                        )
                        .unwrap();
                        let pruned = neighbors_filtered(
                            &state,
                            &parent,
                            limit,
                            &seen,
                            &mut b,
                            true,
                            Some(family),
                        )
                        .unwrap();
                        assert_eq!(
                            serde_json::to_value(pruned).unwrap(),
                            serde_json::to_value(eager).unwrap()
                        );
                        assert_eq!(a, b);
                    }
                }
            }
            assert_eq!(
                before,
                crate::match_checkpoint::state_digest(&state).unwrap()
            );
        }
    }
    #[test]
    #[ignore = "explicit isolated candidate-generation timing; no full-match speedup claim"]
    fn benchmark_filtered_generation() {
        let state = fixture();
        let parent = Strategy {
            talks: None,
            label: "Generation timing".into(),
            policy: Default::default(),
            objectives: Default::default(),
            management: Default::default(),
            lineup: None,
            edits: vec![],
        };
        let seen = BTreeSet::new();
        for family in [3, 4] {
            let mut ns = [0u128; 2];
            let mut counts = [0usize; 2];
            for repeat in 0..12 {
                for mode in [repeat % 2, 1 - repeat % 2] {
                    let start = Instant::now();
                    let candidates = neighbors_generated(
                        &state,
                        &parent,
                        usize::MAX,
                        &seen,
                        &mut 0,
                        false,
                        Some(family),
                        if mode == 0 { None } else { Some(family) },
                    )
                    .unwrap();
                    ns[mode] += start.elapsed().as_nanos();
                    counts[mode] += candidates.len();
                    std::hint::black_box(candidates);
                }
            }
            assert_eq!(counts[0], counts[1]);
            println!(
                "family={family} iterations=12 eager_ns={} pruned_ns={} candidates={}",
                ns[0], ns[1], counts[0]
            );
        }
    }
    #[test]
    fn native_review_neighbors_are_explicit_and_distinct_without_touching_match_state() {
        let state=fixture();let before=serde_json::to_value(&state).unwrap();
        let mut parent=Strategy {talks:None,label:"Baseline".into(),policy:Default::default(),
            objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![]};
        let old=neighbors(&state,&parent,6,&BTreeSet::new(),&mut 0).unwrap();
        assert!(old.iter().all(|s|!s.policy.native_reply_review));
        let on=neighbors_with_native_review(&state,&parent,6,&BTreeSet::new(),&mut 0,true).unwrap();
        assert!(on[0].policy.native_reply_review);assert_ne!(key(&parent).unwrap(),key(&on[0]).unwrap());
        parent.policy.native_reply_review=true;
        let off=neighbors_with_native_review(&state,&parent,6,&BTreeSet::new(),&mut 0,true).unwrap();
        assert!(!off[0].policy.native_reply_review);
        assert_eq!(serde_json::to_value(state).unwrap(),before);
    }
    #[test]
    fn reserve_refinement_preserves_ranked_proposals_and_rng() {
        let state=fixture();let before=crate::match_checkpoint::state_digest(&state).unwrap();
        let parent=Strategy{talks:None,label:"Reserve refinement".into(),policy:Default::default(),objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![]};
        let seen=BTreeSet::from([key(&parent).unwrap()]);let mut duplicates=0;
        let broad=neighbors_filtered(&state,&parent,7,&seen,&mut duplicates,false,None).unwrap();
        let small=neighbors_filtered(&state,&parent,2,&seen,&mut duplicates,false,Some(3)).unwrap();
        assert_eq!(small.len(),2);assert!(small.iter().all(|p|matches!(p.edits.last(),Some(LineupEdit::Replace{..}))));
        let first=broad.iter().find(|p|matches!(p.edits.last(),Some(LineupEdit::Replace{..}))).unwrap();
        assert_eq!(key(first).unwrap(),key(&small[0]).unwrap());assert_ne!(key(&small[0]).unwrap(),key(&small[1]).unwrap());
        for candidate in &small {let deployed=deploy(&state,candidate).unwrap();assert_eq!(serde_json::to_value(&deployed.native_ai_snapshot).unwrap(),serde_json::to_value(&state.native_ai_snapshot).unwrap());}
        assert_eq!(before,crate::match_checkpoint::state_digest(&state).unwrap());
    }
    #[test]
    fn distinct_shapes_preserve_native_opponent_rng_and_skip_seen_shapes() {
        for source in [
            include_str!("../../tests/fixtures/native-continuous-kickoff-before.json"),
            include_str!("../../tests/fixtures/specialist-kickoff.json"),
        ] {
            let state: State = serde_json::from_str(source).unwrap();
            let before = crate::match_checkpoint::state_digest(&state).unwrap();
            let parent = Strategy {
                talks: None,
                label: "Shape diversity".into(),
                policy: Default::default(),
                objectives: Default::default(),
                management: Default::default(),
                lineup: None,
                edits: vec![],
            };
            let seen = BTreeSet::from([key(&parent).unwrap()]);
            let mut excluded = BTreeSet::from([formation_shape(&state, &parent).unwrap()]);
            let candidates =
                distinct_formation_candidates(&state, &parent, &seen, &excluded, 3).unwrap();
            assert_eq!(candidates.len(), 3);
            for (shape, candidate) in &candidates {
                assert!(excluded.insert(*shape));
                let deployed = deploy(&state, candidate).unwrap();
                assert_eq!(*shape, formation_shape(&state, candidate).unwrap());
                assert_eq!(
                    serde_json::to_value((
                        &deployed.native_ai_snapshot,
                        &deployed.draw_snapshot,
                        &deployed.contact_context.campaign_generator,
                        &deployed.contact_context.restarts[1]
                    ))
                    .unwrap(),
                    serde_json::to_value((
                        &state.native_ai_snapshot,
                        &state.draw_snapshot,
                        &state.contact_context.campaign_generator,
                        &state.contact_context.restarts[1]
                    ))
                    .unwrap()
                );
            }
            let rest = distinct_formation_candidates(&state, &parent, &seen, &excluded, 2).unwrap();
            assert!(rest.iter().all(|(shape, _)| !excluded.contains(shape)));
            assert!(
                distinct_formation_candidates(&state, &parent, &seen, &excluded, 0)
                    .unwrap()
                    .is_empty()
            );
            let seen = candidates.iter().map(|(_, c)| key(c).unwrap()).collect();
            let fresh =
                distinct_formation_candidates(&state, &parent, &seen, &BTreeSet::new(), 3).unwrap();
            assert!(fresh.iter().all(|(_, c)| !seen.contains(&key(c).unwrap())));
            assert_eq!(
                before,
                crate::match_checkpoint::state_digest(&state).unwrap()
            );
        }
    }
    #[test]
    fn explicit_formation_candidate_changes_role_counts_and_preserves_native_opponent() {
        for source in [include_str!("../../tests/fixtures/native-continuous-kickoff-before.json"),include_str!("../../tests/fixtures/specialist-kickoff.json")] {
            let state:State=serde_json::from_str(source).unwrap();let before=crate::match_checkpoint::state_digest(&state).unwrap();
            let parent=Strategy{talks:None,label:"Shape coverage".into(),policy:Default::default(),objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![]};
            let seen=BTreeSet::from([key(&parent).unwrap()]);
            let candidate=formation_candidate(&state,&parent,&seen).unwrap().expect("A legal distinct shape is available");
            assert_ne!(formation_shape(&state,&parent).unwrap(),formation_shape(&state,&candidate).unwrap());
            let deployed=deploy(&state,&candidate).unwrap();
            assert_eq!(serde_json::to_value(&deployed.contact_context.restarts[1]).unwrap(),serde_json::to_value(&state.contact_context.restarts[1]).unwrap());
            assert_eq!(serde_json::to_value((&deployed.draw_snapshot,&deployed.native_ai_snapshot,&deployed.contact_context.campaign_generator)).unwrap(),serde_json::to_value((&state.draw_snapshot,&state.native_ai_snapshot,&state.contact_context.campaign_generator)).unwrap());
            assert_eq!(before,crate::match_checkpoint::state_digest(&state).unwrap());
        }
    }
    #[test]
    fn formation_coverage_skips_illegal_deployments_instead_of_aborting() {
        let state:State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        let parent=Strategy{talks:None,label:"Shape legality".into(),policy:Default::default(),objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![]};
        let legal=formation_candidate(&state,&parent,&BTreeSet::new()).unwrap().unwrap();
        let mut illegal=parent.clone();illegal.lineup=Some(current_lineup(&state).unwrap());
        illegal.lineup.as_mut().unwrap()[1].placement=illegal.lineup.as_ref().unwrap()[0].placement;
        assert!(formation_shape(&state,&illegal).is_err());
        let chosen=first_distinct_formation(&state,formation_shape(&state,&parent).unwrap(),vec![illegal,legal.clone()]).unwrap();
        assert_eq!(key(&chosen).unwrap(),key(&legal).unwrap());
    }
    fn fixture() -> State {
        let mut i: crate::native_ai_forecast::tests::Input =
            serde_json::from_str(include_str!("../../tests/fixtures/native-ai-reply.json"))
                .unwrap();
        i.contact_context.game.duration = 0.;
        let t = i.contact_context.turn_state.as_mut().unwrap();
        t.period = 1;
        t.terminated = false;
        t.duration_base = 0.;
        let reset = crate::arrangements::reset(&mut i.scene, &mut i.contact_context, 0).unwrap();
        i.scene.ball = reset.ball;
        i.scene.actor = reset.ball;
        i.contact_context.restarts[0].first_move = true;
        i.draw_snapshot.human = [true, false];
        i.native_ai_snapshot.teams = [
            Default::default(),
            crate::native_ai::TeamSnapshot {
                automatic: true,
                ..Default::default()
            },
        ];
        i.native_ai_snapshot.continuation_complete = true;
        i.native_ai_snapshot.warnings.clear();
        State {
            scene: i.scene,
            draw_snapshot: i.draw_snapshot,
            contact_context: i.contact_context,
            native_ai_snapshot: Some(i.native_ai_snapshot),
            sides: [0, 1],
            zero_time_passes:0,manager_motivation:None,cup:None,
        }
    }
    #[test]
    fn small_batch_can_rebuild_multiple_positions_without_freezing_a_lineup() {
        let state = fixture();
        let lineup = current_lineup(&state).unwrap();
        let first = lineup.iter().find(|p|crate::formation_placement::position(p.placement,0.).unwrap().role==1).unwrap().manage_id;
        let second = lineup.iter().find(|p|crate::formation_placement::position(p.placement,0.).unwrap().role==3).unwrap().manage_id;
        let parent = Strategy {talks:None,label:"Crossed roles".into(),policy:Default::default(),
            objectives:Default::default(),management:Default::default(),lineup:None,
            edits:vec![LineupEdit::Swap {first,second}]};
        let parent_lineup = current_lineup(&deploy(&state,&parent).unwrap()).unwrap();
        let choices = neighbors(&state,&parent,6,&BTreeSet::new(),&mut 0).unwrap();
        let rebuild = choices.iter().find(|c|matches!(c.edits.first(),Some(LineupEdit::Setup {..}))).unwrap();
        assert!(rebuild.lineup.is_none());
        let rebuilt = current_lineup(&deploy(&state,rebuild).unwrap()).unwrap();
        assert!(rebuilt.iter().filter(|p|parent_lineup.iter().find(|old|old.manage_id==p.manage_id)!=Some(*p)).count()>=2);
        let mut invalid = rebuild.clone();
        invalid.edits.insert(0,LineupEdit::Swap {first,second});
        assert!(deploy(&state,&invalid).err().unwrap().contains("must be the first"));
        let mut invalid = rebuild.clone();
        invalid.edits=vec![LineupEdit::Setup {use_top:false,defense_preset:5}];
        assert!(deploy(&state,&invalid).is_err());
    }
    #[test]
    fn small_shortlist_targets_a_weak_outfielder_before_the_goalkeeper() {
        let mut state = fixture();
        let lineup = current_lineup(&state).unwrap();
        let outgoing = lineup.iter().rev().find(|p| p.placement != [3., 0.]).unwrap().manage_id;
        let r = state.contact_context.restarts[0].roster.as_mut().unwrap();
        let incoming = (0..r.players.len()).find(|id| !lineup.iter().any(|p| p.manage_id == *id)
            && eligible(&r.players[*id], r.match_id.as_deref().unwrap_or("")).unwrap()).unwrap();
        for (id, p) in r.players.iter_mut().enumerate() {
            let strong = lineup.iter().any(|p| p.manage_id == id) && id != outgoing;
            p.put("param", Value::Vector(vec![if strong { 1000. } else { 0. }; 4])).unwrap();
            p.put("trial", Value::Number(0.)).unwrap();
        }
        let tile = r.players[incoming].placement().unwrap();
        r.players[incoming] = r.players[outgoing].clone();
        r.players[incoming].put("placement", Value::Vector(tile.to_vec())).unwrap();
        r.players[incoming].put("param", Value::Vector(vec![100.; 4])).unwrap();
        let before = serde_json::to_value(&state).unwrap();
        let parent = Strategy {talks:None,label:"Weak outfielder".into(),policy:Default::default(),
            objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![]};
        let choices = neighbors(&state, &parent, 6, &BTreeSet::new(), &mut 0).unwrap();
        let replacement = choices.iter().find(|c| c.edits.iter().any(|e| matches!(e, LineupEdit::Replace {..}))).unwrap();
        assert_eq!(replacement.edits, vec![LineupEdit::Replace {outgoing, incoming}]);
        let applied = deploy(&state, replacement).unwrap();
        let field = current_lineup(&applied).unwrap();
        assert!(field.iter().any(|p| p.manage_id == incoming));
        assert!(!field.iter().any(|p| p.manage_id == outgoing));
        assert_eq!(serde_json::to_value(&applied.draw_snapshot).unwrap(), serde_json::to_value(&state.draw_snapshot).unwrap());
        assert_eq!(serde_json::to_value(&applied.native_ai_snapshot).unwrap(), serde_json::to_value(&state.native_ai_snapshot).unwrap());
        assert_eq!(serde_json::to_value(&state).unwrap(), before);
    }
    #[test]
    fn replacement_ranking_uses_a_parents_promoted_defensive_midfielder() {
        let mut state = fixture();
        let lineup = current_lineup(&state).unwrap();
        let midfield: Vec<_> = lineup.iter().filter(|p|
            crate::formation_placement::position(p.placement, 0.).unwrap().role == 2).collect();
        assert!(midfield.len() >= 2);
        let (first, second) = (midfield[0].manage_id, midfield[1].manage_id);
        let r = state.contact_context.restarts[0].roster.as_mut().unwrap();
        let incoming = (0..r.players.len()).find(|id| !lineup.iter().any(|p| p.manage_id == *id)
            && eligible(&r.players[*id], r.match_id.as_deref().unwrap_or("")).unwrap()).unwrap();
        for (id, p) in r.players.iter_mut().enumerate() {
            let strong = lineup.iter().any(|p| p.manage_id == id);
            p.put("param", Value::Vector(vec![if strong { 1000. } else { 0. }; 4])).unwrap();
            p.put("trial", Value::Number(0.)).unwrap();
        }
        for id in [first, second] {
            r.players[id].put("class", Value::Number(2.)).unwrap();
            r.players[id].put("class_star", Value::Number(2.)).unwrap();
            r.players[id].put("class2", Value::Object(vec![("a".into(), Value::Text("cm".into())),
                ("".into(), Value::Text("dm".into()))])).unwrap();
            r.players[id].put("param", Value::Vector(vec![0., 0., if id == first {1000.} else {0.}, 0.])).unwrap();
        }
        let tile = r.players[incoming].placement().unwrap();
        r.players[incoming] = r.players[second].clone();
        r.players[incoming].put("placement", Value::Vector(tile.to_vec())).unwrap();
        r.players[incoming].put("param", Value::Vector(vec![100.; 4])).unwrap();
        let parent = Strategy {talks:None,label:"Promoted DM".into(),policy:Default::default(),
            objectives:Default::default(),management:Default::default(),lineup:None,
            edits:vec![LineupEdit::Class {manage_id:first,primary_class:"dm".into()}]};
        let choices = neighbors(&state, &parent, 6, &BTreeSet::new(), &mut 0).unwrap();
        let replacement = choices.iter().find(|c| c.edits.iter().any(|e| matches!(e, LineupEdit::Replace {..}))).unwrap();
        assert_eq!(replacement.edits.last(), Some(&LineupEdit::Replace {outgoing:second, incoming}));
        let mut unpromoted = parent.clone();unpromoted.edits.clear();
        let choices = neighbors(&state, &unpromoted, 6, &BTreeSet::new(), &mut 0).unwrap();
        let replacement = choices.iter().find(|c| c.edits.iter().any(|e| matches!(e, LineupEdit::Replace {..}))).unwrap();
        assert_eq!(replacement.edits.last(), Some(&LineupEdit::Replace {outgoing:first, incoming}));
    }
    #[test]
    fn generated_deployments_reload_without_changing_rng_or_losing_learned_classes() {
        let mut state = fixture();
        state.contact_context.restarts[0]
            .roster
            .as_mut()
            .unwrap()
            .players[1]
            .member_mut("class2")
            .unwrap()
            .put("", Value::Text("cm".into()))
            .unwrap();
        let parent = canonical(
            &state,
            Strategy {talks:None,
                label: "baseline".into(),
                policy: Rules::default().policies[0].clone(),
                objectives: Default::default(),
                management: Default::default(), edits: vec![], lineup: None,
            },
        )
        .unwrap();
        let before = serde_json::to_value(&state).unwrap();
        let mut seen = BTreeSet::new();
        seen.insert(key(&parent).unwrap());
        let choices = neighbors(&state, &parent, 12, &seen, &mut 0).unwrap();
        assert!(choices.iter().any(|c| c.label.contains(" / class ")));
        assert!(choices.iter().any(|c| c.label.contains(" / replace ")));
        assert!(choices.iter().any(|c| c.label.contains(" / move ")));
        assert!(choices.iter().any(|c| c.label.contains(" / swap ")));
        let mut checked_class = false;
        for c in &choices {
            let applied = deploy(&state, c).unwrap();
            assert_eq!(
                serde_json::to_value(&applied.draw_snapshot).unwrap(),
                serde_json::to_value(&state.draw_snapshot).unwrap()
            );
            assert_eq!(
                serde_json::to_value(&applied.native_ai_snapshot).unwrap(),
                serde_json::to_value(&state.native_ai_snapshot).unwrap()
            );
            assert_eq!(
                serde_json::to_value(&applied.contact_context.campaign_generator).unwrap(),
                serde_json::to_value(&state.contact_context.campaign_generator).unwrap()
            );
            if c.edits.iter().any(|edit| matches!(edit, LineupEdit::Class { manage_id: 1, primary_class } if primary_class == "cm"))
            {
                let classes = applied.contact_context.restarts[0]
                    .roster
                    .as_ref()
                    .unwrap()
                    .players[1]
                    .required("class2")
                    .unwrap();
                let Value::Object(entries) = classes else {
                    panic!()
                };
                assert_eq!(
                    entries
                        .iter()
                        .filter(|(_, v)| v.text() == Some("cd"))
                        .count(),
                    1
                );
                assert_eq!(
                    entries
                        .iter()
                        .filter(|(_, v)| v.text() == Some("cm"))
                        .count(),
                    1
                );
                assert_eq!(classes.required("a").unwrap().text(), Some("cm"));
                checked_class = true;
            }
        }
        assert!(checked_class);
        assert_eq!(serde_json::to_value(&state).unwrap(), before);
        let mut dedup = seen;
        for c in &choices {
            assert!(dedup.insert(key(c).unwrap()));
        }
        let more = neighbors(&state, &parent, 12, &dedup, &mut 0).unwrap();
        assert!(more.iter().all(|c| !dedup.contains(&key(c).unwrap())));
    }
    #[test]
    fn policy_only_candidates_preserve_each_opponents_prepared_squad() {
        let state = fixture();
        let policy = canonical(&state, Strategy {talks:None,
            label: "Adaptive preparation".into(), policy: Rules::default().policies[0].clone(),
            objectives: Default::default(), management: Default::default(), edits: vec![], lineup: None,
        }).unwrap();
        assert!(policy.lineup.is_none());
        let choices = neighbors(&state, &policy, 12, &BTreeSet::new(), &mut 0).unwrap();
        assert!(choices.iter().any(|c| c.lineup.is_none()));
        assert!(choices.iter().any(|c| c.management != policy.management && c.lineup.is_none() && key(c).unwrap() != key(&policy).unwrap()));
        let fixed = choices.iter().find(|c| c.label.contains(" / move ")).unwrap();
        let other = deploy(&state, fixed).unwrap();
        assert_ne!(current_lineup(&state).unwrap().iter().map(|p|p.placement).collect::<Vec<_>>(),
            current_lineup(&other).unwrap().iter().map(|p|p.placement).collect::<Vec<_>>());
        for initial in [&state, &other] {
            assert_eq!(serde_json::to_value(deploy(initial, &policy).unwrap()).unwrap(),
                serde_json::to_value(initial).unwrap());
        }
        let mut started = state.clone(); started.contact_context.game.duration = 2.;
        assert!(deploy(&started, &policy).is_err());
    }

    #[test]
    fn talk_neighbors_quote_both_boundaries_and_keep_locked_choices_out_of_match_budget() {
        use crate::{manager_motivation::Kind,simulation_adversarial::Talks};
        let mut state:State=serde_json::from_str(include_str!("../../tests/fixtures/managed-virtual-preparation-kickoff.json")).unwrap();
        let parent=Strategy {talks:None,label:"Managed baseline".into(),policy:Default::default(),
            objectives:Default::default(),management:Default::default(),lineup:None,edits:vec![]};
        let locked=neighbors(&state,&parent,128,&BTreeSet::new(),&mut 0).unwrap();
        assert!(locked.iter().all(|s|s.talks.is_none()));
        let template=std::sync::Arc::make_mut(state.manager_motivation.as_mut().unwrap().preparation.as_mut().unwrap());
        template.account.levels=[2;4];template.account.fame=vec![90];
        let choices=neighbors(&state,&parent,256,&BTreeSet::new(),&mut 0).unwrap();
        let plans=choices.iter().filter_map(|s|s.talks).collect::<Vec<_>>();
        assert!(plans.contains(&Talks {kickoff:Some(Kind::Yell),halftime:None}));
        assert!(plans.contains(&Talks {kickoff:None,halftime:Some(Kind::Inspire)}));
        assert!(plans.contains(&Talks {kickoff:Some(Kind::Yell),halftime:Some(Kind::Inspire)}));
        assert!(plans.contains(&Talks {kickoff:Some(Kind::Important),halftime:None}));
        assert!(!plans.iter().any(|p|p.halftime==Some(Kind::Important)));
        assert!(!plans.iter().any(|p|p.kickoff==Some(Kind::Important) && p.halftime.is_some()));
        for candidate in choices.iter().filter(|s|s.talks.is_some()) {
            let deployed=deploy(&state,candidate).unwrap();
            let mut rules=Rules::default();candidate.configure_rules(&mut rules);
            simulation::validate(&deployed,&rules).unwrap();
            assert_ne!(key(candidate).unwrap(),key(&parent).unwrap());
        }
        let manager=state.manager_motivation.as_mut().unwrap();
        std::sync::Arc::make_mut(manager.preparation.as_mut().unwrap()).account.fame=vec![44];
        let poor=neighbors(&state,&parent,128,&BTreeSet::new(),&mut 0).unwrap();
        assert!(poor.iter().all(|s|s.talks.is_none()));
    }
    #[test]
    fn mismatched_human_squad_is_rejected_before_search() {
        let state = fixture();
        let mut other = state.clone();
        other.contact_context.restarts[0]
            .roster
            .as_mut()
            .unwrap()
            .players[0]
            .put("name", Value::Text("Different goalkeeper".into()))
            .unwrap();
        let seed = Strategy {talks:None,
            label: "baseline".into(),
            policy: Rules::default().policies[0].clone(),
            objectives: Default::default(),
            management: Default::default(), edits: vec![], lineup: None,
        };
        let e = optimize(
            &[state, other],
            &seed,
            &Rules::default(),
            Objectives::default(),
            &Options {
                match_budget: 1,
                ..Default::default()
            },
        )
        .err()
        .unwrap();
        assert!(e.contains("same human squad"));
    }
    #[test]
    fn deployment_cannot_add_a_player_on_the_opponents_goal_tile() {
        let state = fixture();
        let mut seed = canonical(
            &state,
            Strategy {talks:None,
                label: "baseline".into(),
                policy: Rules::default().policies[0].clone(),
                objectives: Default::default(),
                management: Default::default(), edits: vec![], lineup: Some(current_lineup(&state).unwrap()),
            },
        )
        .unwrap();
        let slot = seed
            .lineup
            .as_ref()
            .unwrap()
            .iter()
            .position(|p| p.placement != [3., 0.])
            .unwrap();
        seed.lineup.as_mut().unwrap()[slot].placement = [3., 11.];
        let fixed = Strategy {talks:None,
            management: Default::default(), edits: vec![], lineup: None,
            ..seed.clone()
        };
        assert!(adversarial::apply_lineups(&state, &[&seed, &fixed])
            .err()
            .unwrap()
            .contains("Illegal pre-match lineup"));
    }
}
