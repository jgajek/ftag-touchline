//! Opt-in tests against actual locally installed saves. Source files are never written.
//! FTAG_TEST_SAVES points to the Steam remote directory.
use ftag_editor::{
    editor::{Edits, PlayerEdit, Resources, Session},
    format::Save,
};
use std::{collections::BTreeMap, fs, path::PathBuf};

#[test]
fn domestic_league_identity_edits_stay_within_country_and_preserve_playing_data() {
    for path in corpus() {
        let session = Session::open(path.clone()).unwrap();
        let league = session.domestic_league().unwrap();
        assert!(!league.clubs.is_empty());
        assert!(league.clubs.iter().any(|c| c.id == session.team));
        let mut edited_records = std::collections::BTreeSet::new();
        let edits = Edits {
            league: league
                .clubs
                .iter()
                .map(|c| {
                    edited_records.insert(c.id);
                    let p = &c.players[0];
                    edited_records.insert(p.id);
                    ftag_editor::league::LeagueEdit {
                        id: c.id,
                        name: Some(format!("Klub Łódź {}", c.id)),
                        players: BTreeMap::from([(p.id, "Żółkowski".into())]),
                    }
                })
                .collect(),
            ..Default::default()
        };
        let (bytes, _) = session.edited(&edits).unwrap();
        let changed = Session::from_bytes(path, bytes).unwrap();
        let after = changed.domestic_league().unwrap();
        assert_eq!(after.clubs.len(), league.clubs.len());
        for (before, after) in league.clubs.iter().zip(&after.clubs) {
            assert_eq!(before.level, after.level);
            assert_eq!(before.id, after.id);
            assert_eq!(after.players[0].name, "Żółkowski");
            assert_eq!(before.players[0].class, after.players[0].class);
        }
        for (i, r) in session.save.records.iter().enumerate() {
            if edited_records.contains(&(i as u32)) {
                continue;
            }
            assert_eq!(
                &session.save.bytes[r.span.clone()],
                &changed.save.bytes[changed.save.records[i].span.clone()],
                "League import changed an unrelated existing record"
            );
        }
        let club = &league.clubs[0];
        for bad in [
            ftag_editor::league::LeagueEdit {
                id: session.manager,
                name: Some("Wrong object".into()),
                players: BTreeMap::new(),
            },
            ftag_editor::league::LeagueEdit {
                id: club.id,
                name: None,
                players: BTreeMap::from([(session.manager, "Wrong player".into())]),
            },
        ] {
            assert!(session
                .edited(&Edits {
                    league: vec![bad],
                    ..Default::default()
                })
                .is_err());
        }
    }
}

#[test]
fn manager_edits_preserve_players_resources_and_other_records() {
    use ftag_editor::editor::ManagerEdit;
    for path in corpus() {
        let session = Session::open(path.clone()).unwrap();
        let before = session.snapshot().unwrap();
        let mut edit = ManagerEdit {
            fields: BTreeMap::from([
                ("name".into(), serde_json::json!("Łukasz")),
                ("surname".into(), serde_json::json!("Żółć")),
                ("country".into(), serde_json::json!("poland")),
            ]),
            ..Default::default()
        };
        if before.manager.level.is_some() {
            edit.fields.insert("level".into(), serde_json::json!(20));
            edit.fields
                .insert("experience".into(), serde_json::json!(3000));
            edit.abilities.insert("individual".into(), 2.);
            edit.abilities.insert("skill".into(), 3.);
            edit.abilities.insert("yell".into(), 3.);
        }
        if before.manager.reputation.is_some() {
            edit.fields.insert("rep".into(), serde_json::json!(2000));
        }
        let (bytes, _) = session
            .edited(&Edits {
                manager: Some(edit),
                ..Default::default()
            })
            .unwrap();
        let after_session = Session::from_bytes(path, bytes).unwrap();
        let after = after_session.snapshot().unwrap();
        assert_eq!(after.manager.name, "Łukasz");
        assert_eq!(after.manager.surname, "Żółć");
        assert_eq!(after.resources, before.resources);
        assert_eq!(
            serde_json::to_value(after.players).unwrap(),
            serde_json::to_value(before.players).unwrap()
        );
        if before.manager.level.is_some() {
            assert_eq!(after.manager.level, Some(20.));
            assert_eq!(after.manager.abilities["skill"], 3.);
        }
        for (i, record) in session.save.records.iter().enumerate() {
            if i as u32 == session.manager {
                continue;
            }
            assert_eq!(
                &session.save.bytes[record.span.clone()],
                &after_session.save.bytes[after_session.save.records[i].span.clone()],
                "manager edit altered an unrelated existing record"
            );
        }
        for bad in [
            ManagerEdit {
                fields: BTreeMap::from([("gold".into(), serde_json::json!(9))]),
                ..Default::default()
            },
            ManagerEdit {
                abilities: BTreeMap::from([("yell".into(), 4.)]),
                ..Default::default()
            },
            ManagerEdit {
                fields: BTreeMap::from([("name".into(), serde_json::json!("\n"))]),
                ..Default::default()
            },
        ] {
            assert!(session
                .edited(&Edits {
                    manager: Some(bad),
                    ..Default::default()
                })
                .is_err());
        }
    }
}

