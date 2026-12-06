//! Native repair_match_placement and setup_placement orchestration, including
//! actual top analysis and ordinary fallback when top search returns no lineup.
use crate::roster::{AutoFlags, AutoOptions};
use crate::{
    draw_forecast::Generator,
    format::Result,
    formation::{self, ScoreOptions, ScoreParameters},
    formation_placement::{self, AppliedPlacement},
    formation_selection::{self, Quota, TeamSelection},
    roster::{Capture, FormationRepair},
};
use crate::{formation_parameters, formation_top};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Deserialize)]
struct PreparationData {
    defense_preset: [[f32;5];4],
    top_extra: Vec<usize>,
    reserve_capacity: usize,
    maximum_roster: usize,
}
fn preparation_data()->&'static PreparationData {
    static DATA:OnceLock<PreparationData>=OnceLock::new();
    DATA.get_or_init(||serde_json::from_str(include_str!("../data/formation_preparation.json")).unwrap())
}

#[derive(Debug, Serialize)]
pub struct Automatic {
    pub flags: AutoFlags,
    pub repair: Option<Repaired>,
}
/// field_changes.auto_replacement with the actual native formation repair
/// callback. Campaign mutations and the shared generator commit together.
pub fn automatic(
    roster: &mut Capture,
    opponent: &Capture,
    options: AutoOptions,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<Automatic> {
    let mut next = roster.clone();
    let mut next_rng = rng.clone();
    let mut draws = vec![];
    let mut repaired = None;
    let flags = next.auto_replacement(opponent.score, options, |state, request| {
        repaired = Some(repair(
            state,
            Some(opponent),
            request,
            None,
            None,
            &mut next_rng,
            &mut draws,
        )?);
        Ok(())
    })?;
    *roster = next;
    *rng = next_rng;
    raw.extend(draws);
    Ok(Automatic {
        flags,
        repair: repaired,
    })
}

#[derive(Debug, Serialize)]
#[serde(tag = "mode", content = "changes")]
pub enum PlacementChange {
    Ordinary(AppliedPlacement),
    Top(formation_top::Applied),
}

#[derive(Debug, Serialize)]
pub struct Repaired {
    pub candidates: Vec<usize>,
    /// Selected indices refer to candidates, matching native object identity.
    pub selection: TeamSelection,
    pub selected_campaign_ids: Vec<usize>,
    pub placement: Option<PlacementChange>,
    pub used_top: bool,
}
/// Native setup_placement boundary after campaign effects/energy/roster repair.
/// Ordinary clubs require the source-derived standings/power defense preset;
/// callers must not substitute the in-match repair defaults.
#[derive(Clone, Copy)]
pub struct SetupOptions {
    pub use_top: bool,
    pub defense_preset: usize,
    pub reserve_capacity: usize,
}
impl Default for SetupOptions {
    fn default()->Self {Self{use_top:false,defense_preset:0,reserve_capacity:preparation_data().reserve_capacity}}
}
pub fn setup(
    roster: &mut Capture, opponent: &Capture, options: SetupOptions,
    rng: &mut Generator, raw: &mut Vec<u32>,
) -> Result<Repaired> {
    if options.defense_preset > 4 || options.reserve_capacity > preparation_data().maximum_roster {
        return Err("Invalid native pre-match formation options".into());
    }
    let mut next=roster.clone();let mut next_rng=rng.clone();let mut draws=vec![];
    let result=repair_inner(&mut next,Some(opponent),FormationRepair {
        use_top:options.use_top,sticky:false,threshold:None,
    },None,None,&mut next_rng,&mut draws,Some(options))?;
    let assigned=next.players.iter().map(|p|p.placement()).collect::<Result<Vec<_>>>()?;
    let field:Vec<_>=assigned.iter().filter(|p|p[1]>=0.).collect();
    if field.len()!=11 || field.iter().enumerate().any(|(i,p)|field[..i].contains(p)) {
        return Err("Native pre-match setup requires eleven distinct available players; campaign roster repair is required".into());
    }
    next.team_fields.retain(|(k,_)|k!="check_squad" && k!="junior_preset");
    next.update_order()?;
    *roster=next;*rng=next_rng;raw.extend(draws);Ok(result)
}
/// A nonempty supplied list selects native fix_list mode: scores/search still
/// execute, but chosen players are returned without assigning any placements.
pub fn ordinary(
    roster: &mut Capture,
    options: FormationRepair,
    supplied: Option<&[usize]>,
    max_team: Option<usize>,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<Repaired> {
    if options.use_top {
        return Err("Top formation repair requires native opponent analysis".into());
    }
    repair(roster, None, options, supplied, max_team, rng, raw)
}
pub fn repair(
    roster: &mut Capture,
    opponent: Option<&Capture>,
    options: FormationRepair,
    supplied: Option<&[usize]>,
    max_team: Option<usize>,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
) -> Result<Repaired> {
    let mut next = roster.clone();
    let mut next_rng = rng.clone();
    let mut next_raw = vec![];
    let result = repair_inner(
        &mut next,
        opponent,
        options,
        supplied,
        max_team,
        &mut next_rng,
        &mut next_raw,
        None,
    )?;
    *roster = next;
    *rng = next_rng;
    raw.extend(next_raw);
    Ok(result)
}
fn repair_inner(
    roster: &mut Capture,
    opponent: Option<&Capture>,
    options: FormationRepair,
    supplied: Option<&[usize]>,
    max_team: Option<usize>,
    rng: &mut Generator,
    raw: &mut Vec<u32>,
    setup: Option<SetupOptions>,
) -> Result<Repaired> {
    let fixed = supplied.filter(|ids| !ids.is_empty());
    let candidates = if setup.is_some() {
        (0..roster.players.len()).collect()
    } else if let Some(ids) = fixed {
        ids.to_vec()
    } else {
        formation_selection::create_fix_list(roster)?
    };
    if candidates
        .iter()
        .enumerate()
        .any(|(i, id)| *id >= roster.players.len() || candidates[..i].contains(id))
    {
        return Err("Invalid native formation repair candidates".into());
    }
    let players: Vec<_> = candidates.iter().map(|id| &roster.players[*id]).collect();
    // repair_match_placement always passes use_df_preset=0. With use_top=0,
    // score_params leaves these defaults even when an opponent is present.
    let top = if options.use_top {
        Some(formation_parameters::top_with_config(roster, &candidates, opponent, setup.is_some())?)
    } else {
        None
    };
    let mut params = top
        .as_ref()
        .map(|t| t.scores.clone())
        .unwrap_or(ScoreParameters {
            match_id: roster
                .match_id
                .clone()
                .ok_or("Missing native repair competition")?,
            ..Default::default()
        });
    if let Some(setup)=setup.filter(|_|!options.use_top) {
        // Installed def/field.defense_preset, role order gk/df/mf/fw.
        // These are class weights, not field-placement restrictions.
        params.class_weight=std::array::from_fn(|role|
            1.+preparation_data().defense_preset[role][setup.defense_preset]/100.);
    }
    let evaluations = top
        .as_ref()
        .map(|t| t.evaluations.as_slice())
        .unwrap_or(&[]);
    let mut matrix = std::array::from_fn(|_| vec![]);
    let mut flags = vec![];
    for (id, p) in players.iter().enumerate() {
        let s = formation::evaluate(
            p,
            &params,
            ScoreOptions {
                repair: setup.is_none(),
                ban: true,
                junior_preset: false,
            },
            evaluations.get(id).copied().flatten(),
            rng,
            raw,
        )?;
        for role in 0..4 {
            matrix[role].push(s.score[role]);
        }
        flags.push(s.flag);
    }
    let minimum = roster
        .nationality
        .as_ref()
        .ok_or("Formation nationality rules were not captured")?
        .formation_minimum()?;
    let mut native = vec![false; players.len()];
    if minimum.is_some() {
        let country = roster
            .team_fields
            .iter()
            .find(|(k, _)| k == "country")
            .and_then(|(_, v)| v.text())
            .ok_or("Missing native repair country")?;
        for (i, p) in players.iter().enumerate() {
            native[i] = p
                .required("nation")?
                .text()
                .ok_or("Missing native repair nationality")?
                == country;
        }
    }
    let quota = minimum.map(|minimum| Quota {
        minimum,
        native: &native,
    });
    // Native repeats evaluations, including their trial RNG calls, for sticky
    // comparison before the zone penalties in sort_class_index.
    let current = if options.sticky {
        Some(formation_selection::current_team_score(
            &players,
            &params,
            evaluations,
            quota,
            rng,
            raw,
        )?)
    } else {
        None
    };
    let priority: Vec<_> = top
        .as_ref()
        .map(|t| {
            t.threats
                .priority
                .iter()
                .map(|p| (p.role, p.player))
                .collect()
        })
        .unwrap_or_default();
    let ranked = formation_selection::sort_class_index(&players, &matrix, &priority)?;
    let top_selection = if let Some(top) = &top {
        let empty = [0.; 7];
        formation_selection::find_top_team(
            &ranked.scores,
            &ranked.indices,
            &flags,
            max_team,
            quota,
            formation_selection::TopRequest {
                defense_type: top
                    .attacks
                    .as_ref()
                    .and_then(|a| a.defense_type.as_deref())
                    .unwrap_or(""),
                flank_attack: top
                    .attacks
                    .as_ref()
                    .map(|a| &a.positions.flank)
                    .unwrap_or(&empty),
                threat_priority: &priority,
                threshold: options.threshold,
                extra: if setup.is_some() {&preparation_data().top_extra} else {&[]},
            },
        )?
    } else {
        None
    };
    let used_top = top_selection.is_some();
    let (selection, labels) = if let Some(selected) = top_selection {
        (selected.selection, Some(selected.priorities))
    } else {
        (
            formation_selection::find_team(
                &ranked.scores,
                &ranked.indices,
                &flags,
                max_team,
                quota,
                current.as_ref(),
            )?,
            None,
        )
    };
    let selected_campaign_ids: Vec<_> = selection.players.iter().map(|i| candidates[*i]).collect();
    let placement = if fixed.is_some() {
        None
    } else if used_top {
        let top = top.as_ref().unwrap();
        let empty = crate::formation_top::Attacks::default();
        let domestic: Vec<_> = selection.players.iter().map(|id| native[*id]).collect();
        Some(PlacementChange::Top(formation_top::generate_roster(
            &mut roster.players,
            &selected_campaign_ids,
            formation_top::Generation {
                fill: &selection.fill,
                priorities: labels.as_ref().unwrap(),
                domestic: &domestic,
                nationality_quota: minimum.is_some(),
                defense_type: top
                    .attacks
                    .as_ref()
                    .and_then(|a| a.defense_type.as_deref())
                    .unwrap_or(""),
                attacks: top.attacks.as_ref().map(|a| &a.positions).unwrap_or(&empty),
                threats: &top.threats.formation,
                threshold: options.threshold,
                missing_width_fallback: formation_top::native_missing_width_fallback(),
            },
            &params.match_id,
            setup.map_or(0,|s|s.reserve_capacity),
            setup.is_none(),
            rng,
            raw,
        )?))
    } else {
        // Native explicitly saves the secondary squad during match repair;
        // reserve_capacity is not consulted when save_second=true.
        Some(PlacementChange::Ordinary(
            formation_placement::generate_roster(
                &mut roster.players,
                &selected_campaign_ids,
                &selection.fill,
                options.threshold,
                &params.match_id,
                setup.map_or(0,|s|s.reserve_capacity),
                setup.is_none(),
                rng,
                raw,
            )?,
        ))
    };
    Ok(Repaired {
        candidates,
        selection,
        selected_campaign_ids,
        placement,
        used_top,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::{NationalityRules, Value};
    fn rng() -> Generator {
        Generator {
            seed: 1,
            index: 0,
            cursor: 0,
            words: vec![0; 624],
        }
    }
    fn fixture() -> Capture {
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
            [0., -1.],
        ];
        let players = tiles
            .iter()
            .enumerate()
            .map(|(i, tile)| {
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
                    ("energy".into(), Value::Number(100.)),
                    ("param".into(), Value::Vector(vec![100.; 4])),
                    ("placement".into(), Value::Vector(tile.to_vec())),
                    (
                        "skill".into(),
                        Value::Object(vec![("".into(), Value::Null), ("".into(), Value::Null)]),
                    ),
                    (
                        "nation".into(),
                        Value::Text(if i % 2 == 0 { "pl" } else { "de" }.into()),
                    ),
                    ("trial".into(), Value::Number(1.)),
                ])
            })
            .collect();
        Capture {
            formation_context: None,
            reload: None,
            human: false,
            profile: false,
            local: false,
            automatic: true,
            top_club: false,
            limited_formation: Some(false),
            score: 0.,
            match_id: Some("amateur".into()),
            team_fields: vec![("country".into(), Value::Text("pl".into()))],
            players,
            replacement: Value::Null,
            active: vec![],
            changed: vec![],
            disabled: vec![],
            statistics: None,
            nationality: Some(NationalityRules {
                minimum_native: Some(6.),
                formation_enabled: Some(true),
            }),
        }
    }
    fn options(sticky: bool) -> FormationRepair {
        FormationRepair {
            use_top: false,
            sticky,
            threshold: None,
        }
    }
    fn captured_rosters()->[Capture;2] {
        let state:crate::simulation::State=serde_json::from_str(include_str!("../../tests/fixtures/native-continuous-kickoff-before.json")).unwrap();
        state.contact_context.restarts.map(|r|r.roster.unwrap())
    }
    #[test]
    fn prematch_setup_considers_reserves_and_rebuilds_a_short_handed_saved_formation() {
        let [opponent,mut roster]=captured_rosters();
        let removed=roster.players.iter().position(|p|p.placement().unwrap()[1]>0.).unwrap();
        roster.players[removed].put("placement",crate::roster::Value::Vector(vec![0.,-2.])).unwrap();
        roster.update_order().unwrap();
        assert_eq!(roster.players.iter().filter(|p|p.placement().unwrap()[1]>=0.).count(),10);
        let before=serde_json::to_value(&roster).unwrap();
        let opponent_before=serde_json::to_value(&opponent).unwrap();
        let mut generator=Generator::from_native_seed(771);
        let original_generator=generator.clone();let mut raw=vec![];
        let options=SetupOptions{use_top:false,defense_preset:2,reserve_capacity:7};
        let result=setup(&mut roster,&opponent,options,&mut generator,&mut raw).unwrap();
        assert_eq!(result.candidates,(0..roster.players.len()).collect::<Vec<_>>());
        assert_eq!(roster.players.iter().filter(|p|p.placement().unwrap()[1]>=0.).count(),11);
        assert_eq!(serde_json::to_value(&opponent).unwrap(),opponent_before);
        let mut again:Capture=serde_json::from_value(before).unwrap();
        let mut repeated_rng=original_generator;let mut repeated_raw=vec![];
        setup(&mut again,&opponent,options,&mut repeated_rng,&mut repeated_raw).unwrap();
        assert_eq!(serde_json::to_value(&roster).unwrap(),serde_json::to_value(again).unwrap());
        assert_eq!(serde_json::to_value(generator).unwrap(),serde_json::to_value(repeated_rng).unwrap());
        assert_eq!(raw,repeated_raw);
    }
    #[test]
    fn prematch_setup_failure_does_not_commit_roster_rng_or_draws() {
        let [opponent,mut roster]=captured_rosters();
        // The campaign must first generate replacements for a depleted squad.
        roster.players.truncate(7);
        let before=serde_json::to_value(&roster).unwrap();
        let mut generator=Generator::from_native_seed(2);let rng_before=serde_json::to_value(&generator).unwrap();
        let mut raw=vec![123];
        assert!(setup(&mut roster,&opponent,SetupOptions{use_top:false,defense_preset:1,reserve_capacity:7},
            &mut generator,&mut raw).is_err());
        assert_eq!(serde_json::to_value(roster).unwrap(),before);
        assert_eq!(serde_json::to_value(generator).unwrap(),rng_before);
        assert_eq!(raw,[123]);
    }
    #[test]
    fn prematch_setup_excludes_a_recovering_starter_and_keeps_distinct_reserve_rows() {
        let [opponent,mut roster]=captured_rosters();
        let injured=roster.players.iter().position(|p|p.placement().unwrap()[1]>0.).unwrap();
        roster.players[injured].put("trauma_recover",crate::roster::Value::Number(2.)).unwrap();
        let mut generator=Generator::from_native_seed(23);let mut raw=vec![];
        setup(&mut roster,&opponent,SetupOptions{defense_preset:3,..Default::default()},
            &mut generator,&mut raw).unwrap();
        assert!(roster.players[injured].placement().unwrap()[1]<0.);
        assert_eq!(roster.players[injured].required("trauma_recover").unwrap().number().unwrap(),2.);
        let placements:Vec<_>=roster.players.iter().map(|p|p.placement().unwrap()).collect();
        assert_eq!(placements.iter().filter(|p|p[1]>=0.).count(),11);
        assert!(placements.iter().enumerate().all(|(i,p)|!placements[..i].contains(p)));
    }
    #[test]
    fn prematch_top_setup_uses_full_roster_and_native_extra_selection() {
        let [opponent,mut roster]=captured_rosters();
        let mut generator=Generator::from_native_seed(5);let mut raw=vec![];
        let result=setup(&mut roster,&opponent,SetupOptions{use_top:true,defense_preset:0,reserve_capacity:7},
            &mut generator,&mut raw).unwrap();
        assert_eq!(result.candidates.len(),roster.players.len());
        assert!(result.used_top);
        assert_eq!(result.selection.players.len(),17.min(roster.players.len()));
        assert_eq!(roster.players.iter().filter(|p|p.placement().unwrap()[1]>=0.).count(),11);
    }
    #[test]
    fn fixed_list_returns_selection_without_placements_and_repeats_trial_draws() {
        let mut roster = fixture();
        let before = serde_json::to_string(&roster).unwrap();
        let mut rng = rng();
        let mut raw = vec![];
        let r = ordinary(
            &mut roster,
            options(true),
            Some(&(0..12).collect::<Vec<_>>()),
            None,
            &mut rng,
            &mut raw,
        )
        .unwrap();
        assert!(r.placement.is_none());
        assert_eq!(r.candidates.len(), 12);
        assert_eq!(r.selection.players.len(), 11);
        assert_eq!(raw.len(), 24);
        assert_eq!(rng.index, 24);
        assert_eq!(serde_json::to_string(&roster).unwrap(), before);
    }
    #[test]
    fn ordinary_repair_places_selected_players_and_preserves_secondary_squad() {
        let mut roster = fixture();
        let bench = serde_json::to_string(&roster.players[11]).unwrap();
        let mut rng = rng();
        let mut raw = vec![];
        let r = ordinary(&mut roster, options(false), None, None, &mut rng, &mut raw).unwrap();
        assert_eq!(r.candidates, (0..11).collect::<Vec<_>>());
        assert_eq!(r.selected_campaign_ids.len(), 11);
        let Some(PlacementChange::Ordinary(change)) = &r.placement else {
            panic!()
        };
        assert!(change.reserves.is_empty());
        assert!(raw.len() > 11);
        assert_eq!(serde_json::to_string(&roster.players[11]).unwrap(), bench);
        let tiles: Vec<_> = r
            .selected_campaign_ids
            .iter()
            .map(|id| roster.players[*id].placement().unwrap())
            .collect();
        assert!((0..11).all(|i| (0..i).all(|j| tiles[i] != tiles[j])));
    }
    #[test]
    fn missing_policy_after_scoring_rolls_back_roster_and_generator() {
        let mut roster = fixture();
        roster.nationality.as_mut().unwrap().formation_enabled = None;
        let before = serde_json::to_string(&roster).unwrap();
        let mut rng = rng();
        let mut raw = vec![42];
        assert!(ordinary(&mut roster, options(false), None, None, &mut rng, &mut raw).is_err());
        assert_eq!(rng.index, 0);
        assert_eq!(raw, vec![42]);
        assert_eq!(serde_json::to_string(&roster).unwrap(), before);
    }
    #[test]
    fn disabled_formation_policy_does_not_require_player_nationalities() {
        let mut roster = fixture();
        roster.nationality.as_mut().unwrap().formation_enabled = Some(false);
        roster.team_fields.clear();
        for p in &mut roster.players {
            let Value::Object(v) = p else { panic!() };
            v.retain(|(k, _)| k != "nation");
        }
        assert!(ordinary(
            &mut roster,
            options(false),
            None,
            None,
            &mut rng(),
            &mut vec![]
        )
        .is_ok());
    }
    #[test]
    fn top_repair_is_not_silently_replaced_with_ordinary_search() {
        let mut roster = fixture();
        let mut opt = options(false);
        opt.use_top = true;
        let mut rng = rng();
        let mut raw = vec![];
        assert!(ordinary(&mut roster, opt, None, None, &mut rng, &mut raw).is_err());
        assert!(raw.is_empty());
        assert_eq!(rng.index, 0);
    }
    #[test]
    fn formation_policy_distinguishes_legacy_missing_disabled_and_zero() {
        let mut rules = NationalityRules {
            minimum_native: Some(6.),
            formation_enabled: None,
        };
        assert!(rules.formation_minimum().is_err());
        rules.formation_enabled = Some(false);
        assert_eq!(rules.formation_minimum().unwrap(), None);
        rules.formation_enabled = Some(true);
        assert_eq!(rules.formation_minimum().unwrap(), Some(6.));
        rules.minimum_native = Some(0.);
        rules.formation_enabled = None;
        assert_eq!(rules.formation_minimum().unwrap(), None);
        rules.minimum_native = None;
        assert_eq!(rules.formation_minimum().unwrap(), None);
    }
    fn top_fixture() -> Capture {
        let mut r = fixture();
        r.formation_context = Some(crate::roster::FormationContext {
            global_hard: true,
            repair_hard: false,
            nation_universal: false,
            nation_intercept: false,
        });
        for p in &mut r.players {
            p.put("level", Value::Number(24.)).unwrap();
        }
        r
    }
    #[test]
    fn top_parameters_use_power_ten_without_opponent_and_do_not_gate_players_on_club_result() {
        let mut r = top_fixture();
        r.players[6].put("class_star", Value::Number(2.)).unwrap();
        r.players[6]
            .put(
                "class2",
                Value::Object(vec![("a".into(), Value::Text("am".into()))]),
            )
            .unwrap();
        let ids: Vec<_> = (0..11).collect();
        let p = crate::formation_parameters::top(&r, &ids, None).unwrap();
        assert_eq!(p.power, 10.);
        assert_eq!(p.club_power, 3.);
        assert!(!p.club_qualified);
        assert!(p.evaluations[6].unwrap().footballer_is_top);
        let p = crate::formation_parameters::top(&r, &ids, Some(&top_fixture())).unwrap();
        assert_eq!(p.power, 3.);
        assert!(p.evaluations[6].unwrap().footballer_is_top);
    }
    #[test]
    fn top_keeper_qualification_and_actual_opponent_skill_counters_feed_evaluation() {
        let mut r = top_fixture();
        r.players[0].put("class_star", Value::Number(2.)).unwrap();
        let skill = |id: &str, level| {
            Value::Object(vec![
                ("id".into(), Value::Text(id.into())),
                ("level".into(), Value::Number(level)),
            ])
        };
        r.players[0]
            .put(
                "skill",
                Value::Object(vec![
                    ("".into(), skill("skill_reaction", 2.)),
                    ("".into(), skill("skill_strong_gk", 2.)),
                ]),
            )
            .unwrap();
        let mut opponent = top_fixture();
        opponent.players[8]
            .put(
                "skill",
                Value::Object(vec![
                    ("".into(), skill("skill_cannon_kick", 3.)),
                    ("".into(), skill("skill_avoid_trick", 3.)),
                ]),
            )
            .unwrap();
        let ids: Vec<_> = (0..11).collect();
        let p = crate::formation_parameters::top(&r, &ids, Some(&opponent)).unwrap();
        let gk = p.evaluations[0].unwrap();
        assert!(gk.footballer_is_top);
        assert_eq!(gk.goalkeeper_threat, 4.);
        assert!(
            !crate::formation_parameters::top(&r, &ids, None)
                .unwrap()
                .evaluations[0]
                .unwrap()
                .footballer_is_top
        );
    }
    #[test]
    fn top_flank_and_head_bumps_use_reflected_attack_positions() {
        let r = top_fixture();
        let mut opponent = top_fixture();
        opponent.players[8]
            .put("class_star", Value::Number(2.))
            .unwrap();
        opponent.players[8]
            .put(
                "class2",
                Value::Object(vec![("a".into(), Value::Text("lf".into()))]),
            )
            .unwrap();
        opponent.players[8]
            .put("placement", Value::Vector(vec![1., 8.]))
            .unwrap();
        let ids: Vec<_> = (0..11).collect();
        let p = crate::formation_parameters::top(&r, &ids, Some(&opponent)).unwrap();
        assert!(p.scores.bump_rd);
        assert!(!p.scores.bump_ld);
        assert!(!p.scores.bump_head_play);
        opponent.players[9]
            .put("class_star", Value::Number(2.))
            .unwrap();
        opponent.players[9]
            .put(
                "class2",
                Value::Object(vec![("a".into(), Value::Text("cf".into()))]),
            )
            .unwrap();
        opponent.players[9]
            .put("placement", Value::Vector(vec![3., 8.]))
            .unwrap();
        opponent.players[9]
            .put(
                "skill",
                Value::Object(vec![
                    (
                        "".into(),
                        Value::Object(vec![
                            ("id".into(), Value::Text("skill_head_play".into())),
                            ("level".into(), Value::Number(1.)),
                        ]),
                    ),
                    ("".into(), Value::Null),
                ]),
            )
            .unwrap();
        assert!(
            crate::formation_parameters::top(&r, &ids, Some(&opponent))
                .unwrap()
                .scores
                .bump_head_play
        );
    }
    #[test]
    fn top_context_missing_errors_and_national_power_null_is_native_zero() {
        let mut r = top_fixture();
        r.formation_context = None;
        assert!(crate::formation_parameters::top(&r, &[0], None).is_err());
        let mut r = top_fixture();
        r.team_fields.push(("national_power".into(), Value::Null));
        let p = crate::formation_parameters::top(&r, &[0], Some(&top_fixture())).unwrap();
        assert_eq!(p.power, 0.);
        assert_eq!(p.club_power, 0.);
        r.formation_context.as_mut().unwrap().nation_universal = true;
        r.formation_context.as_mut().unwrap().nation_intercept = true;
        assert!(matches!(
            crate::formation_parameters::top(&r, &[0], None)
                .unwrap()
                .definition,
            crate::formation_qualification::Definition::Intercept
        ));
    }
    #[test]
    fn full_dispatch_runs_top_analysis_selection_and_placement_as_one_transaction() {
        let mut r = top_fixture();
        let opponent = top_fixture();
        let bench = serde_json::to_string(&r.players[11]).unwrap();
        let mut opt = options(false);
        opt.use_top = true;
        let mut rng = rng();
        let mut raw = vec![];
        let done = repair(&mut r, Some(&opponent), opt, None, None, &mut rng, &mut raw).unwrap();
        assert!(done.used_top);
        assert_eq!(done.selected_campaign_ids.len(), 11);
        assert!(matches!(done.placement, Some(PlacementChange::Top(_))));
        assert!(raw.len() > 11);
        assert_eq!(serde_json::to_string(&r.players[11]).unwrap(), bench);
        let tiles: Vec<_> = done
            .selected_campaign_ids
            .iter()
            .map(|id| r.players[*id].placement().unwrap())
            .collect();
        assert!((0..11).all(|i| (0..i).all(|j| tiles[i] != tiles[j])));
    }
    #[test]
    fn top_fixed_list_still_consumes_sticky_trial_draws_without_placing_players() {
        let mut r = top_fixture();
        let before = serde_json::to_string(&r).unwrap();
        let mut opt = options(true);
        opt.use_top = true;
        let mut raw = vec![];
        let done = repair(
            &mut r,
            Some(&top_fixture()),
            opt,
            Some(&(0..12).collect::<Vec<_>>()),
            None,
            &mut rng(),
            &mut raw,
        )
        .unwrap();
        assert!(done.used_top);
        assert!(done.placement.is_none());
        assert_eq!(raw.len(), 24);
        assert_eq!(serde_json::to_string(&r).unwrap(), before);
    }
    #[test]
    fn required_zero_forward_score_returns_native_top_none_then_ordinary_fallback() {
        let mut r = top_fixture();
        r.players[8].put("class_star", Value::Number(2.)).unwrap();
        r.players[8]
            .put(
                "class2",
                Value::Object(vec![("a".into(), Value::Text("lf".into()))]),
            )
            .unwrap();
        r.players[8]
            .put("param", Value::Vector(vec![0., 100., 100., 0.]))
            .unwrap();
        let mut opt = options(true);
        opt.use_top = true;
        let mut opponent = top_fixture();
        opponent.players[4]
            .put("placement", Value::Vector(vec![6., 3.]))
            .unwrap();
        let done = repair(
            &mut r,
            Some(&opponent),
            opt,
            None,
            None,
            &mut rng(),
            &mut vec![],
        )
        .unwrap();
        assert!(!done.used_top);
        assert!(matches!(done.placement, Some(PlacementChange::Ordinary(_))));
        assert_eq!(done.selected_campaign_ids.len(), 11);
    }
    #[test]
    fn full_top_dispatch_missing_context_rolls_back_roster_generator_and_raw() {
        let mut r = fixture();
        let before = serde_json::to_string(&r).unwrap();
        let mut opt = options(false);
        opt.use_top = true;
        let mut rng = rng();
        let mut raw = vec![99];
        assert!(repair(
            &mut r,
            Some(&top_fixture()),
            opt,
            None,
            None,
            &mut rng,
            &mut raw
        )
        .is_err());
        assert_eq!(serde_json::to_string(&r).unwrap(), before);
        assert_eq!(rng.index, 0);
        assert_eq!(raw, vec![99]);
    }
    fn auto_fixture(top: bool) -> Capture {
        let mut r = top_fixture();
        r.top_club = top;
        r.limited_formation = Some(true);
        r.replacement = Value::Object(vec![
            ("change_left".into(), Value::Number(0.)),
            ("required".into(), Value::Number(0.)),
            ("link".into(), Value::Vector(vec![])),
        ]);
        r
    }
    fn auto_options() -> AutoOptions {
        AutoOptions {
            use_quota: true,
            use_energy: false,
            use_score: true,
            period: 1,
        }
    }
    #[test]
    fn automatic_uses_real_top_and_ordinary_callbacks() {
        for top in [false, true] {
            let mut r = auto_fixture(top);
            r.profile = true;
            let mut raw = vec![];
            let done =
                automatic(&mut r, &top_fixture(), auto_options(), &mut rng(), &mut raw).unwrap();
            assert!(done.flags.touch_formation);
            let repaired = done.repair.unwrap();
            assert_eq!(repaired.used_top, top);
            assert!(!raw.is_empty());
            assert_eq!(repaired.selected_campaign_ids.len(), 11);
        }
    }
    #[test]
    fn automatic_inserts_substitute_then_repairs_including_pending_incoming_player() {
        let mut r = auto_fixture(true);
        r.limited_formation = Some(false);
        r.replacement.put("change_left", Value::Number(1.)).unwrap();
        r.players[1].put("energy", Value::Number(5.)).unwrap();
        let done = automatic(
            &mut r,
            &top_fixture(),
            AutoOptions {
                use_score: false,
                period: 0,
                ..auto_options()
            },
            &mut rng(),
            &mut vec![],
        )
        .unwrap();
        assert!(done.flags.touch_formation);
        assert_eq!(
            r.replacement
                .required("change_left")
                .unwrap()
                .number()
                .unwrap(),
            0.
        );
        assert_eq!(
            r.replacement
                .required("required")
                .unwrap()
                .number()
                .unwrap(),
            1.
        );
        let Value::Vector(link) = r.replacement.required("link").unwrap() else {
            panic!()
        };
        assert_eq!(link, &vec![1., 11.]);
        assert_eq!(
            r.players[11].required("replace").unwrap().text(),
            Some("add_pending")
        );
        assert_eq!(
            r.players[1].required("replace").unwrap().text(),
            Some("del_pending")
        );
        let repaired = done.repair.unwrap();
        assert!(repaired.used_top);
        assert!(repaired.candidates.contains(&11));
        assert!(!repaired.candidates.contains(&1));
    }
    #[test]
    fn automatic_quota_disabled_skips_formation_callback_and_rng() {
        let mut r = auto_fixture(true);
        r.formation_context = None;
        let mut raw = vec![8];
        let mut rng = rng();
        let done = automatic(
            &mut r,
            &top_fixture(),
            AutoOptions {
                use_quota: false,
                ..auto_options()
            },
            &mut rng,
            &mut raw,
        )
        .unwrap();
        assert!(done.flags.touch_formation);
        assert!(done.repair.is_none());
        assert_eq!(rng.index, 0);
        assert_eq!(raw, vec![8]);
    }
    #[test]
    fn automatic_callback_failure_after_trial_scoring_rolls_back_outer_state_and_rng() {
        let mut r = auto_fixture(true);
        r.nationality = None;
        r.players[11]
            .put("placement", Value::Vector(vec![7., -1.]))
            .unwrap();
        let before = serde_json::to_string(&r).unwrap();
        let mut rng = rng();
        let mut raw = vec![51];
        assert!(automatic(&mut r, &top_fixture(), auto_options(), &mut rng, &mut raw).is_err());
        assert_eq!(serde_json::to_string(&r).unwrap(), before);
        assert_eq!(rng.index, 0);
        assert_eq!(raw, vec![51]);
    }
}
