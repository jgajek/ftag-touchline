//! Native test_threat_partial: opponent coverage and all 13 opening scores.
use crate::{
    format::Result,
    formation_analysis::{self, Skills},
    roster::{card_status, Value},
};
use crate::{
    formation_participants::{self, Kind, Participant},
    formation_top::{self, ThreatTile},
};
use serde::Serialize;

#[derive(Debug, Default, Serialize)]
pub struct Selected {
    pub scores: Vec<(String, f32)>,
    pub priority: Vec<Participant>,
    pub formation: Vec<ThreatTile>,
}
fn rank(scores: &mut Vec<(String, f32)>) {
    let mut keyed: Vec<_> = scores
        .drain(..)
        .enumerate()
        .map(|(i, row)| {
            let key = row.1 - (i as f32 * 0.1_f32);
            (key, row)
        })
        .collect();
    keyed.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    scores.extend(keyed.into_iter().map(|(_, row)| row));
}
fn compatibility(name: &str) -> usize {
    match name {
        "far_pass" => 0,
        "cannon_kick_l" => 3,
        "cannon_kick_r" => 4,
        _ => {
            if name.ends_with("_l") {
                1
            } else {
                2
            }
        }
    }
}
fn drop_leading_compatible(ranked: &mut [(String, f32)]) {
    let mask = compatibility(&ranked[0].0);
    for (name, value) in ranked.iter_mut().skip(1) {
        if compatibility(name) != mask {
            break;
        }
        *value = -1.;
    }
}
fn participants(
    team: &[Value],
    eligible: &[usize],
    name: &str,
    gk: &Skills,
    skip_midfielder: bool,
) -> Result<Vec<Participant>> {
    let right = name.ends_with("_r");
    let kind = match name {
        "far_pass" => Kind::FarPass,
        "flank_run_l" | "flank_run_r" => Kind::Flank { right },
        "head_play_l" | "head_play_r" | "head_play_super_l" | "head_play_super_r" => Kind::Head {
            right,
            skip_midfielder,
        },
        "head_play_ext_l" | "head_play_ext_r" => Kind::HeadExtended,
        "cannon_kick_l" | "cannon_kick_r" => Kind::Cannon { right },
        "kick_forward_l" | "kick_forward_r" => Kind::KickForward { right },
        _ => return Err("Unknown native threat selector".into()),
    };
    let subset: Vec<_> = eligible.iter().map(|id| team[*id].clone()).collect();
    let mut result = formation_participants::select(&subset, kind, gk)?;
    for p in &mut result {
        p.player = eligible[p.player];
    }
    Ok(result)
}
pub fn insert_formation(
    name: &str,
    roles: &[usize],
    skip_midfielder: bool,
    begin: usize,
    formation: &mut Vec<ThreatTile>,
) -> Result<()> {
    let mask = formation_top::threat_mask(name).ok_or("Missing native threat formation mask")?;
    for point in mask {
        if skip_midfielder && point.label == "2" {
            continue;
        }
        let order = point
            .label
            .parse::<usize>()
            .map_err(|_| "Invalid native threat mask order")?
            .checked_sub(1)
            .ok_or("Invalid native threat mask order")?;
        // Native valueName(out-of-range) is empty, which selects mf.
        let role = if roles.get(order) == Some(&3) { 3 } else { 2 };
        if let Some(old) = formation.iter_mut().find(|p| p.tile == point.tile) {
            old.priorities.push(order + begin);
            old.roles.push(role);
        } else {
            formation.push(ThreatTile {
                tile: point.tile,
                priorities: vec![order + begin],
                roles: vec![role],
            });
        }
    }
    Ok(())
}
/// Native test_threat_type: choose first opening, recompute without its players,
/// preserve its original score, then consider the second entry after compatibility
/// handling. It does not search alternatives when a selector returns no players.
pub fn select(team: &[Value], opponent: &[Value], match_id: &str) -> Result<Selected> {
    let first = partial(team, opponent, &[], match_id)?;
    let mut ranked = first.scores;
    rank(&mut ranked);
    let mut result = Selected::default();
    if ranked[0].1 == 0. {
        return Ok(result);
    }
    let first_name = ranked[0].0.clone();
    let first_score = ranked[0].1;
    let plist = participants(team, &first.eligible, &first_name, &first.goalkeeper, false)?;
    if !plist.is_empty() {
        result.scores.push((first_name.clone(), first_score));
        insert_formation(
            &first_name,
            &plist.iter().map(|p| p.role).collect::<Vec<_>>(),
            false,
            0,
            &mut result.formation,
        )?;
        result.priority = plist;
    }
    let reserved: Vec<_> = result.priority.iter().map(|p| p.player).collect();
    let second = partial(team, opponent, &reserved, match_id)?;
    let mut ranked = second.scores;
    ranked
        .iter_mut()
        .find(|(name, _)| name == &first_name)
        .unwrap()
        .1 = first_score;
    rank(&mut ranked);
    drop_leading_compatible(&mut ranked);
    rank(&mut ranked);
    let skip_midfielder = matches!(first_name.as_str(), "head_play_l" | "head_play_r");
    if ranked[1].1 != 0. {
        let name = &ranked[1].0;
        let plist = participants(
            team,
            &second.eligible,
            name,
            &first.goalkeeper,
            skip_midfielder,
        )?;
        if !plist.is_empty() {
            result.scores.push((name.clone(), ranked[1].1));
            insert_formation(
                name,
                &plist.iter().map(|p| p.role).collect::<Vec<_>>(),
                skip_midfielder,
                result.priority.len(),
                &mut result.formation,
            )?;
            result.priority.extend(plist);
        }
    }
    insert_formation(
        "extra",
        &[2, 2, 3, 2],
        false,
        result.priority.len(),
        &mut result.formation,
    )?;
    result.formation.sort_by_key(|point| point.priorities[0]);
    Ok(result)
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct Cell {
    pub class: Option<String>,
    pub skills: Skills,
    pub occupied: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct Coverage {
    pub cells: [[Cell; 7]; 12],
    pub depth_one: bool,
}
impl Coverage {
    fn occupied(&self, x: usize, y: usize) -> bool {
        self.cells[x][y].occupied
    }
    fn n(&self, x: usize, y: usize) -> f32 {
        if self.occupied(x, y) {
            1.
        } else {
            0.
        }
    }
    fn is(&self, x: usize, y: usize, class: &str) -> bool {
        self.cells[x][y].class.as_deref() == Some(class)
    }
    fn head(&self, x: usize, y: usize) -> f32 {
        self.cells[x][y].skills.get("skill_head_play")
    }
}
pub fn coverage(opponent: &[Value]) -> Result<Coverage> {
    let mut result = Coverage {
        cells: std::array::from_fn(|_| std::array::from_fn(|_| Cell::default())),
        depth_one: false,
    };
    for player in opponent {
        let p = player.placement()?;
        if p[1] < 0. {
            continue;
        }
        if p.iter().any(|v| v.fract() != 0.)
            || !(0. ..=6.).contains(&p[0])
            || !(0. ..=11.).contains(&p[1])
        {
            return Err("Invalid native threat coverage coordinates".into());
        }
        let x = p[1] as usize;
        let y = 6 - p[0] as usize;
        result.cells[x][y] = Cell {
            class: Some(formation_analysis::class_name(player)?),
            skills: formation_analysis::skills(player, true)?,
            occupied: true,
        };
        if x == 1 {
            result.depth_one = true;
        }
    }
    Ok(result)
}
pub const NAMES: [&str; 13] = [
    "far_pass",
    "flank_run_l",
    "flank_run_r",
    "head_play_l",
    "head_play_r",
    "head_play_ext_l",
    "head_play_ext_r",
    "head_play_super_l",
    "head_play_super_r",
    "cannon_kick_l",
    "cannon_kick_r",
    "kick_forward_l",
    "kick_forward_r",
];
#[derive(Debug, Serialize)]
pub struct Partial {
    pub scores: Vec<(String, f32)>,
    /// Original supplied-team indices in native eligibility order, including
    /// bench players when the supplied list contains them.
    pub eligible: Vec<usize>,
    pub goalkeeper: Skills,
    pub coverage: Coverage,
}
pub fn partial(
    team: &[Value],
    opponent: &[Value],
    reserve: &[usize],
    match_id: &str,
) -> Result<Partial> {
    let map = coverage(opponent)?;
    let mut central = 0.;
    let mut sweepers = 0.;
    let mut sw = Skills::default();
    for y in 2..=4 {
        if map.cells[1][y].class.is_some() {
            central += 1.;
            if map.is(1, y, "sw") {
                sweepers += 1.;
                sw = map.cells[1][y].skills.clone();
            }
        }
    }
    let gk = map.cells[0][3].skills.clone();
    let out = gk.get("skill_out_gk");
    let mut s = [0_f32; 13];
    let mut cannon_fw = 0_f32;
    let mut far_cm = false;
    let mut head_lm = false;
    let mut head_rm = false;
    let mut head_am = false;
    let mut pass_mf = false;
    let mut pass_fw = false;
    let mut kick_fw = false;
    let mut eligible = vec![];
    for (id, player) in team.iter().enumerate() {
        if reserve.contains(&id)
            || player.member("trauma_recover").is_some_and(Value::truthy)
            || card_status(player, match_id)?.banned
        {
            continue;
        }
        let Some(info) = formation_analysis::player_info(player)? else {
            continue;
        };
        eligible.push(id);
        let class = info.class.as_str();
        let skill = &info.skills;
        if class == "fw" {
            for (attack, defense) in [
                ("skill_cannon_kick", "skill_strong_gk"),
                ("skill_avoid_trick", "skill_reaction"),
            ] {
                if skill.get(attack) != 0. {
                    let mut score = 80.;
                    if skill.get(attack) <= gk.get(defense) {
                        score -= 40.;
                    }
                    cannon_fw = cannon_fw.max(score);
                }
            }
        }
        if matches!(class, "cm" | "rm" | "lm" | "mf") && skill.get("skill_far_pass") >= 2. {
            far_cm = true;
        }
        if class == "lf" && !map.occupied(2, 0) && !map.occupied(1, 0) {
            s[1] = 45.;
        }
        if class == "rf" && !map.occupied(2, 6) && !map.occupied(1, 6) {
            s[2] = 45.;
        }
        if class == "lm" || class == "mf" {
            head_lm = true;
        }
        if class == "rm" || class == "mf" {
            head_rm = true;
        }
        if class == "am" {
            head_am = true;
        }
        if matches!(class, "mf" | "cm" | "rm") && skill.get("skill_pass_forward") != 0. {
            pass_mf = true;
        }
        if matches!(class, "fw" | "cf") && skill.get("skill_cannon_kick") != 0. {
            pass_fw = true;
        }
        if matches!(class, "fw" | "rf" | "lf") && skill.get("skill_kick_forward") != 0. {
            kick_fw = true;
        }
    }
    if cannon_fw != 0.
        && far_cm
        && central < 3.
        && map.depth_one
        && (map.n(2, 2) + map.n(2, 3) + map.n(2, 4)) > 0.
    {
        s[0] = cannon_fw;
    }
    for (side, y, wing, support) in [(0, 2, 1, head_lm), (1, 4, 5, head_rm)] {
        if (head_am || support)
            && central == 1.
            && sweepers == 1.
            && !map.is(2, y, "cd")
            && !map.occupied(2, wing)
        {
            let mut score = 70.;
            score -= 5. * map.head(2, 3);
            score -= 10. * out;
            if !support {
                score -= 40.;
            }
            s[3 + side] = score;
        }
        if (head_am || support)
            && (sweepers == 0.
                || (central > 1.
                    && !map.is(2, y, "cd")
                    && !map.is(1, y, "cd")
                    && (map.n(2, 3) + map.n(1, 3)) < 2.
                    && !map.occupied(2, wing)))
        {
            let mut score = 45.;
            if !map.occupied(1, wing) {
                score += 10.;
            }
            score -= 5. * map.head(2, 3);
            score -= 5. * map.head(1, 3);
            score -= 5. * out;
            s[3 + side] = s[3 + side].max(score);
        }
        let edge = if side == 0 { 0 } else { 6 };
        if head_am
            && sweepers == 1.
            && central == 1.
            && map.is(2, y, "cd")
            && !map.occupied(2, edge)
        {
            let mut score = 50.;
            score -= 5. * sw.get("skill_head_play");
            score -= 5. * map.head(2, y);
            score -= 5. * out;
            score -= 25. * map.n(2, wing);
            s[5 + side] = score;
        }
        if head_am
            && !map.occupied(2, edge)
            && (((map.n(2, 3) + map.n(2, y)) + map.n(1, 3)) + map.n(1, y)) > 0.
        {
            let mut score = 35.;
            score -= 2. * map.head(2, y);
            score -= 2. * map.head(1, y);
            score -= 2. * out;
            s[5 + side] = s[5 + side].max(score);
        }
        // Native uses head_rm for BOTH super branches, and ld in BOTH cannon
        // branches. These asymmetries must not be silently corrected.
        if (head_am || head_rm)
            && (sweepers == 0.
                || (central > 1. && (map.n(2, y) + map.n(1, y)) < 2. && !map.occupied(2, edge)))
        {
            s[7 + side] += 35.;
            if !map.occupied(1, edge) {
                s[7 + side] += 10.;
            }
        }
        if pass_mf && pass_fw && !map.occupied(1, y) && !map.occupied(2, wing) {
            s[9 + side] += 40.;
            if sweepers != 0. {
                s[9 + side] -= 35.;
            }
            if map.is(1, wing, "ld") || map.is(2, edge, "ld") {
                s[9 + side] -= 15.;
            }
        }
        if kick_fw
            && map.occupied(2, edge)
            && !map.occupied(1, edge)
            && (map.is(2, y, "cd") || map.is(1, y, "cd"))
        {
            s[11 + side] = 20.;
        }
    }
    Ok(Partial {
        scores: NAMES
            .iter()
            .zip(s)
            .map(|(id, v)| ((*id).into(), v))
            .collect(),
        eligible,
        goalkeeper: gk,
        coverage: map,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(
        base: f64,
        class: Option<&str>,
        tile: [f32; 2],
        star: f64,
        slots: &[(&str, f64)],
    ) -> Value {
        let mut fields = vec![
            ("class".into(), Value::Number(base)),
            ("class_star".into(), Value::Number(star)),
            ("placement".into(), Value::Vector(tile.to_vec())),
            (
                "skill".into(),
                Value::Object(
                    (0..2)
                        .map(|i| {
                            (
                                "".into(),
                                slots
                                    .get(i)
                                    .map(|(id, level)| {
                                        Value::Object(vec![
                                            ("id".into(), Value::Text((*id).into())),
                                            ("level".into(), Value::Number(*level)),
                                        ])
                                    })
                                    .unwrap_or(Value::Null),
                            )
                        })
                        .collect(),
                ),
            ),
        ];
        if let Some(c) = class {
            fields.push((
                "class2".into(),
                Value::Object(vec![("a".into(), Value::Text(c.into()))]),
            ));
        }
        Value::Object(fields)
    }
    fn score(r: &Partial, name: &str) -> f32 {
        r.scores.iter().find(|(n, _)| n == name).unwrap().1
    }
    fn own(class: &str, skills: &[(&str, f64)]) -> Value {
        let mut player = p(
            if matches!(class, "fw" | "lf" | "rf" | "cf") {
                3.
            } else {
                2.
            },
            Some(class),
            [0., -1.],
            2.,
            skills,
        );
        player.put("param", Value::Vector(vec![1.; 4])).unwrap();
        player.put("energy", Value::Number(100.)).unwrap();
        player
    }
    #[test]
    fn coverage_reflects_rows_preserves_depth_and_overwrites_colliding_cells() {
        let team = [
            p(1., Some("cd"), [1., 2.], 1., &[]),
            p(3., Some("cf"), [1., 2.], 2., &[("skill_head_play", 1.)]),
            p(1., None, [6., 1.], 0., &[]),
            p(3., None, [0., -1.], 2., &[]),
        ];
        let m = coverage(&team).unwrap();
        assert!(m.is(2, 5, "cf"));
        assert_eq!(m.head(2, 5), 2.);
        assert!(m.occupied(1, 0));
        assert!(m.depth_one);
        assert!(!m.occupied(2, 1));
    }
    #[test]
    fn eligibility_includes_bench_but_excludes_reserve_recovery_bans_and_low_tiers() {
        let mut recovery = own("mf", &[]);
        recovery.put("trauma_recover", Value::Number(1.)).unwrap();
        let mut banned = own("mf", &[]);
        banned
            .put(
                "card",
                Value::Object(vec![("card2".into(), Value::Vector(vec![1., 0., 0., 0.]))]),
            )
            .unwrap();
        let team = [
            own("mf", &[]),
            own("mf", &[]),
            recovery,
            banned,
            p(2., None, [0., -1.], 1., &[]),
        ];
        let r = partial(&team, &[], &[1], "amateur").unwrap();
        assert_eq!(r.eligible, vec![0]);
        assert_eq!(
            r.scores.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(),
            NAMES
        );
    }
    #[test]
    fn native_heading_support_asymmetry_and_empty_keeper_discounts_are_preserved() {
        let lm = partial(&[own("lm", &[])], &[], &[], "amateur").unwrap();
        assert_eq!(score(&lm, "head_play_l"), 55.);
        assert_eq!(score(&lm, "head_play_r"), 0.);
        assert_eq!(score(&lm, "head_play_super_l"), 0.);
        let rm = partial(&[own("rm", &[])], &[], &[], "amateur").unwrap();
        assert_eq!(score(&rm, "head_play_super_l"), 45.);
        assert_eq!(score(&rm, "head_play_super_r"), 45.);
        let opp = [
            p(0., None, [3., 0.], 2., &[("skill_out_gk", 2.)]),
            p(1., Some("sw"), [3., 1.], 2., &[]),
        ];
        let mf = partial(&[own("mf", &[])], &opp, &[], "amateur").unwrap();
        assert_eq!(score(&mf, "head_play_l"), 50.);
        assert_eq!(score(&mf, "head_play_r"), 50.);
        let am = partial(&[own("am", &[])], &opp, &[], "amateur").unwrap();
        assert_eq!(score(&am, "head_play_l"), 10.);
    }
    #[test]
    fn far_pass_uses_best_forward_duel_and_requires_defensive_coverage_shape() {
        let own = [
            own(
                "fw",
                &[("skill_cannon_kick", 2.), ("skill_avoid_trick", 3.)],
            ),
            own("cm", &[("skill_far_pass", 2.)]),
        ];
        let mut opp = vec![
            p(
                0.,
                None,
                [3., 0.],
                2.,
                &[("skill_strong_gk", 3.), ("skill_reaction", 2.)],
            ),
            p(1., Some("sw"), [3., 1.], 2., &[]),
            p(1., Some("cd"), [3., 2.], 2., &[]),
        ];
        assert_eq!(
            score(&partial(&own, &opp, &[], "amateur").unwrap(), "far_pass"),
            80.
        );
        opp.extend([
            p(1., None, [4., 1.], 2., &[]),
            p(1., None, [2., 1.], 2., &[]),
        ]);
        assert_eq!(
            score(&partial(&own, &opp, &[], "amateur").unwrap(), "far_pass"),
            0.
        );
    }
    #[test]
    fn cannon_penalties_can_be_negative_and_right_branch_tests_ld_not_rd() {
        let own = [
            own("cm", &[("skill_pass_forward", 1.)]),
            own("fw", &[("skill_cannon_kick", 1.)]),
        ];
        let base = p(1., Some("sw"), [3., 1.], 2., &[]);
        let rd = partial(
            &own,
            &[base.clone(), p(1., Some("rd"), [0., 2.], 2., &[])],
            &[],
            "amateur",
        )
        .unwrap();
        assert_eq!(score(&rd, "cannon_kick_r"), 5.);
        let ld = partial(
            &own,
            &[base, p(1., Some("ld"), [0., 2.], 2., &[])],
            &[],
            "amateur",
        )
        .unwrap();
        assert_eq!(score(&ld, "cannon_kick_r"), -10.);
        assert_eq!(score(&ld, "cannon_kick_l"), 5.);
    }
    #[test]
    fn extended_heading_preserves_sequential_discounts_and_max_alternative() {
        let mut opp = vec![
            p(0., None, [3., 0.], 2., &[("skill_out_gk", 1.)]),
            p(1., Some("sw"), [3., 1.], 2., &[("skill_head_play", 1.)]),
            p(1., Some("cd"), [4., 2.], 2., &[("skill_head_play", 2.)]),
        ];
        let team = [own("am", &[])];
        assert_eq!(
            score(
                &partial(&team, &opp, &[], "amateur").unwrap(),
                "head_play_ext_l"
            ),
            30.
        );
        opp.push(p(1., None, [5., 2.], 2., &[]));
        assert_eq!(
            score(
                &partial(&team, &opp, &[], "amateur").unwrap(),
                "head_play_ext_l"
            ),
            29.
        );
    }
    #[test]
    fn winger_and_kick_forward_routes_respect_distinct_coverage_tiles() {
        let team = [own("lf", &[("skill_kick_forward", 1.)]), own("rf", &[])];
        let empty = partial(&team, &[], &[], "amateur").unwrap();
        assert_eq!(score(&empty, "flank_run_l"), 45.);
        assert_eq!(score(&empty, "flank_run_r"), 45.);
        let mut opp = vec![
            p(1., None, [6., 2.], 2., &[]),
            p(1., Some("cd"), [4., 2.], 2., &[]),
        ];
        let r = partial(&team, &opp, &[], "amateur").unwrap();
        assert_eq!(score(&r, "flank_run_l"), 0.);
        assert_eq!(score(&r, "kick_forward_l"), 20.);
        opp.push(p(1., None, [6., 1.], 2., &[]));
        assert_eq!(
            score(
                &partial(&team, &opp, &[], "amateur").unwrap(),
                "kick_forward_l"
            ),
            0.
        );
    }
    #[test]
    fn selection_combines_opposite_wingers_and_carries_original_team_ids() {
        let team = [own("lf", &[]), own("rf", &[])];
        let r = select(&team, &[], "amateur").unwrap();
        assert_eq!(
            r.scores,
            vec![("flank_run_l".into(), 45.), ("flank_run_r".into(), 45.)]
        );
        assert_eq!(
            r.priority,
            vec![
                Participant { role: 3, player: 0 },
                Participant { role: 3, player: 1 }
            ]
        );
        for (tile, priority) in [([1., 8.], 0), ([5., 8.], 1)] {
            let p = r.formation.iter().find(|p| p.tile == tile).unwrap();
            assert!(p.priorities.contains(&priority));
            assert!(p.roles.contains(&3));
        }
        assert!(r
            .formation
            .windows(2)
            .all(|p| p[0].priorities[0] <= p[1].priorities[0]));
    }
    #[test]
    fn second_header_recomputes_without_reserved_players_and_skips_delivery_midfielder() {
        let mut mf = own("mf", &[]);
        mf.put("param", Value::Vector(vec![1., 20., 1., 1.]))
            .unwrap();
        mf.put("energy", Value::Number(100.)).unwrap();
        let mut rm = own("rm", &[]);
        rm.put("param", Value::Vector(vec![1.; 4])).unwrap();
        rm.put("energy", Value::Number(100.)).unwrap();
        let mut cf = own("cf", &[("skill_head_play", 1.)]);
        cf.put("param", Value::Vector(vec![1.; 4])).unwrap();
        cf.put("energy", Value::Number(100.)).unwrap();
        let mut fw = own("fw", &[("skill_head_play", 3.)]);
        fw.put("param", Value::Vector(vec![1.; 4])).unwrap();
        fw.put("energy", Value::Number(100.)).unwrap();
        let r = select(&[mf, rm, cf, fw], &[], "amateur").unwrap();
        assert_eq!(
            r.scores,
            vec![("head_play_l".into(), 55.), ("head_play_r".into(), 55.)]
        );
        assert_eq!(
            r.priority.iter().map(|p| p.player).collect::<Vec<_>>(),
            vec![0, 3, 2]
        );
        assert!(r.priority.iter().all(|p| p.role == 3));
    }
    #[test]
    fn compatibility_filter_stops_at_first_different_group_and_bias_uses_current_order() {
        let mut scores = vec![
            ("head_play_l".into(), 55.),
            ("head_play_ext_l".into(), 54.),
            ("cannon_kick_l".into(), 53.),
            ("flank_run_l".into(), 52.),
        ];
        drop_leading_compatible(&mut scores);
        assert_eq!(
            scores.iter().map(|(_, s)| *s).collect::<Vec<_>>(),
            vec![55., -1., 53., 52.]
        );
        let mut scores = vec![("far_pass".into(), 1.), ("flank_run_l".into(), 1.05)];
        rank(&mut scores);
        assert_eq!(scores[0].0, "far_pass");
    }
    #[test]
    fn formation_merge_preserves_duplicate_role_and_priority_lists_and_skip_second_marker() {
        let mut formation = vec![];
        insert_formation("far_pass", &[2, 3], false, 0, &mut formation).unwrap();
        insert_formation("far_pass", &[2, 3], false, 2, &mut formation).unwrap();
        let p = formation.iter().find(|p| p.tile == [3., 8.]).unwrap();
        assert_eq!(p.priorities, vec![1, 3]);
        assert_eq!(p.roles, vec![3, 3]);
        let mut formation = vec![];
        insert_formation("head_play_l", &[3], true, 7, &mut formation).unwrap();
        assert_eq!(formation.len(), 1);
        assert_eq!(formation[0].tile, [1., 8.]);
        assert_eq!(formation[0].priorities, vec![7]);
    }
    #[test]
    fn zero_threat_returns_no_extra_formation() {
        let r = select(&[], &[], "amateur").unwrap();
        assert!(r.scores.is_empty());
        assert!(r.priority.is_empty());
        assert!(r.formation.is_empty());
    }
}
