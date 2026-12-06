//! Native non-top lineup selection. Indices refer to the supplied ordered team,
//! preserving object identity without reusing reassigned match-field IDs.
use crate::{
    draw_forecast::Generator,
    format::Result,
    formation::{self, ScoreOptions, ScoreParameters, TopEvaluation},
    roster::{card_status, Capture, Value},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};
pub type Matrix = [Vec<f32>; 4];
#[derive(Clone, Deserialize)]
struct Form {
    top: bool,
    roles: Vec<usize>,
}
#[derive(Deserialize)]
struct Data {
    forms: BTreeMap<String, Vec<Form>>,
    position_limits: [Option<BTreeMap<String, f32>>; 4],
    minimum_roles: [usize; 4],
    roles: Vec<String>,
}
fn data() -> &'static Data {
    static DATA: OnceLock<Data> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/formation_selection.json")).unwrap()
    })
}
#[derive(Clone, Copy)]
pub struct Quota<'a> {
    pub minimum: f32,
    pub native: &'a [bool],
}
#[derive(Clone, Debug, Serialize)]
pub struct RankedRoles {
    pub scores: Matrix,
    pub indices: [Vec<usize>; 4],
}
#[derive(Clone, Debug, Serialize)]
pub struct TeamSelection {
    pub players: Vec<usize>,
    pub scores: Vec<[f32; 4]>,
    pub fill: Vec<usize>,
    pub score: f32,
}
#[derive(Deserialize)]
struct TopData {
    forward_limit: usize,
    top_df_width_bonus: f32,
    top_mf_width_bonus: f32,
    top_fw_width_bonus: f32,
}
fn top_data() -> &'static TopData {
    static DATA: OnceLock<TopData> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/formation_top_selection.json")).unwrap()
    })
}
#[derive(Debug, Serialize)]
pub struct TopSelection {
    pub selection: TeamSelection,
    /// Native list entry names are decimal threat-priority indices, including
    /// the truthy string "0". None denotes an unnamed ordinary entry.
    pub priorities: Vec<Option<usize>>,
}
pub struct TopRequest<'a> {
    pub defense_type: &'a str,
    pub flank_attack: &'a [f32; 7],
    /// Ordered (role, candidate index), preserving duplicate native references.
    pub threat_priority: &'a [(usize, usize)],
    pub threshold: Option<f32>,
    pub extra: &'a [usize],
}
/// Native find_top_team. No solution, or a missing required threat player,
/// returns None so repair_match_placement can take its ordinary fallback.
pub fn find_top_team(
    matrix: &Matrix,
    indices: &[Vec<usize>; 4],
    flags: &[f32],
    max_team: Option<usize>,
    quota: Option<Quota<'_>>,
    request: TopRequest<'_>,
) -> Result<Option<TopSelection>> {
    let count = flags.len();
    validate_matrix(matrix, count)?;
    if flags.iter().any(|v| !v.is_finite())
        || request.flank_attack.iter().any(|v| !v.is_finite())
        || request.threshold.is_some_and(|t| !t.is_finite())
        || request.extra.iter().any(|r| *r > 3)
        || request
            .threat_priority
            .iter()
            .any(|(r, id)| *r > 3 || *id >= count)
    {
        return Err("Invalid native top formation inputs".into());
    }
    for row in indices {
        let mut ids = row.clone();
        ids.sort_unstable();
        if ids != (0..count).collect::<Vec<_>>() {
            return Err("Invalid native top role ranking".into());
        }
    }
    let quota = check_quota(quota, count)?;
    let mut limit = flags.iter().filter(|f| **f > 0.).count();
    if let Some(cap) = max_team.filter(|c| *c != 0) {
        limit = limit.min(cap);
    }
    limit = limit.min(11);
    let Some(forms) = data().forms.get(&limit.to_string()) else {
        return Ok(None);
    };
    let mut extra = request.extra.to_vec();
    if !extra.is_empty() {
        limit = (11 + extra.len()).min(count);
        if limit < 11 {
            return Err("Invalid native extra formation size".into());
        }
        extra.resize(limit - 11, 0);
    }
    let flank_sum: f32 = request.flank_attack.iter().sum();
    let mut min_df = 0;
    if matches!(
        request.defense_type,
        "flank_run_df" | "head_play_df" | "far_pass_flank_run_df"
    ) && flank_sum > 1.
    {
        min_df = 5;
    }
    if request.defense_type == "head_play_df" && flank_sum > 0. {
        min_df = 5;
    }
    if request.defense_type == "far_pass_head_play_df" {
        min_df = 5;
    }
    let mut min_mf = 0;
    let mut min_fw = 0;
    let mut masks = vec![None; count];
    for &(role, id) in request.threat_priority {
        if role == 2 {
            min_mf += 1;
            masks[id] = Some(2);
        }
        if role == 3 {
            min_fw += 1;
            masks[id] = Some(3);
        }
    }
    let top_fill =
        min_fw > top_data().forward_limit || min_fw + min_df >= 9 || request.threshold.is_some();
    let c0: Vec<_> = (0..count)
        .map(|id| {
            (0..4)
                .map(|r| matrix[r][id])
                .fold(f32::NEG_INFINITY, f32::max)
                * 0.3_f32
        })
        .collect();
    let mut best_score = -10000_f32;
    let mut best = None;
    for form in forms {
        if form.top && !top_fill {
            continue;
        }
        let mut fill = form.roles.clone();
        fill.extend(&extra);
        if fill.len() != limit {
            return Err("Invalid native top formation fill size".into());
        }
        let mut used = vec![false; count];
        let mut pos = [0; 4];
        let mut native_pos = [0; 4];
        let mut native = 0_f32;
        let mut link = vec![];
        let mut score = 0_f32;
        let mut class_count = [0; 4];
        for (slot, &role) in fill.iter().enumerate() {
            let eligible = |id: usize| {
                !used[id] && matrix[role][id] > 0. && masks[id].is_none_or(|m| m == role)
            };
            let mut selected = None;
            if let Some(q) = quota {
                if native < q.minimum && role != 0 {
                    while native_pos[role] < count {
                        let id = indices[role][native_pos[role]];
                        if eligible(id) && q.native[id] {
                            selected = Some(id);
                            native += 1.;
                            break;
                        }
                        native_pos[role] += 1;
                    }
                }
            }
            if selected.is_none() {
                while pos[role] < count {
                    let id = indices[role][pos[role]];
                    if eligible(id) {
                        selected = Some(id);
                        break;
                    }
                    pos[role] += 1;
                }
            }
            let Some(id) = selected else {
                break;
            };
            used[id] = true;
            link.push(id);
            let mut s = matrix[role][id];
            if quota.is_some_and(|q| q.native[id]) {
                s *= 2.;
            }
            score += s;
            if s < c0[id] {
                score -= c0[id] * 3.;
            }
            if slot < 11 {
                class_count[role] += 1;
            }
        }
        if link.len() != limit {
            continue;
        }
        if class_count[1] >= min_df {
            score += top_data().top_df_width_bonus;
        }
        if !request.threat_priority.is_empty() {
            if class_count[2] >= min_mf {
                score += top_data().top_mf_width_bonus;
            }
            if class_count[3] >= min_fw {
                score += top_data().top_fw_width_bonus;
            }
        }
        if score > best_score {
            best_score = score;
            best = Some(TeamSelection {
                scores: link
                    .iter()
                    .map(|id| std::array::from_fn(|r| matrix[r][*id]))
                    .collect(),
                players: link,
                fill,
                score,
            });
        }
    }
    let Some(selection) = best else {
        return Ok(None);
    };
    let mut priorities = vec![None; selection.players.len()];
    for (index, &(_, id)) in request.threat_priority.iter().enumerate() {
        let Some(slot) = selection.players.iter().position(|p| *p == id) else {
            return Ok(None);
        };
        priorities[slot] = Some(index);
    }
    Ok(Some(TopSelection {
        selection,
        priorities,
    }))
}

