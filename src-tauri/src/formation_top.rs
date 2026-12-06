//! Native generatePlacement_top candidate construction. Candidate rejection
//! retains its random draws; errors are transactional at the capture boundary.
use crate::{
    draw_forecast::Generator,
    format::Result,
    formation_placement::{self, Position, TopPosition},
};
use crate::{
    formation_placement::{Assignment, Placement, TopContext},
    roster::Value,
};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Clone, Debug, Deserialize)]
pub struct TemplateTile {
    pub tile: [f32; 2],
    pub label: String,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct ThreatTile {
    pub tile: [f32; 2],
    pub roles: Vec<usize>,
    pub priorities: Vec<usize>,
}
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Attacks {
    pub flank: [f32; 7],
    pub head: [f32; 7],
}
#[derive(Deserialize)]
struct Templates {
    defense: BTreeMap<String, BTreeMap<String, Vec<Vec<TemplateTile>>>>,
    threats: BTreeMap<String, Vec<TemplateTile>>,
}
fn templates() -> &'static Templates {
    static DATA: OnceLock<Templates> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/formation_top_templates.json")).unwrap()
    })
}
/// Resolved native .defPos nested constant table, in gk/df/mf/fw order.
pub fn native_missing_width_fallback() -> &'static [Option<Vec<TemplateTile>>; 4] {
    static FALLBACK: OnceLock<[Option<Vec<TemplateTile>>; 4]> = OnceLock::new();
    FALLBACK.get_or_init(|| {
        serde_json::from_str(include_str!("../data/formation_top_fallback.json")).unwrap()
    })
}
pub fn defense_cases(kind: &str, width: usize) -> Option<&'static [Vec<TemplateTile>]> {
    templates()
        .defense
        .get(kind)?
        .get(&width.to_string())
        .map(Vec::as_slice)
}
pub fn threat_mask(kind: &str) -> Option<&'static [TemplateTile]> {
    templates().threats.get(kind).map(Vec::as_slice)
}
fn tile_row(tile: [f32; 2]) -> Result<usize> {
    if tile.iter().any(|v| !v.is_finite() || v.fract() != 0.)
        || !(0. ..=6.).contains(&tile[0])
        || !(0. ..=11.).contains(&tile[1])
    {
        return Err("Invalid native top template coordinates".into());
    }
    Ok(tile[0] as usize)
}
fn blank(tile: [f32; 2], adjust: f32) -> TopPosition {
    TopPosition {
        position: Position {
            tile,
            role: 0,
            generic: 0.,
            bonuses: vec![],
            adjust,
        },
        class: None,
        head_play: false,
        priorities: vec![],
    }
}
fn enrich(
    mut positions: Vec<TopPosition>,
    occupied: &[[f32; 2]],
) -> Result<Option<Vec<TopPosition>>> {
    for pos in &mut positions {
        if occupied.contains(&pos.position.tile) {
            return Ok(None);
        }
        pos.position = formation_placement::position(pos.position.tile, pos.position.adjust)?;
    }
    Ok(Some(positions))
}
/// The native template suffix starts at character3, and its first two chars
/// become a class comparison target (including the native "00" placeholder).
pub fn named_candidate(
    case: &[TemplateTile],
    attacks: &Attacks,
    occupied: &[[f32; 2]],
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<Option<Vec<TopPosition>>> {
    rng.validate()?;
    if attacks
        .flank
        .iter()
        .chain(&attacks.head)
        .any(|v| !v.is_finite())
    {
        return Err("Invalid native attacking position mask".into());
    }
    let mut next = rng.clone();
    let mut draws = vec![];
    let mut mask = attacks.flank;
    let mut use_flank = false;
    let mut positions = vec![];
    for item in case {
        let row = tile_row(item.tile)?;
        let suffix: Vec<_> = item.label.chars().skip(3).collect();
        let flank = suffix.contains(&'f');
        let head = suffix.contains(&'h');
        let mut class: String = item.label.chars().take(2).collect();
        let mut pos = blank(item.tile, next.float(0.1, &mut draws));
        pos.head_play = head && attacks.head[row] != 0.;
        if flank {
            use_flank = true;
            let mut masked = mask[row];
            mask[row] = 0.;
            if row == 0 {
                masked += mask[1];
                mask[1] = 0.;
            }
            if row == 6 {
                masked += mask[5];
                mask[5] = 0.;
            }
            if masked == 0. {
                class.clear();
            }
        }
        if !class.is_empty() {
            pos.class = Some(class);
        }
        positions.push(pos);
    }
    let result = if use_flank && mask.iter().sum::<f32>() > 0. {
        None
    } else {
        enrich(positions, occupied)?
    };
    *rng = next;
    raw.extend(draws);
    Ok(result)
}
/// Threat points are filtered by their pclass membership BEFORE their random
/// adjustment is drawn. Rejected cross-role overlaps still retain those draws.
pub fn threat_candidate(
    points: &[ThreatTile],
    role: usize,
    occupied: &[[f32; 2]],
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<Option<Vec<TopPosition>>> {
    rng.validate()?;
    if role > 3 {
        return Err("Invalid native threat candidate role".into());
    }
    let mut next = rng.clone();
    let mut draws = vec![];
    let mut positions = vec![];
    for point in points {
        if !point.roles.contains(&role) {
            continue;
        }
        tile_row(point.tile)?;
        let mut pos = blank(point.tile, next.float(0.1, &mut draws));
        pos.priorities = point.priorities.clone();
        positions.push(pos);
    }
    let result = enrich(positions, occupied)?;
    *rng = next;
    raw.extend(draws);
    Ok(result)
}

pub struct Generation<'a> {
    pub fill: &'a [usize],
    pub priorities: &'a [Option<usize>],
    pub domestic: &'a [bool],
    pub nationality_quota: bool,
    pub defense_type: &'a str,
    pub attacks: &'a Attacks,
    pub threats: &'a [ThreatTile],
    pub threshold: Option<f32>,
    /// Actual .defPos[role] fallback when that role's width has no form_def.
    /// Missing data must be captured, never replaced with invented positions.
    pub missing_width_fallback: &'a [Option<Vec<TemplateTile>>; 4],
}
#[derive(Debug, serde::Serialize)]
pub struct Generated {
    pub placement: Placement,
    pub used: Vec<bool>,
    pub found_top: [bool; 4],
}
#[derive(Debug, serde::Serialize)]
pub struct Applied {
    pub generated: Generated,
    pub reserves: Vec<usize>,
}
/// Apply native top placement and optional reserve fill as one transaction.
/// Selected IDs are campaign indices, preserving identity across field reloads.
pub fn generate_roster(
    players: &mut Vec<Value>,
    selected: &[usize],
    request: Generation<'_>,
    match_id: &str,
    reserve_capacity: usize,
    save_second: bool,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<Applied> {
    if selected
        .iter()
        .enumerate()
        .any(|(i, id)| *id >= players.len() || selected[..i].contains(id))
    {
        return Err("Invalid native top selected roster indices".into());
    }
    let mut next = players.clone();
    let mut next_rng = rng.clone();
    let mut draws = vec![];
    let refs: Vec<_> = selected.iter().map(|id| &next[*id]).collect();
    let generated = generate(&refs, request, &mut next_rng, &mut draws)?;
    for (id, assignment) in selected.iter().zip(&generated.placement.assignments) {
        if let Some(assignment) = assignment {
            next[*id].put("placement", Value::Vector(assignment.tile.to_vec()))?;
            if let Some(class) = &assignment.primary {
                formation_placement::promote_primary(&mut next[*id], class)?;
            }
        }
    }
    let mut changes = vec![];
    if !save_second {
        let healthy = |p: &Value| -> Result<bool> {
            Ok(!p.member("trauma").is_some_and(Value::truthy)
                && !crate::roster::card_status(p, match_id)?.banned)
        };
        let mut used = generated.used.clone();
        // Unassigned selected/priority objects precede other healthy reserves.
        for (i, &id) in selected.iter().enumerate() {
            if used[i] || !healthy(&next[id])? {
                continue;
            }
            changes.push(id);
            used[i] = true;
        }
        for (id, p) in next.iter().enumerate() {
            if selected
                .iter()
                .position(|i| *i == id)
                .is_some_and(|i| used[i])
                || !healthy(p)?
            {
                continue;
            }
            changes.push(id);
        }
        for id in 0..next.len() {
            if selected
                .iter()
                .position(|i| *i == id)
                .is_some_and(|i| used[i])
            {
                continue;
            }
            if !changes.contains(&id) {
                changes.push(id);
            }
        }
        changes = formation_placement::fill_reserves(&mut next, &changes, reserve_capacity)?;
    }
    *players = next;
    *rng = next_rng;
    raw.extend(draws);
    Ok(Applied {
        generated,
        reserves: changes,
    })
}
/// Native generatePlacement_top through its field assignment boundary. The
/// optional secondary-squad fill is a following roster mutation stage.
pub fn generate(
    players: &[&Value],
    request: Generation<'_>,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<Generated> {
    rng.validate()?;
    let mut next = rng.clone();
    let mut draws = vec![];
    let result = generate_inner(players, request, &mut next, &mut draws)?;
    *rng = next;
    raw.extend(draws);
    Ok(result)
}
fn generate_inner(
    players: &[&Value],
    request: Generation<'_>,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<Generated> {
    let len = players.len();
    if request.fill.len() != len
        || request.priorities.len() != len
        || request.domestic.len() != len
        || request.fill.iter().any(|r| *r > 3)
        || request.threshold.is_some_and(|t| !t.is_finite())
    {
        return Err("Invalid native top generation inputs".into());
    }
    let mut groups: [Vec<usize>; 4] = std::array::from_fn(|_| vec![]);
    let mut widths = [0; 4];
    for (i, &role) in request.fill.iter().enumerate() {
        groups[role].push(i);
        if i < 11 {
            widths[role] += 1;
        }
    }
    let mut threshold = request.threshold;
    if threshold.is_some() {
        let mut previous: [Vec<usize>; 4] = std::array::from_fn(|_| vec![]);
        for (i, p) in players.iter().enumerate() {
            let tile = p.placement()?;
            if tile[1] >= 0. {
                previous[crate::formation_selection::placement_role(tile)?].push(i);
            }
        }
        if (1..4).any(|r| previous[r] != groups[r]) {
            threshold = None;
        }
    }
    let mut result = Generated {
        placement: Placement {
            assignments: vec![None; len],
            preserved: [false; 4],
            previous_scores: [0.; 4],
            scores: [-100.; 4],
            threshold,
        },
        used: vec![false; len],
        found_top: [false; 4],
    };
    let mut occupied = vec![];
    for role in 0..4 {
        let group = &groups[role];
        let width = widths[role];
        let mut have_sw = false;
        if role == 1 {
            for &i in group {
                if players[i].selected_class()?.as_deref() == Some("sw") {
                    have_sw = true;
                }
            }
        }
        let ordinary: Vec<Vec<TemplateTile>> =
            if let Some(cases) = formation_placement::ordinary_cases(role, width) {
                cases
                    .iter()
                    .map(|case| {
                        case.iter()
                            .map(|tile| TemplateTile {
                                tile: *tile,
                                label: String::new(),
                            })
                            .collect()
                    })
                    .collect()
            } else {
                vec![request.missing_width_fallback[role]
                    .clone()
                    .ok_or("Native top formation missing-width fallback was not captured")?]
            };
        let defense = if role == 1 {
            defense_cases(request.defense_type, width)
        } else {
            None
        };
        let threat = (role == 2 || role == 3) && !request.threats.is_empty();
        let top_count = if threat {
            1
        } else {
            defense.map_or(0, |v| v.len())
        };
        let mut best = -100.;
        let mut chosen: Option<(Vec<TopPosition>, Vec<usize>)> = None;
        if let Some(t) = threshold {
            let mut score = 0.;
            for &i in group {
                let p = formation_placement::position(players[i].placement()?, 0.)?;
                score += formation_placement::rate(players[i], &[p], &[false], have_sw)?.scores[0];
            }
            result.placement.previous_scores[role] = score;
            best = score * t;
        }
        // The initial boundary is checked even when top_count==0: a positive
        // threshold score can preserve this group without ANY candidate draws.
        let mut phase = 0;
        loop {
            let count = if phase == 0 {
                top_count
            } else {
                ordinary.len()
            };
            for index in 0..count {
                let candidate = if phase == 0 && threat {
                    threat_candidate(request.threats, role, &occupied, rng, raw)?
                } else {
                    let case = if phase == 0 {
                        &defense.unwrap()[index]
                    } else {
                        &ordinary[index]
                    };
                    named_candidate(case, request.attacks, &occupied, rng, raw)?
                };
                let Some(positions) = candidate else {
                    continue;
                };
                let mut used = vec![false; positions.len()];
                let mut ratings = vec![];
                for &i in group {
                    ratings.push(formation_placement::rate_top(
                        players[i],
                        &positions,
                        &used,
                        TopContext {
                            have_sw,
                            priority: request.priorities[i],
                            domestic: request.domestic[i],
                            nationality_quota: request.nationality_quota,
                        },
                    )?);
                }
                let mut remaining = group.clone();
                let mut ordered = vec![];
                let mut score = 0.;
                for _ in 0..width {
                    let next =
                        formation_placement::find_next_positions(&remaining, &ratings, &used)?;
                    let player = *next
                        .players
                        .first()
                        .ok_or("No native top assignment candidate")?;
                    used[next.positions[0]] = true;
                    score += next.scores[0];
                    ordered.push(player);
                    let at = remaining.iter().position(|i| *i == player).unwrap();
                    remaining.remove(at);
                    ratings.remove(at);
                }
                ordered.extend(remaining);
                if score > best {
                    best = score;
                    chosen = Some((positions, ordered));
                }
            }
            if phase == 1 {
                break;
            }
            if best > 0. {
                result.found_top[role] = true;
                break;
            }
            phase = 1;
        }
        result.placement.scores[role] = best;
        let Some((positions, ordered)) = chosen.filter(|(p, _)| !p.is_empty()) else {
            result.placement.preserved[role] = true;
            continue;
        };
        let mut used = vec![false; positions.len()];
        for &i in ordered.iter().take(width) {
            let rated = formation_placement::rate_top(
                players[i],
                &positions,
                &used,
                TopContext {
                    have_sw,
                    priority: request.priorities[i],
                    domestic: request.domestic[i],
                    nationality_quota: request.nationality_quota,
                },
            )?;
            let tile = positions[rated.indices[0]].position.tile;
            used[rated.indices[0]] = true;
            occupied.push(tile);
            result.used[i] = true;
            result.placement.assignments[i] = Some(Assignment {
                tile,
                primary: rated.primary,
            });
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rng() -> Generator {
        Generator {
            seed: 1,
            index: 0,
            cursor: 0,
            words: vec![0; 624],
        }
    }
    fn tile(y: f32, x: f32, label: &str) -> TemplateTile {
        TemplateTile {
            tile: [y, x],
            label: label.into(),
        }
    }
    #[test]
    fn verified_defense_and_threat_templates_keep_order_and_duplicate_labels() {
        assert_eq!(templates().defense.len(), 8);
        assert_eq!(templates().threats.len(), 14);
        assert_eq!(
            templates()
                .defense
                .values()
                .flat_map(|v| v.values())
                .map(Vec::len)
                .sum::<usize>(),
            84
        );
        let case = &defense_cases("far_pass_df", 3).unwrap()[0];
        assert_eq!(
            case.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(),
            vec!["cd", "", "cd"]
        );
        assert_eq!(
            case.iter().map(|p| p.tile).collect::<Vec<_>>(),
            vec![[2., 1.], [3., 1.], [4., 1.]]
        );
        assert_eq!(
            threat_mask("far_pass")
                .unwrap()
                .iter()
                .filter(|p| p.label == "2")
                .count(),
            3
        );
    }
    #[test]
    fn flank_failure_spends_all_draws_and_does_not_mutate_attack_mask() {
        let a = Attacks {
            flank: [0., 1., 0., 0., 0., 1., 0.],
            ..Default::default()
        };
        let mut rng = rng();
        let mut raw = vec![];
        let r = named_candidate(
            &[tile(0., 2., "ld+f"), tile(3., 2., "")],
            &a,
            &[],
            &mut rng,
            &mut raw,
        )
        .unwrap();
        assert!(r.is_none());
        assert_eq!(raw.len(), 2);
        assert_eq!(rng.index, 2);
        assert_eq!(a.flank[1], 1.);
    }
    #[test]
    fn edge_flanks_absorb_adjacent_markers_and_head_suffix_enables_only_matching_row() {
        let a = Attacks {
            flank: [0., 1., 0., 0., 0., 1., 0.],
            head: [1., 0., 0., 0., 0., 0., 0.],
        };
        let r = named_candidate(
            &[tile(0., 2., "ld+hf"), tile(6., 2., "rd+hf")],
            &a,
            &[],
            &mut rng(),
            &mut vec![],
        )
        .unwrap()
        .unwrap();
        assert_eq!(r[0].class.as_deref(), Some("ld"));
        assert_eq!(r[1].class.as_deref(), Some("rd"));
        assert!(r[0].head_play);
        assert!(!r[1].head_play);
    }
    #[test]
    fn unused_flank_tag_clears_class_and_placeholder_is_retained_when_matched() {
        let case = [tile(0., 2., "00+f")];
        let r = named_candidate(&case, &Attacks::default(), &[], &mut rng(), &mut vec![])
            .unwrap()
            .unwrap();
        assert!(r[0].class.is_none());
        let a = Attacks {
            flank: [1., 0., 0., 0., 0., 0., 0.],
            ..Default::default()
        };
        let r = named_candidate(&case, &a, &[], &mut rng(), &mut vec![])
            .unwrap()
            .unwrap();
        assert_eq!(r[0].class.as_deref(), Some("00"));
    }
    #[test]
    fn occupied_tile_rejection_happens_after_all_candidate_draws() {
        let mut rng = rng();
        let mut raw = vec![];
        assert!(named_candidate(
            &[tile(0., 2., ""), tile(6., 2., "")],
            &Attacks::default(),
            &[[0., 2.]],
            &mut rng,
            &mut raw
        )
        .unwrap()
        .is_none());
        assert_eq!(raw.len(), 2);
    }
    #[test]
    fn threat_role_filter_precedes_draws_and_copies_priority_zero() {
        let points = [
            ThreatTile {
                tile: [0., 0.],
                roles: vec![3],
                priorities: vec![],
            },
            ThreatTile {
                tile: [3., 5.],
                roles: vec![2],
                priorities: vec![0, 4],
            },
        ];
        let mut rng = rng();
        let mut raw = vec![];
        let p = threat_candidate(&points, 2, &[], &mut rng, &mut raw)
            .unwrap()
            .unwrap();
        assert_eq!(raw.len(), 1);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].priorities, vec![0, 4]);
    }
    fn squad() -> Vec<Value> {
        let tiles = [
            [3., 0.],
            [0., 2.],
            [2., 2.],
            [4., 2.],
            [6., 2.],
            [1., 5.],
            [3., 5.],
            [5., 5.],
            [1., 9.],
            [3., 9.],
            [5., 9.],
        ];
        tiles
            .iter()
            .enumerate()
            .map(|(i, t)| {
                Value::Object(vec![
                    (
                        "class".into(),
                        Value::Number(if i == 0 {
                            0.
                        } else if i < 5 {
                            1.
                        } else if i < 8 {
                            2.
                        } else {
                            3.
                        }),
                    ),
                    ("class_star".into(), Value::Number(1.)),
                    ("placement".into(), Value::Vector(t.to_vec())),
                ])
            })
            .collect()
    }
    fn request<'a>(
        fill: &'a [usize],
        priority: &'a [Option<usize>],
        domestic: &'a [bool],
        kind: &'a str,
        attacks: &'a Attacks,
        fallback: &'a [Option<Vec<TemplateTile>>; 4],
        threshold: Option<f32>,
    ) -> Generation<'a> {
        Generation {
            fill,
            priorities: priority,
            domestic,
            nationality_quota: false,
            defense_type: kind,
            attacks,
            threats: &[],
            threshold,
            missing_width_fallback: fallback,
        }
    }
    #[test]
    fn full_top_generation_ordinary_candidates_draw_exactly_and_avoid_cross_role_overlap() {
        let players = squad();
        let refs: Vec<_> = players.iter().collect();
        let mut rng = rng();
        let mut raw = vec![];
        let r = generate(
            &refs,
            request(
                &[0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3],
                &[None; 11],
                &[false; 11],
                "",
                &Attacks::default(),
                &[None, None, None, None],
                None,
            ),
            &mut rng,
            &mut raw,
        )
        .unwrap();
        assert_eq!(raw.len(), 190);
        assert_eq!(rng.index, 190);
        assert!(r.used.iter().all(|v| *v));
        assert_eq!(r.found_top, [false; 4]);
        let tiles: Vec<_> = r
            .placement
            .assignments
            .iter()
            .map(|a| a.as_ref().unwrap().tile)
            .collect();
        assert!((0..11).all(|i| (0..i).all(|j| tiles[i] != tiles[j])));
    }
    #[test]
    fn positive_threshold_preserves_ordinary_groups_without_candidate_draws() {
        let players = squad();
        let refs: Vec<_> = players.iter().collect();
        let mut raw = vec![];
        let r = generate(
            &refs,
            request(
                &[0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3],
                &[None; 11],
                &[false; 11],
                "",
                &Attacks::default(),
                &[None, None, None, None],
                Some(2.),
            ),
            &mut rng(),
            &mut raw,
        )
        .unwrap();
        assert!(raw.is_empty());
        assert_eq!(r.placement.preserved, [true; 4]);
        assert_eq!(r.found_top, [true; 4]);
        assert!(r.used.iter().all(|v| !*v));
    }
    #[test]
    fn special_defense_cases_precede_ordinary_and_positive_threshold_still_draws_them() {
        let players = squad();
        let refs: Vec<_> = players.iter().collect();
        let mut raw = vec![];
        let attacks = Attacks::default();
        let req = request(
            &[0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3],
            &[None; 11],
            &[false; 11],
            "far_pass_df",
            &attacks,
            &[None, None, None, None],
            None,
        );
        let r = generate(&refs, req, &mut rng(), &mut raw).unwrap();
        assert!(r.found_top[1]);
        assert_eq!(raw.len(), 142);
        raw.clear();
        let attacks = Attacks::default();
        let fallback = [None, None, None, None];
        let req = request(
            &[0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3],
            &[None; 11],
            &[false; 11],
            "far_pass_df",
            &attacks,
            &fallback,
            Some(100.),
        );
        let r = generate(&refs, req, &mut rng(), &mut raw).unwrap();
        assert_eq!(raw.len(), 12);
        assert_eq!(r.placement.preserved, [true; 4]);
    }
    #[test]
    fn extra_selected_players_do_not_increase_starting_width_or_candidate_draw_count() {
        let mut players = squad();
        players.push(players[10].clone());
        let refs: Vec<_> = players.iter().collect();
        let mut raw = vec![];
        let r = generate(
            &refs,
            request(
                &[0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3],
                &[None; 12],
                &[false; 12],
                "",
                &Attacks::default(),
                &[None, None, None, None],
                None,
            ),
            &mut rng(),
            &mut raw,
        )
        .unwrap();
        assert_eq!(raw.len(), 190);
        assert_eq!(r.used.iter().filter(|v| **v).count(), 11);
        assert!(!r.used[11]);
    }
    #[test]
    fn missing_native_fallback_is_explicit_and_rolls_back_prior_group_draws() {
        let players = squad();
        let refs: Vec<_> = players.iter().collect();
        let mut rng = rng();
        let mut raw = vec![77];
        assert!(generate(
            &refs,
            request(
                &[0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
                &[None; 11],
                &[false; 11],
                "",
                &Attacks::default(),
                &[None, None, None, None],
                None
            ),
            &mut rng,
            &mut raw
        )
        .is_err());
        assert_eq!(rng.index, 0);
        assert_eq!(raw, vec![77]);
    }
    #[test]
    fn resolved_fallback_draws_all_tiles_even_for_empty_role_groups() {
        let players = squad();
        let refs = [&players[6]];
        let mut raw = vec![];
        let r = generate(
            &refs,
            request(
                &[2],
                &[None],
                &[false],
                "",
                &Attacks::default(),
                native_missing_width_fallback(),
                None,
            ),
            &mut rng(),
            &mut raw,
        )
        .unwrap();
        assert_eq!(raw.len(), 23);
        assert_eq!(r.placement.preserved, [false; 4]);
        assert_eq!(r.placement.scores[0], 0.);
        assert!(r.used[0]);
    }
    #[test]
    fn top_reserves_prioritize_unassigned_selected_players_before_other_healthy_players() {
        let mut players = squad();
        let mut extra = players[10].clone();
        extra
            .put("placement", Value::Vector(vec![0., -1.]))
            .unwrap();
        players.extend([extra.clone(), extra.clone(), extra]);
        players[12].put("trauma", Value::Number(3.)).unwrap();
        let mut selected: Vec<_> = (0..11).collect();
        selected.extend([12, 11]);
        let r = generate_roster(
            &mut players,
            &selected,
            request(
                &[0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 3],
                &[None; 13],
                &[false; 13],
                "",
                &Attacks::default(),
                native_missing_width_fallback(),
                None,
            ),
            "amateur",
            2,
            false,
            &mut rng(),
            &mut vec![],
        )
        .unwrap();
        assert_eq!(r.reserves, vec![11, 13, 12]);
        assert_eq!(players[11].placement().unwrap(), [0., -1.]);
        assert_eq!(players[13].placement().unwrap(), [1., -1.]);
        assert_eq!(players[12].placement().unwrap(), [0., -2.]);
        assert_eq!(r.generated.used.iter().filter(|v| **v).count(), 11);
    }
    #[test]
    fn top_save_second_skips_invalid_unselected_roster_entries() {
        let mut players = squad();
        players.push(Value::Null);
        let selected: Vec<_> = (0..11).collect();
        let mut raw = vec![];
        let r = generate_roster(
            &mut players,
            &selected,
            request(
                &[0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3],
                &[None; 11],
                &[false; 11],
                "",
                &Attacks::default(),
                native_missing_width_fallback(),
                None,
            ),
            "amateur",
            7,
            true,
            &mut rng(),
            &mut raw,
        )
        .unwrap();
        assert!(r.reserves.is_empty());
        assert!(matches!(players[11], Value::Null));
        assert_eq!(raw.len(), 190);
    }
    #[test]
    fn top_late_reserve_error_rolls_back_placements_and_generator() {
        let mut players = squad();
        players.push(Value::Null);
        let before = serde_json::to_string(&players).unwrap();
        let selected: Vec<_> = (0..11).collect();
        let mut rng = rng();
        let mut raw = vec![18];
        assert!(generate_roster(
            &mut players,
            &selected,
            request(
                &[0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3],
                &[None; 11],
                &[false; 11],
                "",
                &Attacks::default(),
                native_missing_width_fallback(),
                None
            ),
            "amateur",
            7,
            false,
            &mut rng,
            &mut raw
        )
        .is_err());
        assert_eq!(serde_json::to_string(&players).unwrap(), before);
        assert_eq!(rng.index, 0);
        assert_eq!(raw, vec![18]);
    }
}