#[test]
fn club_facilities_names_and_talent_marker_are_preserved() {
    for path in corpus() {
        let session = Session::open(path.clone()).unwrap();
        let original = session.snapshot().unwrap();
        let facility = session.facilities();
        let upgrades = facility
            .improvements
            .keys()
            .map(|k| (k.clone(), 10.))
            .collect();
        let edit = Edits {
            manager: None,
            league: vec![],
            resources: None,
            players: vec![],
            club: Some(ftag_editor::editor::ClubEdit {
                name: Some("Polonia Łódź Test".into()),
                stadium_level: facility.stadium_level.map(|_| 10.),
                improvements: upgrades,
            }),
        };
        let (out, _) = session.edited(&edit).unwrap();
        let changed = Session::from_bytes(path.clone(), out).unwrap();
        let snapshot = changed.snapshot().unwrap();
        assert_eq!(snapshot.team, "Polonia Łódź Test");
        assert!(snapshot.facilities.improvements.values().all(|v| *v == 10.));
        assert_eq!(
            snapshot.facilities.stadium_level,
            facility.stadium_level.map(|_| 10.)
        );
        assert_eq!(
            serde_json::to_value(&snapshot.players).unwrap(),
            serde_json::to_value(&original.players).unwrap()
        );
        let fans = session.save.field(session.manager, "fans").unwrap();
        for (i, record) in session.save.records.iter().enumerate() {
            if i as u32 == session.team || i as u32 == fans {
                continue;
            }
            assert_eq!(
                &session.save.bytes[record.span.clone()],
                &changed.save.bytes[changed.save.records[i].span.clone()],
                "facility edit altered an unrelated existing record"
            );
        }
        if facility.improvements.contains_key("base") {
            let invalid = Edits {
                manager: None,
                league: vec![],
                resources: None,
                players: vec![],
                club: Some(ftag_editor::editor::ClubEdit {
                    improvements: BTreeMap::from([("base".into(), 0.)]),
                    ..Default::default()
                }),
            };
            assert!(
                changed.edited(&invalid).is_err(),
                "staff must fit training base"
            );
        }
        let p = &original.players[0];
        let skills = p.skills.clone();
        let player_edit = Edits {
            manager: None,
            league: vec![],
            resources: None,
            club: None,
            players: vec![PlayerEdit {
                actions: vec![],
                health: None,
                id: p.id,
                fields: BTreeMap::from([
                    ("birthday".into(), serde_json::json!(60)),
                    ("age".into(), serde_json::json!(28)),
                ]),
                attributes: None,
                specialization: None,
                skills: Some(skills),
                development: None,
            }],
        };
        let (out, _) = session.edited(&player_edit).unwrap();
        let edited = Session::from_bytes(path, out).unwrap();
        let after = edited.player(p.id).unwrap();
        assert_eq!(after.skills, p.skills);
        assert_eq!(after.skill_offset, p.skill_offset);
        if p.skill_offset > 0 {
            let old_array = session.save.field(p.id, "skill").unwrap();
            let new_array = edited.save.field(p.id, "skill").unwrap();
            let ftag_editor::format::Value::Map(old, _) = session.save.value(old_array).unwrap()
            else {
                panic!()
            };
            let ftag_editor::format::Value::Map(new, _) = edited.save.value(new_array).unwrap()
            else {
                panic!()
            };
            assert_eq!(
                old[0], new[0],
                "talent initialization marker retains its original record"
            );
        }
    }
}
fn corpus() -> Vec<PathBuf> {
    std::env::var_os("FTAG_TEST_SAVES")
        .map(|p| {
            fs::read_dir(p)
                .unwrap()
                .flatten()
                .map(|f| f.path())
                .filter(|p| {
                    let n = p.file_name().unwrap().to_string_lossy();
                    n.contains("single_") && !n.contains('.')
                })
                .collect()
        })
        .unwrap_or_default()
}
#[test]
fn actual_saves_roundtrip_and_human_only_edits() {
    for path in corpus() {
        let session =
            Session::open(path.clone()).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let snap = session.snapshot().unwrap();
        assert_eq!(
            session.save.rebuild(&BTreeMap::new(), &[]).unwrap(),
            session.save.bytes,
            "unchanged roundtrip"
        );
        let original = session.save.bytes.clone();
        let first = &snap.players[0];
        let mut fields = BTreeMap::new();
        fields.insert("name".into(), serde_json::json!("Test Łódź Player"));
        fields.insert("age".into(), serde_json::json!(22));
        if first.giftedness.is_some() {
            fields.insert("genius".into(), serde_json::json!(5));
        }
        let resources = Resources {
            money: 987_654_321_012,
            glory: 1_234_567,
            fans: 123_456,
        };
        let dev = first
            .development
            .as_ref()
            .map(|_| ftag_editor::development::Development {
                experience_tier: first.development.as_ref().unwrap().experience_tier,
                talent_tier: first.development.as_ref().unwrap().talent_tier,
                specialization_matches: 100,
            });
        let edits = Edits {
            manager: None,
            league: vec![],
            club: None,
            resources: Some(resources.clone()),
            players: vec![PlayerEdit {
                actions: vec![],
                health: None,
                id: first.id,
                fields,
                development: dev.clone(),
                attributes: Some(first.attributes.iter().rev().copied().collect::<Vec<_>>()),
                specialization: first.specialization.as_ref().map(|v| vec![17.; v.len()]),
                skills: Some(
                    first
                        .skills
                        .iter()
                        .enumerate()
                        .map(|(i, old)| {
                            let cap = first.skill_caps[i];
                            if i < first.skill_offset || cap == 0 {
                                old.clone()
                            } else {
                                ftag_editor::editor::Skill {
                                    id: "skill_far_pass".into(),
                                    level: f32::from(cap.saturating_sub(1)),
                                    progress: Some(vec![25., 100.]),
                                }
                            }
                        })
                        .collect(),
                ),
            }],
        };
        let (out, count) = session.edited(&edits).unwrap();
        assert!(count >= 7);
        let edited = Session::from_bytes(path.clone(), out).unwrap();
        let after = edited.snapshot().unwrap();
        assert_eq!(after.resources, resources);
        assert_eq!(after.players[0].name, "Test Łódź Player");
        assert_eq!(
            after.players[0].attributes,
            first.attributes.iter().rev().copied().collect::<Vec<_>>()
        );
        assert_eq!(after.players[0].age, 22.);
        if first.giftedness.is_some() {
            assert_eq!(after.players[0].giftedness, Some(5.));
        }
        assert_eq!(after.players[0].development, dev);
        for (i, skill) in after.players[0].skills.iter().enumerate() {
            if i >= first.skill_offset && first.skill_caps[i] > 0 {
                assert_eq!(skill.progress, Some(vec![25., 100.]));
            } else {
                assert_eq!(skill, &first.skills[i]);
            }
        }
        for old in snap.players.iter().skip(1) {
            let next = after.players.iter().find(|p| p.id == old.id).unwrap();
            assert_eq!(
                serde_json::to_value(old).unwrap(),
                serde_json::to_value(next).unwrap(),
                "teammate changed"
            );
        }
        let fans = session.save.field(session.manager, "fans").unwrap();
        // Only manager, manager's fan object and this footballer's map can change among existing records.
        for (i, r) in session.save.records.iter().enumerate() {
            if [session.manager, fans, first.id].contains(&(i as u32)) {
                continue;
            }
            let n = &edited.save.records[i];
            assert_eq!(
                &original[r.span.clone()],
                &edited.save.bytes[n.span.clone()],
                "unrelated record {i} changed"
            );
        }
        assert_eq!(
            fs::read(&path).unwrap(),
            original,
            "source save was changed"
        );
        println!(
            "Verified {}: {} records, {} players",
            path.display(),
            snap.record_count,
            snap.players.len()
        );
    }
}
#[test]
fn rejects_corruption_and_unauthorized_edits() {
    let Some(path) = corpus().into_iter().next() else {
        return;
    };
    let s = Session::open(path).unwrap();
    let mut b = s.save.bytes.clone();
    let last = b.len() - 1;
    b[last] ^= 1;
    assert!(Save::parse(b).is_err());
    let e = Edits {
        manager: None,
        league: vec![],
        club: None,
        resources: None,
        players: vec![PlayerEdit {
            actions: vec![],
            health: None,
            id: u32::MAX,
            fields: BTreeMap::new(),
            development: None,
            attributes: None,
            specialization: None,
            skills: None,
        }],
    };
    assert!(s.edited(&e).is_err());
    let player = s.player(s.roster[0]).unwrap();
    let mut allocation_edit = PlayerEdit {
        actions: vec![],
        health: None,
        id: player.id,
        fields: BTreeMap::new(),
        development: None,
        attributes: Some(vec![1., 1., 1., 1.]),
        specialization: None,
        skills: None,
    };
    let check = |edit: PlayerEdit| {
        s.edited(&Edits {
            manager: None,
            league: vec![],
            club: None,
            resources: None,
            players: vec![edit],
        })
    };
    assert!(
        check(allocation_edit.clone()).is_err(),
        "reject impossible point total"
    );
    allocation_edit.attributes = None;
    allocation_edit.fields.insert(
        "level".into(),
        serde_json::json!(if player.level == 100. { 99 } else { 100 }),
    );
    assert!(
        check(allocation_edit.clone()).is_err(),
        "level alone cannot bypass point budget"
    );
    allocation_edit.fields.clear();
    allocation_edit
        .fields
        .insert("level".into(), serde_json::json!(100));
    allocation_edit.attributes = Some(vec![1., 1., 300., 15.]);
    let (out, _) = check(allocation_edit.clone()).unwrap();
    let levelled = Session::from_bytes(s.path.clone(), out)
        .unwrap()
        .player(player.id)
        .unwrap();
    assert_eq!(levelled.level, 100.);
    assert_eq!(levelled.attributes, vec![1., 1., 300., 15.]);
    assert_eq!(
        levelled.secondary_classes, player.secondary_classes,
        "preserve real multi-class metadata"
    );
    if player.class2.is_none() {
        allocation_edit.fields.clear();
        allocation_edit.attributes = None;
        allocation_edit
            .fields
            .insert("class2".into(), serde_json::json!(1));
        assert!(
            check(allocation_edit).is_err(),
            "never replace a specialization list with a scalar"
        );
    }
    let mut fields = BTreeMap::new();
    fields.insert("age".into(), serde_json::json!(-5));
    let e = Edits {
        manager: None,
        league: vec![],
        club: None,
        resources: None,
        players: vec![PlayerEdit {
            actions: vec![],
            health: None,
            id: s.roster[0],
            fields,
            development: None,
            attributes: None,
            specialization: None,
            skills: None,
        }],
    };
    assert!(s.edited(&e).is_err());
}
#[test]
fn backup_export_and_stale_file_protection() {
    let Some(path) = corpus().into_iter().next() else {
        return;
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-saves");
    fs::create_dir_all(&root).unwrap();
    let copy = root.join("test_save");
    let original = fs::read(path).unwrap();
    fs::write(&copy, &original).unwrap();
    let s = Session::open(copy.clone()).unwrap();
    let e = Edits {
        manager: None,
        league: vec![],
        club: None,
        resources: Some(Resources {
            money: 42,
            glory: 1234,
            fans: 999,
        }),
        players: vec![],
    };
    let export = root.join("test_export");
    if export.exists() {
        fs::remove_file(&export).unwrap();
    }
    s.write(&e, &export, false).unwrap();
    assert_eq!(fs::read(&copy).unwrap(), original);
    assert_eq!(
        Session::open(export.clone())
            .unwrap()
            .snapshot()
            .unwrap()
            .resources
            .money,
        42
    );
    assert!(s.write(&e, &export, false).is_err());
    let result = s.write(&e, &copy, true).unwrap();
    assert_eq!(fs::read(result.backup.as_ref().unwrap()).unwrap(), original);
    assert_eq!(
        Session::open(copy.clone())
            .unwrap()
            .snapshot()
            .unwrap()
            .resources
            .glory,
        1234
    );
    assert!(s
        .write(&e, &copy, true)
        .unwrap_err()
        .contains("changed on disk"));
    for p in [copy, export, PathBuf::from(result.backup.unwrap())] {
        fs::remove_file(p).unwrap();
    }
}
#[test]
fn malformed_inputs_do_not_panic() {
    for n in 0..1000 {
        let b = vec![(n % 256) as u8; n];
        assert!(Save::parse(b).is_err());
    }
}

#[test]
fn tier_guards_and_empty_slot_records_survive_real_save_edits() {
    for path in corpus() {
        let session = Session::open(path.clone()).unwrap();
        for id in &session.roster {
            let p = session.player(*id).unwrap();
            for (key, value) in [
                ("class", serde_json::json!((p.class + 1.) % 4.)),
                ("class_star", serde_json::json!(99)),
                ("class2", serde_json::json!(15)),
            ] {
                let edit = Edits {
                    players: vec![PlayerEdit {
                        actions: vec![],
                        health: None,
                        id: *id,
                        fields: BTreeMap::from([(key.into(), value)]),
                        ..Default::default()
                    }],
                    ..Default::default()
                };
                assert!(session.edited(&edit).is_err(), "unsafe {key} edit accepted");
            }
        }
        let snap = session.snapshot().unwrap();
        let edits = Edits {
            players: snap
                .players
                .iter()
                .map(|p| PlayerEdit {
                    actions: vec![],
                    health: None,
                    id: p.id,
                    skills: Some(p.skills.clone()),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let (bytes, _) = session.edited(&edits).unwrap();
        let after = Session::from_bytes(path, bytes).unwrap();
        for p in &snap.players {
            let old = session.save.field(p.id, "skill").unwrap();
            let new = after.save.field(p.id, "skill").unwrap();
            if let (ftag_editor::format::Value::Map(a, _), ftag_editor::format::Value::Map(b, _)) = (
                session.save.value(old).unwrap(),
                after.save.value(new).unwrap(),
            ) {
                for (i, skill) in p.skills.iter().enumerate() {
                    if skill.id.is_empty() {
                        assert_eq!(
                            session.save.bytes[session.save.records[a[i] as usize].span.clone()],
                            after.save.bytes[after.save.records[b[i] as usize].span.clone()]
                        );
                    }
                }
            }
        }
    }
}