pub fn create_fix_list(roster: &Capture) -> Result<Vec<usize>> {
    let mut ids = vec![];
    for (id, player) in roster.players.iter().enumerate() {
        if player.placement()?[1] < 0.
            || player.member("trauma").is_some_and(Value::truthy)
            || card_status(player, roster.match_id.as_deref().unwrap_or(""))?.banned
        {
            continue;
        }
        ids.push(id);
    }
    Ok(ids)
}
fn zone(class: &str) -> Result<Option<(&'static str, &'static str)>> {
    Ok(match class {
        "gk" | "df" | "mf" | "fw" => None,
        "cd" => Some(("df", "cx")),
        "rd" => Some(("df", "rx")),
        "ld" => Some(("df", "lx")),
        "sw" => Some(("df", "sw")),
        "cm" => Some(("mf", "cx")),
        "rm" => Some(("mf", "rx")),
        "lm" => Some(("mf", "lx")),
        "dm" => Some(("mf", "dm")),
        "am" => Some(("mf", "am")),
        "cf" => Some(("fw", "cx")),
        "rf" => Some(("fw", "rx")),
        "lf" => Some(("fw", "lx")),
        _ => return Err("Unknown native specialist zone".into()),
    })
}
fn validate_matrix(matrix: &Matrix, count: usize) -> Result<()> {
    if matrix
        .iter()
        .any(|row| row.len() != count || row.iter().any(|v| !v.is_finite()))
    {
        return Err("Invalid native formation score matrix".into());
    }
    Ok(())
}
fn descending(scores: &[f32]) -> Vec<usize> {
    let mut ids: Vec<_> = (0..scores.len()).collect();
    ids.sort_by(|a, b| scores[*b].partial_cmp(&scores[*a]).unwrap());
    ids
}
/// sort_class_index applies zone penalties in ORIGINAL score rank order, then
/// ranks again. Threat priority affects sorting only, not the returned scores.
pub fn sort_class_index(
    team: &[&Value],
    matrix: &Matrix,
    priority: &[(usize, usize)],
) -> Result<RankedRoles> {
    validate_matrix(matrix, team.len())?;
    if priority
        .iter()
        .any(|(role, id)| *role > 3 || *id >= team.len())
    {
        return Err("Invalid native threat priority".into());
    }
    let mut scores = matrix.clone();
    let mut indices = std::array::from_fn(|_| vec![]);
    indices[0] = descending(&scores[0]);
    for role in 1..4 {
        let mut limits = data().position_limits[role].clone().unwrap_or_default();
        for id in descending(&scores[role]) {
            let mut factor = 1_f32;
            if let Some(class) = team[id].selected_class()? {
                if let Some((base, zone)) = zone(&class)? {
                    if let Some(remaining) = limits.get_mut(zone) {
                        if *remaining > 0. {
                            *remaining -= 1.;
                        } else {
                            factor = if base == ["gk", "df", "mf", "fw"][role] {
                                0.5
                            } else {
                                0.75
                            };
                        }
                    }
                }
            }
            scores[role][id] *= factor;
        }
        let mut keys = scores[role].clone();
        for &(priority_role, id) in priority {
            if priority_role == role {
                keys[id] += 1000.;
            }
        }
        indices[role] = descending(&keys);
    }
    Ok(RankedRoles { scores, indices })
}
pub fn placement_role(p: [f32; 2]) -> Result<usize> {
    if p.iter().any(|v| !v.is_finite() || v.fract() != 0.)
        || !(0. ..=6.).contains(&p[0])
        || !(0. ..=11.).contains(&p[1])
    {
        return Err("Invalid native formation position".into());
    }
    let row = &data().roles[11 - p[1] as usize];
    let start = p[0] as usize * 3;
    match &row[start..start + 2] {
        "gk" => Ok(0),
        "df" => Ok(1),
        "mf" => Ok(2),
        "fw" => Ok(3),
        _ => Err("Invalid native formation role tile".into()),
    }
}
fn check_quota(quota: Option<Quota<'_>>, count: usize) -> Result<Option<Quota<'_>>> {
    if quota.is_some_and(|q| !q.minimum.is_finite() || q.minimum < 0. || q.native.len() != count) {
        return Err("Invalid native formation nationality quota".into());
    }
    Ok(quota.filter(|q| q.minimum != 0.))
}
/// current_team_score re-evaluates everyone, INCLUDING bench entries, before
/// filtering placements. Trial draws must not be reused from the first pass.
pub fn current_team_score(
    team: &[&Value],
    parameters: &ScoreParameters,
    top: &[Option<TopEvaluation>],
    quota: Option<Quota<'_>>,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<TeamSelection> {
    let quota = check_quota(quota, team.len())?;
    if parameters.use_top && top.len() != team.len() {
        return Err("Missing native current-team top evaluations".into());
    }
    let mut next = rng.clone();
    let mut consumed = vec![];
    let mut all = vec![];
    for (id, player) in team.iter().enumerate() {
        all.push(
            formation::evaluate(
                player,
                parameters,
                ScoreOptions {
                    repair: true,
                    ban: false,
                    junior_preset: false,
                },
                top.get(id).copied().flatten(),
                &mut next,
                &mut consumed,
            )?
            .score,
        );
    }
    let mut result = TeamSelection {
        players: vec![],
        scores: vec![],
        fill: vec![],
        score: 0.,
    };
    for (id, player) in team.iter().enumerate() {
        let p = player.placement()?;
        if p[1] < 0. {
            continue;
        }
        let role = placement_role(p)?;
        let c0 = all[id].into_iter().fold(f32::NEG_INFINITY, f32::max) * 0.3_f32;
        let mut score = all[id][role];
        if quota.is_some_and(|q| q.native[id]) {
            score *= 2.;
        }
        result.score += score;
        if score < c0 {
            result.score -= c0 * 3.;
        }
        result.players.push(id);
        result.scores.push(all[id]);
        result.fill.push(role);
    }
    if !result.score.is_finite() {
        return Err("Invalid native current-team score".into());
    }
    *rng = next;
    raw.extend(consumed);
    Ok(result)
}
fn expand_form_num(counts: [usize; 4]) -> Vec<Form> {
    let mut partial = vec![(vec![], counts)];
    let mut finished = vec![];
    for _ in 0..4 {
        let mut next = vec![];
        for (prefix, remaining) in partial {
            for role in 0..4 {
                if remaining[role] == 0 {
                    continue;
                }
                let mut fill = prefix.clone();
                let mut rest = remaining;
                let take = if role == 0 { 1 } else { remaining[role] };
                fill.extend(std::iter::repeat_n(role, take));
                rest[role] -= take;
                if rest.iter().sum::<usize>() == 0 {
                    finished.push(Form {
                        top: false,
                        roles: fill,
                    });
                } else {
                    next.push((fill, rest));
                }
            }
        }
        partial = next;
        if partial.is_empty() {
            break;
        }
    }
    finished
}
fn pick(
    index: &[usize],
    scores: &[f32],
    used: &[bool],
    cursor: &mut usize,
    native: Option<&[bool]>,
) -> Option<usize> {
    while *cursor < index.len() {
        let id = index[*cursor];
        if !used[id] && scores[id] > 0. && native.is_none_or(|n| n[id]) {
            return Some(id);
        }
        *cursor += 1;
    }
    None
}
/// find_team's ordinary (non-top) search, including native-domestic preference
/// and the literal sticky comparison. Formation order breaks equal-score ties.
pub fn find_team(
    matrix: &Matrix,
    indices: &[Vec<usize>; 4],
    flags: &[f32],
    max_team: Option<usize>,
    quota: Option<Quota<'_>>,
    current: Option<&TeamSelection>,
) -> Result<TeamSelection> {
    let count = flags.len();
    validate_matrix(matrix, count)?;
    if flags.iter().any(|v| !v.is_finite()) {
        return Err("Invalid native formation flags".into());
    }
    for row in indices {
        let mut ids = row.clone();
        ids.sort_unstable();
        if ids != (0..count).collect::<Vec<_>>() {
            return Err("Invalid native role ranking".into());
        }
    }
    let quota = check_quota(quota, count)?;
    let mut limit = flags.iter().filter(|f| **f > 0.).count();
    if let Some(cap) = max_team.filter(|cap| *cap != 0) {
        limit = limit.min(cap);
    }
    limit = limit.min(11);
    let role_counts: [usize; 4] =
        std::array::from_fn(|role| matrix[role].iter().filter(|v| **v > 0.).count());
    let fit = (0..4).all(|role| role_counts[role] >= data().minimum_roles[role]);
    let forms = if fit {
        data()
            .forms
            .get(&limit.to_string())
            .cloned()
            .ok_or("Missing native formation size")?
    } else {
        let mut forms = vec![];
        for df in role_counts[1].min(data().minimum_roles[1])..=role_counts[1] {
            for mf in role_counts[2].min(data().minimum_roles[2])..=role_counts[2] {
                for fw in role_counts[3].min(data().minimum_roles[3])..=role_counts[3] {
                    if 1 + df + mf + fw == count {
                        forms.extend(expand_form_num([1, df, mf, fw]));
                    }
                }
            }
        }
        forms
    };
    let c0: Vec<_> = (0..count)
        .map(|id| {
            (0..4)
                .map(|role| matrix[role][id])
                .fold(f32::NEG_INFINITY, f32::max)
                * 0.3_f32
        })
        .collect();
    let mut best_score = -10000_f32;
    let mut best = None;
    for form in forms {
        if form.top {
            continue;
        }
        if form.roles.len() != limit || form.roles.iter().any(|r| *r > 3) {
            return Err("Invalid native formation fill size".into());
        }
        let mut used = vec![false; count];
        let mut pos = [0; 4];
        let mut native_pos = [0; 4];
        let mut native = 0_f32;
        let mut link = vec![];
        let mut total = 0_f32;
        for &role in &form.roles {
            let mut selected = None;
            if let Some(q) = quota {
                if native < q.minimum && role != 0 {
                    selected = pick(
                        &indices[role],
                        &matrix[role],
                        &used,
                        &mut native_pos[role],
                        Some(q.native),
                    );
                    if selected.is_some() {
                        native += 1.;
                    }
                }
            }
            if selected.is_none() {
                selected = pick(&indices[role], &matrix[role], &used, &mut pos[role], None);
            }
            let Some(id) = selected else { break };
            used[id] = true;
            link.push(id);
            let mut score = matrix[role][id];
            if quota.is_some_and(|q| q.native[id]) {
                score *= 2.;
            }
            total += score;
            if score < c0[id] {
                total -= c0[id] * 3.;
            }
        }
        if link.len() == limit && total > best_score {
            best_score = total;
            best = Some(TeamSelection {
                scores: link
                    .iter()
                    .map(|id| std::array::from_fn(|role| matrix[role][*id]))
                    .collect(),
                players: link,
                fill: form.roles,
                score: total,
            });
        }
    }
    let best = best.ok_or("No complete native formation could be selected")?;
    if let Some(current) = current {
        if current.players.len() != current.fill.len()
            || current.scores.len() != current.fill.len()
            || !current.score.is_finite()
        {
            return Err("Invalid native retained formation".into());
        }
        if current.score < best.score * 1.5 || (current.score * 1.5) > best.score {
            let mut retained = current.clone();
            if !retained.fill.contains(&0) {
                if let Some(slot) = best.fill.iter().position(|role| *role == 0) {
                    if let Some(target) = retained
                        .players
                        .iter()
                        .position(|id| *id == best.players[slot])
                    {
                        retained.fill[target] = 0;
                    }
                }
            }
            return Ok(retained);
        }
    }
    Ok(best)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn object(fields: Vec<(&str, Value)>) -> Value {
        Value::Object(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }
    fn player(selected: Option<&str>, position: [f32; 2]) -> Value {
        let mut fields = vec![
            ("class", Value::Number(1.)),
            ("class_star", Value::Number(1.)),
            ("age", Value::Number(30.)),
            ("energy", Value::Number(100.)),
            ("param", Value::Vector(vec![100.; 4])),
            ("placement", Value::Vector(position.to_vec())),
            ("skill", object(vec![("", Value::Null), ("", Value::Null)])),
        ];
        if let Some(class) = selected {
            fields.push(("class2", object(vec![("a", Value::Text(class.into()))])));
        }
        object(fields)
    }
    fn set(player: &mut Value, key: &str, value: Value) {
        let Value::Object(fields) = player else {
            panic!()
        };
        if let Some((_, old)) = fields.iter_mut().find(|(k, _)| k == key) {
            *old = value;
        } else {
            fields.push((key.into(), value));
        }
    }
    fn rng() -> Generator {
        Generator {
            seed: 1,
            index: 0,
            cursor: 0,
            words: vec![0; 624],
        }
    }
    #[test]
    fn fix_list_keeps_campaign_order_and_pending_incoming_players() {
        let mut roster = crate::roster::tests::contact_fixture();
        roster.players[1] = player(None, [3., 0.]);
        set(
            &mut roster.players[1],
            "replace",
            Value::Text("add_pending".into()),
        );
        roster.players.push(player(None, [0., -1.]));
        let mut injured = player(None, [2., 2.]);
        set(&mut injured, "trauma", Value::Number(1.));
        roster.players.push(injured);
        let mut banned = player(None, [4., 2.]);
        set(
            &mut banned,
            "card",
            object(vec![("card2", Value::Vector(vec![5., 0., 0., 0.]))]),
        );
        roster.players.push(banned);
        assert_eq!(create_fix_list(&roster).unwrap(), vec![0, 1]);
        assert_eq!(
            roster.gather_order().unwrap(),
            vec![1, 0],
            "reload ordering differs from repair scoring ordering"
        );
    }
    #[test]
    fn zone_limits_penalize_later_specialists_before_priority_sort_without_inflating_scores() {
        let players: Vec<_> = (0..5).map(|_| player(Some("cd"), [3., 2.])).collect();
        let team: Vec<_> = players.iter().collect();
        let matrix = [
            vec![5.; 5],
            vec![10., 9., 8., 7., 6.],
            vec![5.; 5],
            vec![5.; 5],
        ];
        let ranked = sort_class_index(&team, &matrix, &[(1, 4)]).unwrap();
        assert_eq!(ranked.scores[1], vec![10., 9., 8., 3.5, 3.]);
        assert_eq!(ranked.indices[1], vec![4, 0, 1, 2, 3]);
        assert_eq!(
            ranked.scores[2],
            vec![5., 5., 3.75, 3.75, 3.75],
            "cross-base overcrowding uses75%, not50%"
        );
        assert_eq!(ranked.indices[0], vec![0, 1, 2, 3, 4]);
        assert_eq!(matrix[1], vec![10., 9., 8., 7., 6.]);
    }
    #[test]
    fn current_team_rescores_trial_bench_before_placement_filter_and_disables_fatigue_ban() {
        let mut players = vec![player(None, [3., 0.]), player(None, [0., -1.])];
        for (i, p) in players.iter_mut().enumerate() {
            set(p, "energy", Value::Number(40.));
            set(p, "trial", Value::Number((i + 1) as f64));
        }
        let team: Vec<_> = players.iter().collect();
        let params = ScoreParameters::default();
        let mut generator = rng();
        let mut raw = vec![];
        let first = formation::evaluate(
            team[0],
            &params,
            ScoreOptions {
                ban: true,
                repair: true,
                junior_preset: false,
            },
            None,
            &mut generator,
            &mut raw,
        )
        .unwrap();
        formation::evaluate(
            team[1],
            &params,
            ScoreOptions {
                ban: true,
                repair: true,
                junior_preset: false,
            },
            None,
            &mut generator,
            &mut raw,
        )
        .unwrap();
        let current =
            current_team_score(&team, &params, &[], None, &mut generator, &mut raw).unwrap();
        assert_eq!(generator.index, 4);
        assert_eq!(raw.len(), 4);
        assert_eq!(current.players, vec![0]);
        assert_eq!(current.fill, vec![0]);
        assert!(current.scores[0][0] > first.score[0] * 1.5);
    }
    #[test]
    fn placement_roles_use_native_mirrored_field_table_and_reject_goal_line_markers() {
        assert_eq!(placement_role([3., 0.]).unwrap(), 0);
        assert_eq!(placement_role([0., 3.]).unwrap(), 1);
        assert_eq!(placement_role([3., 3.]).unwrap(), 2);
        assert_eq!(placement_role([3., 8.]).unwrap(), 3);
        assert!(placement_role([3., 11.]).is_err());
        assert!(placement_role([0., 0.]).is_err());
    }
    #[test]
    fn current_team_domestic_multiplier_precedes_bad_role_penalty_threshold() {
        let mut p = player(None, [3., 8.]);
        set(&mut p, "param", Value::Vector(vec![70., 100., 100., 100.]));
        let team = [&p];
        let params = ScoreParameters::default();
        let plain = current_team_score(&team, &params, &[], None, &mut rng(), &mut vec![]).unwrap();
        assert!(plain.score < -1.6);
        let native = [true];
        let domestic = current_team_score(
            &team,
            &params,
            &[],
            Some(Quota {
                minimum: 1.,
                native: &native,
            }),
            &mut rng(),
            &mut vec![],
        )
        .unwrap();
        assert_eq!(
            domestic.score, 0.7,
            "doubling avoids the bad-role penalty; the threshold is not doubled"
        );
    }
    #[test]
    fn ordinary_lineup_uses_first_equal_score_formation_and_never_reuses_player() {
        let matrix = std::array::from_fn(|role| {
            (0..4)
                .map(|id| if role == id { 100. } else { 1. })
                .collect::<Vec<_>>()
        });
        let indices = std::array::from_fn(|role| descending(&matrix[role]));
        let result = find_team(&matrix, &indices, &[1.; 4], None, None, None).unwrap();
        assert_eq!(result.players, vec![0, 1, 2, 3]);
        assert_eq!(result.fill, vec![0, 1, 2, 3]);
        assert_eq!(result.score, 400.);
    }
    #[test]
    fn fallback_expander_matches_native_initialized_formation_order() {
        let actual = expand_form_num([1, 1, 1, 1]);
        let expected = &data().forms["4"];
        assert_eq!(
            actual.iter().map(|f| &f.roles).collect::<Vec<_>>(),
            expected.iter().map(|f| &f.roles).collect::<Vec<_>>()
        );
        let actual = expand_form_num([1, 1, 1, 2]);
        let expected = &data().forms["5"][..24];
        assert_eq!(
            actual.iter().map(|f| &f.roles).collect::<Vec<_>>(),
            expected.iter().map(|f| &f.roles).collect::<Vec<_>>()
        );
    }
    #[test]
    fn unavailable_domestic_players_do_not_invent_or_reject_an_otherwise_complete_lineup() {
        let matrix = std::array::from_fn(|role| {
            (0..4)
                .map(|id| if role == id { 100. } else { 1. })
                .collect::<Vec<_>>()
        });
        let indices = std::array::from_fn(|role| descending(&matrix[role]));
        let native = [false; 4];
        let result = find_team(
            &matrix,
            &indices,
            &[1.; 4],
            None,
            Some(Quota {
                minimum: 6.,
                native: &native,
            }),
            None,
        )
        .unwrap();
        assert_eq!(result.players, vec![0, 1, 2, 3]);
        assert_eq!(result.score, 400.);
    }
    #[test]
    fn domestic_goalkeeper_does_not_satisfy_forced_outfield_native_counter() {
        let matrix = [
            vec![100., 10., 1., 1., 1.],
            vec![1., 10., 100., 1., 1.],
            vec![1., 10., 1., 100., 1.],
            vec![1., 10., 1., 1., 100.],
        ];
        let indices = std::array::from_fn(|role| descending(&matrix[role]));
        let plain = find_team(&matrix, &indices, &[1.; 5], Some(4), None, None).unwrap();
        assert_eq!(plain.players, vec![0, 2, 3, 4]);
        let native = [true, true, false, false, false];
        let limited = find_team(
            &matrix,
            &indices,
            &[1.; 5],
            Some(4),
            Some(Quota {
                minimum: 1.,
                native: &native,
            }),
            None,
        )
        .unwrap();
        assert_eq!(limited.players, vec![0, 1, 3, 4]);
        assert_eq!(limited.score, 420.);
    }
    #[test]
    fn fallback_formation_uses_positive_role_counts_when_native_minimum_cannot_fit() {
        let mut matrix = [vec![1.; 8], vec![0.; 8], vec![10.; 8], vec![10.; 8]];
        matrix[0][0] = 100.;
        matrix[1][1] = 100.;
        let indices = std::array::from_fn(|role| descending(&matrix[role]));
        let result = find_team(&matrix, &indices, &[1.; 8], None, None, None).unwrap();
        assert_eq!(result.players.len(), 8);
        assert_eq!(result.fill.iter().filter(|role| **role == 1).count(), 1);
        let mut selected = result.players;
        selected.sort_unstable();
        assert_eq!(selected, (0..8).collect::<Vec<_>>());
    }
    #[test]
    fn sticky_keeps_literal_native_or_comparison_and_only_merges_missing_goalkeeper_role() {
        let matrix = std::array::from_fn(|role| {
            (0..4)
                .map(|id| if role == id { 100. } else { 1. })
                .collect::<Vec<_>>()
        });
        let indices = std::array::from_fn(|role| descending(&matrix[role]));
        let current = TeamSelection {
            players: vec![0, 1, 2, 3],
            scores: vec![[1.; 4]; 4],
            fill: vec![1, 1, 2, 3],
            score: 0.1,
        };
        let retained = find_team(&matrix, &indices, &[1.; 4], None, None, Some(&current)).unwrap();
        assert_eq!(retained.score, 0.1);
        assert_eq!(retained.fill, vec![0, 1, 2, 3]);
        assert_eq!(retained.scores, current.scores);
        assert_eq!(current.fill, vec![1, 1, 2, 3]);
    }
    fn top_request<'a>(
        kind: &'a str,
        flanks: &'a [f32; 7],
        priority: &'a [(usize, usize)],
        threshold: Option<f32>,
        extra: &'a [usize],
    ) -> TopRequest<'a> {
        TopRequest {
            defense_type: kind,
            flank_attack: flanks,
            threat_priority: priority,
            threshold,
            extra,
        }
    }
    #[test]
    fn top_width_bonus_and_first_equal_form_follow_native_order() {
        let matrix = std::array::from_fn(|_| vec![1.; 11]);
        let indices = std::array::from_fn(|_| (0..11).collect());
        let r = find_top_team(
            &matrix,
            &indices,
            &[1.; 11],
            None,
            None,
            top_request("", &[0.; 7], &[], None, &[]),
        )
        .unwrap()
        .unwrap();
        assert_eq!(r.selection.score, 26.);
        assert_eq!(
            r.selection.fill,
            data().forms["11"].iter().find(|f| !f.top).unwrap().roles
        );
        assert_eq!(r.selection.players, (0..11).collect::<Vec<_>>());
        assert!(r.priorities.iter().all(Option::is_none));
        let r = find_top_team(
            &matrix,
            &indices,
            &[1.; 11],
            None,
            None,
            top_request("", &[0.; 7], &[], Some(0.), &[]),
        )
        .unwrap()
        .unwrap();
        assert_eq!(r.selection.fill, data().forms["11"][0].roles);
    }
    #[test]
    fn four_required_forwards_enable_top_forms_and_zero_priority_is_retained() {
        let matrix = std::array::from_fn(|_| vec![1.; 11]);
        let indices = std::array::from_fn(|_| (0..11).collect());
        let priority = [(3, 0), (3, 1), (3, 2), (3, 3)];
        let r = find_top_team(
            &matrix,
            &indices,
            &[1.; 11],
            None,
            None,
            top_request("", &[0.; 7], &priority, None, &[]),
        )
        .unwrap()
        .unwrap();
        assert_eq!(r.selection.fill.iter().filter(|r| **r == 3).count(), 4);
        assert_eq!(r.selection.score, 56.);
        for (index, &(_, id)) in priority.iter().enumerate() {
            let slot = r.selection.players.iter().position(|p| *p == id).unwrap();
            assert_eq!(r.selection.fill[slot], 3);
            assert_eq!(r.priorities[slot], Some(index));
        }
    }
    #[test]
    fn defender_width_responds_to_flank_and_head_play_threats() {
        let matrix = std::array::from_fn(|_| vec![1.; 11]);
        let indices = std::array::from_fn(|_| (0..11).collect());
        for (kind, flanks) in [
            ("flank_run_df", [0., 1., 0., 0., 0., 1., 0.]),
            ("head_play_df", [0., 1., 0., 0., 0., 0., 0.]),
            ("far_pass_head_play_df", [0.; 7]),
        ] {
            let r = find_top_team(
                &matrix,
                &indices,
                &[1.; 11],
                None,
                None,
                top_request(kind, &flanks, &[], None, &[]),
            )
            .unwrap()
            .unwrap();
            assert!(r.selection.fill.iter().filter(|r| **r == 1).count() >= 5);
            assert_eq!(r.selection.score, 26.);
        }
    }
    #[test]
    fn required_threat_player_missing_from_best_team_returns_none() {
        let mut matrix = std::array::from_fn(|_| vec![1.; 12]);
        for row in &mut matrix {
            row[11] = 0.;
        }
        let indices = std::array::from_fn(|_| (0..12).collect());
        assert!(find_top_team(
            &matrix,
            &indices,
            &[1.; 12],
            None,
            None,
            top_request("", &[0.; 7], &[(2, 11)], None, &[])
        )
        .unwrap()
        .is_none());
    }
    #[test]
    fn top_quota_does_not_count_native_goalkeeper_towards_forced_outfield_search() {
        let matrix = std::array::from_fn(|_| vec![1.; 4]);
        let indices = std::array::from_fn(|_| vec![0, 2, 1, 3]);
        let r = find_top_team(
            &matrix,
            &indices,
            &[1.; 4],
            None,
            Some(Quota {
                minimum: 1.,
                native: &[true, true, false, false],
            }),
            top_request("", &[0.; 7], &[], None, &[]),
        )
        .unwrap()
        .unwrap();
        assert_eq!(r.selection.players, vec![0, 1, 2, 3]);
        assert_eq!(r.selection.score, 21.);
    }
    #[test]
    fn top_extra_roles_expand_selection_and_keep_first_eleven_width_count() {
        let matrix = std::array::from_fn(|_| vec![1.; 13]);
        let indices = std::array::from_fn(|_| (0..13).collect());
        let r = find_top_team(
            &matrix,
            &indices,
            &[1.; 13],
            None,
            None,
            top_request("", &[0.; 7], &[], None, &[2, 3, 1]),
        )
        .unwrap()
        .unwrap();
        assert_eq!(r.selection.players.len(), 13);
        assert_eq!(&r.selection.fill[11..], &[2, 3]);
        assert_eq!(r.selection.score, 28.);
    }
}
