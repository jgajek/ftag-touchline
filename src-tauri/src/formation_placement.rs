//! Installed formation.script selected-lineup placement and reserve fill.
//! Candidate order, class2 storage order and every candidate RNG draw matter.
use crate::{draw_forecast::Generator, format::Result, roster::Value};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Clone, Debug)]
pub struct Position {
    pub tile: [f32; 2],
    pub role: usize,
    pub generic: f32,
    pub bonuses: Vec<String>,
    pub adjust: f32,
}
#[derive(Clone, Debug)]
pub struct TopPosition {
    pub position: Position,
    pub class: Option<String>,
    pub head_play: bool,
    pub priorities: Vec<usize>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct TopContext {
    pub have_sw: bool,
    /// Decimal native entry name, preserving the truthy string "0".
    pub priority: Option<usize>,
    pub domestic: bool,
    pub nationality_quota: bool,
}
#[derive(Deserialize)]
struct Geometry {
    tile: [f32; 2],
    role: usize,
    generic: f32,
    bonuses: Vec<String>,
}
#[derive(Deserialize)]
struct Data {
    forms: [BTreeMap<String, Vec<Vec<[f32; 2]>>>; 4],
    positions: Vec<Geometry>,
}
fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/formation_placement.json")).unwrap()
    })
}
pub fn ordinary_cases(role: usize, width: usize) -> Option<&'static [Vec<[f32; 2]>]> {
    data()
        .forms
        .get(role)?
        .get(&width.to_string())
        .map(Vec::as_slice)
}
pub fn position(tile: [f32; 2], adjust: f32) -> Result<Position> {
    let p = data()
        .positions
        .iter()
        .find(|p| p.tile == tile)
        .ok_or("Invalid native formation tile")?;
    if !adjust.is_finite() {
        return Err("Invalid native formation adjustment".into());
    }
    Ok(Position {
        tile,
        role: p.role,
        generic: p.generic,
        bonuses: p.bonuses.clone(),
        adjust,
    })
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Assignment {
    pub tile: [f32; 2],
    pub primary: Option<String>,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Placement {
    /// Same indices as the supplied selected lineup; None means unchanged.
    pub assignments: Vec<Option<Assignment>>,
    pub preserved: [bool; 4],
    pub previous_scores: [f32; 4],
    pub scores: [f32; 4],
    pub threshold: Option<f32>,
}
/// generatePlacement2's selected-lineup assignment stage. Reserve fill is a
/// separate following stage. All candidates, including rejected candidates,
/// consume one primary-generator FloatRnd(0.1) per tile before evaluation.
pub fn generate(
    players: &[&Value],
    fill: &[usize],
    threshold: Option<f32>,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<Placement> {
    rng.validate()?;
    let mut next_rng = rng.clone();
    let mut next_raw = vec![];
    let result = generate_inner(players, fill, threshold, &mut next_rng, &mut next_raw)?;
    *rng = next_rng;
    raw.extend(next_raw);
    Ok(result)
}
fn generate_inner(
    players: &[&Value],
    fill: &[usize],
    mut threshold: Option<f32>,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<Placement> {
    if players.len() != fill.len()
        || fill.iter().any(|r| *r > 3)
        || threshold.is_some_and(|t| !t.is_finite())
    {
        return Err("Invalid native selected formation".into());
    }
    let mut groups: [Vec<usize>; 4] = std::array::from_fn(|_| vec![]);
    for (i, role) in fill.iter().enumerate() {
        groups[*role].push(i);
    }
    if threshold.is_some() {
        let mut previous: [Vec<usize>; 4] = std::array::from_fn(|_| vec![]);
        for (i, p) in players.iter().enumerate() {
            let tile = p.placement()?;
            if tile[1] < 0. {
                continue;
            }
            previous[crate::formation_selection::placement_role(tile)?].push(i);
        }
        if (1..4).any(|r| previous[r] != groups[r]) {
            threshold = None;
        }
    }
    let mut output = Placement {
        assignments: vec![None; players.len()],
        preserved: [false; 4],
        previous_scores: [0.; 4],
        scores: [-100.; 4],
        threshold,
    };
    for role in 0..4 {
        let group = &groups[role];
        let mut have_sw = false;
        if role == 1 {
            for i in group {
                if players[*i].selected_class()?.as_deref() == Some("sw") {
                    have_sw = true;
                }
            }
        }
        let mut best = -100.;
        if let Some(t) = threshold {
            let mut score = 0.;
            for i in group {
                let pos = position(players[*i].placement()?, 0.)?;
                score += rate(players[*i], &[pos], &[false], have_sw)?.scores[0];
            }
            output.previous_scores[role] = score;
            best = score * t;
        }
        let mut chosen = None;
        if let Some(cases) = data().forms[role].get(&group.len().to_string()) {
            for case in cases {
                let mut positions = vec![];
                for tile in case {
                    positions.push(position(*tile, rng.float(0.1, raw))?);
                }
                let mut used = vec![false; positions.len()];
                let mut ordered = group.clone();
                if group.len() > 1 {
                    let mut keys = vec![0.; players.len()];
                    for i in group {
                        let r = rate(players[*i], &positions, &used, have_sw)?;
                        keys[*i] = (r.scores[0] + r.scores[0]) - r.scores[1];
                    }
                    ordered.sort_by(|a, b| keys[*b].partial_cmp(&keys[*a]).unwrap());
                }
                let mut score = 0.;
                for i in &ordered {
                    let r = rate(players[*i], &positions, &used, have_sw)?;
                    used[r.indices[0]] = true;
                    score += r.scores[0];
                }
                if score > best {
                    best = score;
                    chosen = Some((positions, ordered));
                }
            }
        }
        output.scores[role] = best;
        let Some((positions, ordered)) = chosen else {
            output.preserved[role] = true;
            continue;
        };
        let mut used = vec![false; positions.len()];
        for i in ordered {
            let r = rate(players[i], &positions, &used, have_sw)?;
            output.assignments[i] = Some(Assignment {
                tile: positions[r.indices[0]].tile,
                primary: r.primary,
            });
            used[r.indices[0]] = true;
        }
    }
    Ok(output)
}

#[derive(Clone, Debug, Serialize)]
pub struct AppliedPlacement {
    pub placement: Placement,
    /// Campaign indices in native sorted reserve order.
    pub reserves: Vec<usize>,
}
fn specialist_base(class: &str) -> Result<usize> {
    match class {
        "cd" | "ld" | "rd" | "sw" => Ok(1),
        "cm" | "lm" | "rm" | "dm" | "am" => Ok(2),
        "cf" | "lf" | "rf" => Ok(3),
        _ => Err("Native reserve class has no specialist base".into()),
    }
}
/// fill_changes: the installed condition is literally class > 1, so ordinary
/// defenders do not receive the two defender priority slots. Preserve it.
pub(crate) fn fill_reserves(
    players: &mut [Value],
    changes: &[usize],
    capacity: usize,
) -> Result<Vec<usize>> {
    let mut limits = [1, 2, 2, 2, 0];
    let mut keyed = vec![];
    for id in changes {
        let p = players.get(*id).ok_or("Invalid native reserve index")?;
        let base = p.basic_class()?;
        let star = p.required("class_star")?.number()?;
        let mut class = 4;
        if base == 0 && star > 1. && p.member("class2").is_none() {
            class = 0;
        }
        if base > 1 && star > 1. {
            class = base;
            if let Some(selected) = p.selected_class()? {
                class = specialist_base(&selected)?;
            }
        }
        let key = if limits[class] > 0 {
            limits[class] -= 1;
            0
        } else {
            1
        };
        keyed.push((key, *id));
    }
    keyed.sort_by_key(|x| x.0);
    let ordered: Vec<_> = keyed.into_iter().map(|(_, id)| id).collect();
    for (index, id) in ordered.iter().enumerate() {
        // The first coordinate is the sorted loop index, not a literal zero.
        let tile = if index < capacity {
            [index as f32, -1.]
        } else {
            [(index - capacity) as f32, -2.]
        };
        players[*id].put("placement", Value::Vector(tile.to_vec()))?;
    }
    Ok(ordered)
}
pub(crate) fn promote_primary(player: &mut Value, class: &str) -> Result<()> {
    let classes = player
        .member_mut("class2")
        .ok_or("Missing native placement classes")?;
    let Value::Object(entries) = classes else {
        return Err("Expected mutable native placement classes".into());
    };
    let chosen = entries
        .iter()
        .position(|(_, v)| v.text() == Some(class))
        .ok_or("Placement selected an unlearned class")?;
    let old = entries
        .iter()
        .position(|(k, _)| k == "a")
        .ok_or("Missing native primary placement class")?;
    entries[old].0.clear();
    entries[chosen].0 = "a".into();
    Ok(())
}
/// Full generatePlacement2 mutation boundary, including the optional reserve
/// fill. IDs refer to campaign roster entries, never reassigned field IDs.
/// Player state and generator both commit only after the whole operation succeeds.
pub fn generate_roster(
    players: &mut Vec<Value>,
    selected: &[usize],
    fill: &[usize],
    threshold: Option<f32>,
    match_id: &str,
    reserve_capacity: usize,
    save_second: bool,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<AppliedPlacement> {
    if selected
        .iter()
        .enumerate()
        .any(|(i, id)| *id >= players.len() || selected[..i].contains(id))
    {
        return Err("Invalid native selected roster indices".into());
    }
    let mut next = players.clone();
    let mut next_rng = rng.clone();
    let mut next_raw = vec![];
    let refs: Vec<_> = selected.iter().map(|id| &next[*id]).collect();
    let placement = generate(&refs, fill, threshold, &mut next_rng, &mut next_raw)?;
    for (id, assignment) in selected.iter().zip(&placement.assignments) {
        if let Some(assignment) = assignment {
            next[*id].put("placement", Value::Vector(assignment.tile.to_vec()))?;
            if let Some(class) = &assignment.primary {
                promote_primary(&mut next[*id], class)?;
            }
        }
    }
    let mut changes = vec![];
    if !save_second {
        for (id, p) in next.iter().enumerate() {
            if selected.contains(&id)
                || p.member("trauma").is_some_and(Value::truthy)
                || crate::roster::card_status(p, match_id)?.banned
            {
                continue;
            }
            changes.push(id);
        }
        for id in 0..next.len() {
            if !selected.contains(&id) && !changes.contains(&id) {
                changes.push(id);
            }
        }
        changes = fill_reserves(&mut next, &changes, reserve_capacity)?;
    }
    *players = next;
    *rng = next_rng;
    raw.extend(next_raw);
    Ok(AppliedPlacement {
        placement,
        reserves: changes,
    })
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Rating {
    pub scores: Vec<f32>,
    pub indices: Vec<usize>,
    /// Native only requests a primary-class rename for multiclass players.
    pub primary: Option<String>,
}
fn wing(class: &str) -> Result<bool> {
    match class {
        "ld" | "rd" | "lm" | "rm" | "lf" | "rf" => Ok(true),
        "gk" | "df" | "mf" | "fw" | "sw" | "cd" | "dm" | "cm" | "am" | "cf" => Ok(false),
        _ => Err("Unknown native placement class".into()),
    }
}
fn rate_class(
    base: usize,
    class: Option<&str>,
    positions: &[Position],
    used: &[bool],
    have_sw: bool,
) -> Result<Rating> {
    let mut scores = vec![-100.; positions.len()];
    for (i, pos) in positions.iter().enumerate() {
        if used[i] {
            continue;
        }
        let (s1, s2) = base_score(base, class, pos, have_sw)?;
        scores[i] = (s1 + s2) + pos.adjust;
    }
    let mut indices: Vec<_> = (0..positions.len()).collect();
    indices.sort_by(|a, b| scores[*b].partial_cmp(&scores[*a]).unwrap());
    Ok(Rating {
        scores: indices.iter().map(|i| scores[*i]).collect(),
        indices,
        primary: class.map(str::to_owned),
    })
}
fn base_score(
    base: usize,
    class: Option<&str>,
    pos: &Position,
    have_sw: bool,
) -> Result<(f32, f32)> {
    let mut s1 = if pos.role == base { 1. } else { 0. };
    let mut s2 = pos.generic;
    if let Some(class) = class {
        if pos.bonuses.iter().any(|c| c == class) {
            s2 = 1.;
        } else if wing(class)? {
            s2 = 0.;
            s1 *= 0.7_f32;
        }
        if have_sw && class != "sw" && pos.bonuses.iter().any(|c| c == "sw") {
            s2 = -1.;
        }
    }
    Ok((s1, s2))
}
fn head_rank(player: &Value) -> Result<f32> {
    let Value::Object(skills) = player.required("skill")? else {
        return Err("Expected native placement skill slots".into());
    };
    if skills.len() < 2 {
        return Err("Missing native placement skill slot".into());
    }
    let mut rank = 0.;
    for (_, skill) in skills.iter().take(2) {
        if matches!(skill, Value::Object(_) | Value::Table(_))
            && skill.required("id")?.text() == Some("skill_head_play")
        {
            rank = skill.required("level")?.number()?;
        }
    }
    Ok(rank)
}
fn rate_top_class(
    player: &Value,
    base: usize,
    class: &str,
    generic: bool,
    positions: &[TopPosition],
    used: &[bool],
    context: TopContext,
) -> Result<Rating> {
    let mut scores = vec![-100.; positions.len()];
    for (i, top) in positions.iter().enumerate() {
        if used[i] {
            continue;
        }
        let pos = &top.position;
        let (s1, mut s2) = base_score(base, (!generic).then_some(class), pos, context.have_sw)?;
        if let Some(target) = &top.class {
            s2 = if target == class { 2. } else { 0. };
            if target == "df" && class == "cd" {
                s2 = 1.;
            }
        }
        if top.head_play {
            let h = head_rank(player)?;
            if h != 0. {
                s2 += h * 0.5_f32;
            } else {
                s2 -= 1.;
            }
        }
        if context
            .priority
            .is_some_and(|p| top.priorities.contains(&p))
        {
            s2 += 5.;
        }
        if context.domestic && context.nationality_quota && !(pos.tile == [3., 0.] && class != "gk")
        {
            s2 += 3.;
        }
        scores[i] = (s1 + s2) + pos.adjust;
    }
    let mut indices: Vec<_> = (0..positions.len()).collect();
    indices.sort_by(|a, b| scores[*b].partial_cmp(&scores[*a]).unwrap());
    Ok(Rating {
        scores: indices.iter().map(|i| scores[*i]).collect(),
        indices,
        primary: Some(class.into()),
    })
}
/// Native rate_placement_top/top3. class_score is accepted by the script but
/// unused; all modifiers apply in source order to the secondary positional score.
pub fn rate_top(
    player: &Value,
    positions: &[TopPosition],
    used: &[bool],
    context: TopContext,
) -> Result<Rating> {
    if positions.is_empty()
        || positions.len() != used.len()
        || positions.iter().any(|top| {
            let p = &top.position;
            p.role > 3
                || !p.generic.is_finite()
                || !p.adjust.is_finite()
                || p.tile.iter().any(|v| !v.is_finite())
        })
    {
        return Err("Invalid native top placement candidates".into());
    }
    // Template tags include "00" (from "00+f"/"00+h"). These are
    // comparison targets, not learned classes; do not validate them as classes.
    let base = player.basic_class()?;
    player.required("class_star")?.number()?;
    let generic = player.member("class2").is_none();
    let classes: Vec<&str> = if generic {
        vec![["gk", "df", "mf", "fw"][base]]
    } else {
        let (Value::Object(entries) | Value::Table(entries)) = player.required("class2")? else {
            return Err("Invalid native top placement classes".into());
        };
        entries
            .iter()
            .map(|(_, v)| {
                v.text()
                    .ok_or_else(|| "Invalid native top placement class".into())
            })
            .collect::<Result<_>>()?
    };
    if classes.is_empty() {
        return Err("Empty native top placement classes".into());
    }
    for c in &classes {
        wing(c)?;
    }
    let mut best = rate_top_class(player, base, classes[0], generic, positions, used, context)?;
    if classes.len() <= 1 {
        best.primary = None;
    }
    for c in classes.iter().skip(1) {
        let next = rate_top_class(player, base, c, false, positions, used, context)?;
        if next.scores[0] > best.scores[0] {
            best = next;
        }
    }
    Ok(best)
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct NextPositions {
    pub players: Vec<usize>,
    pub positions: Vec<usize>,
    pub scores: Vec<f32>,
}
/// Native find_next_pos reuses the cached top ratings, removes used tiles,
/// and reprioritizes players using best + (best - second) * 0.5. The caller
/// consumes the first entry, marks that tile, then removes that player/rating.
pub fn find_next_positions(
    players: &[usize],
    ratings: &[Rating],
    used: &[bool],
) -> Result<NextPositions> {
    if players.len() != ratings.len() {
        return Err("Invalid native cached placement ratings".into());
    }
    let mut rows = vec![];
    for (slot, rating) in ratings.iter().enumerate() {
        let mut ids = rating.indices.clone();
        ids.sort_unstable();
        if rating.scores.len() != used.len()
            || ids != (0..used.len()).collect::<Vec<_>>()
            || rating.scores.iter().any(|v| !v.is_finite())
        {
            return Err("Invalid native cached placement ranking".into());
        }
        let mut available: Vec<_> = rating
            .indices
            .iter()
            .copied()
            .zip(rating.scores.iter().copied())
            .filter(|(p, _)| !used[*p])
            .collect();
        available.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let Some(&(position, score)) = available.first() else {
            return Err("No available native placement tile".into());
        };
        let key = if available.len() > 1 {
            score + ((score - available[1].1) * 0.5_f32)
        } else {
            score
        };
        rows.push((key, players[slot], position, score));
    }
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    Ok(NextPositions {
        players: rows.iter().map(|r| r.1).collect(),
        positions: rows.iter().map(|r| r.2).collect(),
        scores: rows.iter().map(|r| r.3).collect(),
    })
}
/// class_score is intentionally absent: the installed function accepts it but
/// never reads it. Player class_star is also read without affecting the score.
pub fn rate(
    player: &Value,
    positions: &[Position],
    used: &[bool],
    have_sw: bool,
) -> Result<Rating> {
    if positions.is_empty()
        || positions.len() != used.len()
        || positions.iter().any(|p| {
            p.role > 3
                || !p.generic.is_finite()
                || !p.adjust.is_finite()
                || p.tile.iter().any(|x| !x.is_finite())
        })
    {
        return Err("Invalid native placement candidates".into());
    }
    let base = player.basic_class()?;
    player.required("class_star")?.number()?;
    let classes: Vec<&str> = match player.member("class2") {
        None => vec![],
        Some(Value::Object(v) | Value::Table(v)) => v
            .iter()
            .map(|(_, v)| {
                v.text()
                    .ok_or_else(|| "Invalid native placement class list".to_string())
            })
            .collect::<Result<_>>()?,
        _ => return Err("Invalid native placement class list".into()),
    };
    if player.member("class2").is_some() && classes.is_empty() {
        return Err("Empty native placement class list".into());
    }
    for class in &classes {
        wing(class)?;
    }
    let mut result = rate_class(base, classes.first().copied(), positions, used, have_sw)?;
    if classes.len() <= 1 {
        result.primary = None;
    }
    for class in classes.iter().skip(1) {
        let next = rate_class(base, Some(class), positions, used, have_sw)?;
        if next.scores[0] > result.scores[0] {
            result = next;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn player(base: f64, classes: &[&str]) -> Value {
        let mut v = vec![
            ("class".into(), Value::Number(base)),
            ("class_star".into(), Value::Number(2.)),
        ];
        if !classes.is_empty() {
            v.push((
                "class2".into(),
                Value::Object(
                    classes
                        .iter()
                        .enumerate()
                        .map(|(i, c)| {
                            (
                                if i == 0 { "a" } else { "" }.into(),
                                Value::Text((*c).into()),
                            )
                        })
                        .collect(),
                ),
            ));
        }
        Value::Object(v)
    }
    fn pos(role: usize, generic: f32, bonus: &[&str], adjust: f32) -> Position {
        Position {
            tile: [3., 3.],
            role,
            generic,
            bonuses: bonus.iter().map(|s| s.to_string()).collect(),
            adjust,
        }
    }
    #[test]
    fn generic_score_ignores_attributes_and_preserves_ties() {
        let r = rate(
            &player(1., &[]),
            &[
                pos(1, 0.5, &[], 0.),
                pos(2, 0.5, &[], 0.),
                pos(1, 0.5, &[], 0.),
            ],
            &[false; 3],
            false,
        )
        .unwrap();
        assert_eq!(r.indices, vec![0, 2, 1]);
        assert_eq!(r.scores, vec![1.5, 1.5, 0.5]);
        assert_eq!(r.primary, None);
    }
    #[test]
    fn wing_off_zone_penalty_and_sweeper_reservation() {
        let p = player(1., &["ld"]);
        let tiles = [
            pos(1, 0.5, &[], 0.09),
            pos(1, 0.5, &["ld"], 0.),
            pos(1, 0.5, &["sw"], 0.),
        ];
        let r = rate(&p, &tiles, &[false; 3], true).unwrap();
        assert_eq!(r.indices, vec![1, 0, 2]);
        assert_eq!(r.scores, vec![2., 0.7_f32 + 0.09, 0.7_f32 - 1.]);
        assert_eq!(r.primary, None);
    }
    #[test]
    fn multiclass_uses_storage_order_and_strict_improvement() {
        let p = player(2., &["cm", "am"]);
        let tiles = [pos(2, 0.5, &["am"], 0.), pos(2, 0.5, &["cm"], 0.)];
        let r = rate(&p, &tiles, &[false; 2], false).unwrap();
        assert_eq!(r.primary.as_deref(), Some("cm"));
        assert_eq!(r.indices, vec![1, 0]);
        let r = rate(&p, &tiles, &[false, true], false).unwrap();
        assert_eq!(r.primary.as_deref(), Some("am"));
        assert_eq!(r.indices, vec![0, 1]);
        assert_eq!(r.scores, vec![2., -100.]);
    }
    #[test]
    fn used_candidates_keep_native_sentinel_even_when_all_used() {
        let r = rate(
            &player(1., &["sw"]),
            &[pos(1, 0., &[], 0.), pos(1, 0., &[], 0.)],
            &[true; 2],
            true,
        )
        .unwrap();
        assert_eq!(r.indices, vec![0, 1]);
        assert_eq!(r.scores, vec![-100.; 2]);
    }
    fn rng() -> Generator {
        Generator {
            seed: 1,
            index: 0,
            cursor: 0,
            words: vec![0; 624],
        }
    }
    fn placed(base: f64, classes: &[&str], tile: [f32; 2]) -> Value {
        let Value::Object(mut fields) = player(base, classes) else {
            unreachable!()
        };
        fields.push(("placement".into(), Value::Vector(tile.to_vec())));
        Value::Object(fields)
    }
    #[test]
    fn native_geometry_keeps_fractional_generic_and_bonus_thresholds() {
        assert_eq!(position([3., 8.], 0.).unwrap().generic, 0.5);
        assert_eq!(
            position([1., 8.], 0.).unwrap().generic,
            0.550000011920929_f32 * 0.5
        );
        let dm = position([3., 4.], 0.).unwrap();
        assert!(dm.bonuses.contains(&"dm".into()));
        assert!(!position([2., 5.], 0.)
            .unwrap()
            .bonuses
            .contains(&"dm".into()));
        assert!(position([0., 0.], 0.).is_err());
    }
    #[test]
    fn every_rejected_candidate_spends_draws_and_first_equal_candidate_wins() {
        let p = placed(3., &[], [3., 8.]);
        let mut rng = rng();
        let mut raw = vec![];
        let r = generate(&[&p], &[3], None, &mut rng, &mut raw).unwrap();
        assert_eq!(raw.len(), 5);
        assert_eq!(rng.index, 5);
        assert_eq!(
            r.assignments[0].as_ref().unwrap().tile,
            data().forms[3]["1"][0][0]
        );
    }
    #[test]
    fn threshold_keeps_tiles_but_still_draws_all_candidates() {
        let p = placed(3., &[], [3., 8.]);
        let mut rng = rng();
        let mut raw = vec![];
        let r = generate(&[&p], &[3], Some(100.), &mut rng, &mut raw).unwrap();
        assert_eq!(r.threshold, Some(100.));
        assert_eq!(r.previous_scores[3], 1.5);
        assert!(r.preserved[3]);
        assert_eq!(r.assignments[0], None);
        assert_eq!(raw.len(), 5);
    }
    #[test]
    fn mismatched_roles_disable_threshold_globally() {
        let p = placed(3., &[], [3., 8.]);
        let mut rng = rng();
        let mut raw = vec![];
        let r = generate(&[&p], &[2], Some(100.), &mut rng, &mut raw).unwrap();
        assert_eq!(r.threshold, None);
        assert!(r.assignments[0].is_some());
        assert_eq!(raw.len(), 10);
    }
    #[test]
    fn greedy_assignment_is_unique_and_draws_for_every_case() {
        let players = [
            placed(1., &["ld"], [0., 3.]),
            placed(1., &["cd", "sw"], [3., 2.]),
            placed(1., &["rd"], [6., 3.]),
        ];
        let refs: Vec<_> = players.iter().collect();
        let mut rng = rng();
        let mut raw = vec![];
        let r = generate(&refs, &[1; 3], None, &mut rng, &mut raw).unwrap();
        assert_eq!(raw.len(), 27);
        let tiles: Vec<_> = r
            .assignments
            .iter()
            .map(|a| a.as_ref().unwrap().tile)
            .collect();
        assert!((0..3).all(|i| (0..i).all(|j| tiles[i] != tiles[j])));
        assert!(r.assignments[1].as_ref().unwrap().primary.is_some());
    }
    #[test]
    fn late_error_rolls_back_generator_and_raw_buffer() {
        let good = placed(0., &[], [3., 0.]);
        let bad = Value::Null;
        let mut rng = rng();
        let mut raw = vec![42];
        assert!(generate(&[&good, &bad], &[0, 1], None, &mut rng, &mut raw).is_err());
        assert_eq!(rng.index, 0);
        assert_eq!(rng.cursor, 0);
        assert_eq!(raw, vec![42]);
    }
    #[test]
    fn reserves_preserve_literal_class_priority_and_sorted_bench_coordinates() {
        let mut players = vec![
            player(1., &[]),
            player(2., &[]),
            player(3., &[]),
            player(0., &[]),
            player(2., &[]),
            player(2., &[]),
            player(3., &[]),
        ];
        let order = fill_reserves(&mut players, &[0, 1, 2, 3, 4, 5, 6], 3).unwrap();
        assert_eq!(order, vec![1, 2, 3, 4, 6, 0, 5]);
        for (i, id) in order.iter().enumerate() {
            assert_eq!(
                players[*id].placement().unwrap(),
                if i < 3 {
                    [i as f32, -1.]
                } else {
                    [(i - 3) as f32, -2.]
                }
            );
        }
    }
    #[test]
    fn primary_rename_preserves_class_values_and_storage_order() {
        let mut p = player(2., &["cm", "dm", "am"]);
        promote_primary(&mut p, "am").unwrap();
        let Value::Object(c) = p.member("class2").unwrap() else {
            panic!()
        };
        assert_eq!(
            c.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
            vec!["", "", "a"]
        );
        assert_eq!(
            c.iter().map(|(_, v)| v.text().unwrap()).collect::<Vec<_>>(),
            vec!["cm", "dm", "am"]
        );
        promote_primary(&mut p, "am").unwrap();
        assert_eq!(p.selected_class().unwrap().as_deref(), Some("am"));
        assert!(promote_primary(&mut p, "rm").is_err());
    }
    #[test]
    fn unhealthy_unselected_players_follow_healthy_reserves_before_stable_priority_sort() {
        let mut injured = placed(2., &[], [0., -1.]);
        injured.put("trauma", Value::Number(3.)).unwrap();
        let mut banned = placed(2., &[], [1., -1.]);
        banned
            .put(
                "card",
                Value::Object(vec![
                    ("card2".into(), Value::Vector(vec![1., 0., 0., 0.])),
                    ("recover".into(), Value::Vector(vec![1., 0., 0., 0.])),
                ]),
            )
            .unwrap();
        let mut players = vec![
            placed(0., &[], [3., 0.]),
            injured,
            banned,
            placed(2., &[], [2., -1.]),
            placed(2., &[], [3., -1.]),
        ];
        let result = generate_roster(
            &mut players,
            &[0],
            &[0],
            None,
            "amateur",
            2,
            false,
            &mut rng(),
            &mut vec![],
        )
        .unwrap();
        assert_eq!(result.reserves, vec![3, 4, 1, 2]);
        assert_eq!(players[1].placement().unwrap(), [0., -2.]);
        assert_eq!(players[2].placement().unwrap(), [1., -2.]);
    }
    #[test]
    fn save_second_preserves_unselected_players_even_if_they_are_invalid() {
        let mut players = vec![placed(0., &[], [3., 0.]), Value::Null];
        let result = generate_roster(
            &mut players,
            &[0],
            &[0],
            None,
            "amateur",
            7,
            true,
            &mut rng(),
            &mut vec![],
        )
        .unwrap();
        assert!(result.reserves.is_empty());
        assert!(matches!(players[1], Value::Null));
    }
    #[test]
    fn reserve_failure_after_generated_placement_rolls_back_all_state() {
        let mut players = vec![placed(0., &[], [3., 0.]), Value::Null];
        let before = serde_json::to_string(&players).unwrap();
        let mut rng = rng();
        let mut raw = vec![91];
        assert!(generate_roster(
            &mut players,
            &[0],
            &[0],
            None,
            "amateur",
            7,
            false,
            &mut rng,
            &mut raw
        )
        .is_err());
        assert_eq!(serde_json::to_string(&players).unwrap(), before);
        assert_eq!(rng.index, 0);
        assert_eq!(raw, vec![91]);
    }
    fn top(pos: Position, class: Option<&str>, head: bool, priorities: &[usize]) -> TopPosition {
        TopPosition {
            position: pos,
            class: class.map(str::to_owned),
            head_play: head,
            priorities: priorities.to_vec(),
        }
    }
    #[test]
    fn top_class_override_supersedes_sweeper_penalty_and_keeps_df_cd_exception() {
        let tiles = [top(pos(1, 0.5, &["sw"], 0.), Some("df"), false, &[])];
        let context = TopContext {
            have_sw: true,
            ..Default::default()
        };
        assert_eq!(
            rate_top(&player(1., &["cd"]), &tiles, &[false], context)
                .unwrap()
                .scores,
            vec![2.]
        );
        assert_eq!(
            rate_top(&player(1., &[]), &tiles, &[false], context)
                .unwrap()
                .scores,
            vec![3.]
        );
        assert_eq!(
            rate_top(&player(1., &["sw"]), &tiles, &[false], context)
                .unwrap()
                .scores,
            vec![1.]
        );
    }
    fn with_head(mut p: Value, first: f64, second: Option<f64>) -> Value {
        let skill = |rank| {
            Value::Object(vec![
                ("id".into(), Value::Text("skill_head_play".into())),
                ("level".into(), Value::Number(rank)),
            ])
        };
        p.put(
            "skill",
            Value::Object(vec![
                ("".into(), skill(first)),
                ("".into(), second.map(skill).unwrap_or(Value::Null)),
            ]),
        )
        .unwrap();
        p
    }
    #[test]
    fn top_heading_uses_last_matching_slot_even_if_its_rank_is_zero() {
        let tiles = [top(pos(1, 0.5, &[], 0.), None, true, &[])];
        let p = with_head(player(1., &[]), 3., None);
        assert_eq!(
            rate_top(&p, &tiles, &[false], TopContext::default())
                .unwrap()
                .scores,
            vec![3.]
        );
        let p = with_head(player(1., &[]), 3., Some(0.));
        assert_eq!(
            rate_top(&p, &tiles, &[false], TopContext::default())
                .unwrap()
                .scores,
            vec![0.5]
        );
    }
    #[test]
    fn top_priority_zero_is_present_and_occupied_slots_skip_every_modifier() {
        let tiles = [
            top(pos(2, 0.5, &[], 0.), None, false, &[0]),
            top(pos(2, 0.5, &[], 0.), None, false, &[]),
        ];
        let p = player(2., &[]);
        let context = TopContext {
            priority: Some(0),
            ..Default::default()
        };
        assert_eq!(
            rate_top(&p, &tiles, &[false, false], context)
                .unwrap()
                .scores,
            vec![6.5, 1.5]
        );
        assert_eq!(
            rate_top(&p, &tiles, &[true, false], context)
                .unwrap()
                .scores,
            vec![1.5, -100.]
        );
    }
    #[test]
    fn top_domestic_bonus_excludes_nongoalkeeper_in_literal_goal_tile_only() {
        let context = TopContext {
            domestic: true,
            nationality_quota: true,
            ..Default::default()
        };
        let tiles = [top(position([3., 0.], 0.).unwrap(), None, false, &[])];
        assert_eq!(
            rate_top(&player(1., &[]), &tiles, &[false], context)
                .unwrap()
                .scores,
            vec![0.]
        );
        assert_eq!(
            rate_top(&player(0., &[]), &tiles, &[false], context)
                .unwrap()
                .scores,
            vec![4.]
        );
        let tiles = [top(pos(1, 0.5, &[], 0.), None, false, &[])];
        assert_eq!(
            rate_top(&player(1., &[]), &tiles, &[false], context)
                .unwrap()
                .scores,
            vec![4.5]
        );
    }
    #[test]
    fn top_multiclass_selection_uses_full_modified_score_and_keeps_ties() {
        let p = player(1., &["cd", "sw"]);
        let tiles = [top(pos(1, 0.5, &[], 0.), Some("sw"), false, &[])];
        let r = rate_top(&p, &tiles, &[false], TopContext::default()).unwrap();
        assert_eq!(r.primary.as_deref(), Some("sw"));
        assert_eq!(r.scores, vec![3.]);
        let tiles = [top(pos(1, 0.5, &[], 0.), None, false, &[])];
        assert_eq!(
            rate_top(&p, &tiles, &[false], TopContext::default())
                .unwrap()
                .primary
                .as_deref(),
            Some("cd")
        );
    }
    #[test]
    fn top_used_head_tile_does_not_read_missing_skills() {
        let tiles = [top(pos(1, 0.5, &[], 0.), None, true, &[])];
        assert_eq!(
            rate_top(&player(1., &[]), &tiles, &[true], TopContext::default())
                .unwrap()
                .scores,
            vec![-100.]
        );
        assert!(rate_top(&player(1., &[]), &tiles, &[false], TopContext::default()).is_err());
    }
    #[test]
    fn next_top_position_uses_native_half_gap_key_and_recomputes_after_occupancy() {
        let ratings = [
            Rating {
                scores: vec![10., 0.],
                indices: vec![0, 1],
                primary: None,
            },
            Rating {
                scores: vec![11., 2.],
                indices: vec![0, 1],
                primary: None,
            },
        ];
        let next = find_next_positions(&[40, 70], &ratings, &[false, false]).unwrap();
        assert_eq!(next.players, vec![70, 40]);
        assert_eq!(next.positions, vec![0, 0]);
        assert_eq!(next.scores, vec![11., 10.]);
        let next = find_next_positions(&[40, 70], &ratings, &[true, false]).unwrap();
        assert_eq!(next.players, vec![70, 40]);
        assert_eq!(next.positions, vec![1, 1]);
        assert_eq!(next.scores, vec![2., 0.]);
    }
    #[test]
    fn next_top_position_preserves_player_and_rank_ties_and_rejects_exhaustion() {
        let r = Rating {
            scores: vec![3., 3.],
            indices: vec![1, 0],
            primary: None,
        };
        let next = find_next_positions(&[9, 2], &[r.clone(), r.clone()], &[false, false]).unwrap();
        assert_eq!(next.players, vec![9, 2]);
        assert_eq!(next.positions, vec![1, 1]);
        assert!(find_next_positions(&[9], &[r], &[true, true]).is_err());
    }
    #[test]
    fn top_template_placeholder_is_a_comparison_target_not_a_player_class() {
        let tiles = [top(pos(1, 0.5, &["cd"], 0.), Some("00"), false, &[])];
        assert_eq!(
            rate_top(
                &player(1., &["cd"]),
                &tiles,
                &[false],
                TopContext::default()
            )
            .unwrap()
            .scores,
            vec![1.]
        );
    }
}
