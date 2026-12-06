//! Native load_replace's player cohort. External scene/support references and
//! match-event timestamps are committed by the enclosing two-team reload phase.
use crate::{
    field_player, field_projection, field_reload,
    format::Result,
    roster::{Capture, Identity, Runtime, Value},
};
use serde::Serialize;
use std::{cell::RefCell, rc::Rc};
type Man = Rc<RefCell<Identity>>;
pub struct Options<'a> {
    pub side: u8,
    pub time: f32,
    pub other_score: f32,
    pub weather: &'a str,
    pub genius_factor: f32,
    pub red_cards: u32,
}
#[derive(Debug, Serialize)]
pub struct Change {
    pub incoming: u32,
    pub outgoing: u32,
    pub incoming_manage: u32,
    pub outgoing_manage: u32,
    pub context: Option<String>,
    pub previous: Value,
    pub player: Value,
}
#[derive(Debug, Serialize)]
pub struct Cohort {
    pub effect: field_reload::ReloadEffect,
    pub players: Vec<crate::play_calculator::Footballer>,
    pub contacts: Vec<crate::discipline::Player>,
    pub changes: Vec<Change>,
    pub removed_manage: Vec<u32>,
    /// Old public field ID to the new player with the same stable link. This
    /// map must NOT retarget native numeric support/wall/patch-source slots:
    /// load_replace leaves those slots unchanged and explicitly remaps ball.
    pub references: Vec<(u32, Option<u32>)>,
}
fn number(v: f32) -> Value {
    Value::Number(v as f64)
}
fn rt(man: &Identity) -> Result<&Runtime> {
    man.runtime
        .as_ref()
        .ok_or_else(|| "Missing retained native player runtime".into())
}
fn rt_mut(man: &mut Identity) -> Result<&mut Runtime> {
    man.runtime
        .as_mut()
        .ok_or_else(|| "Missing retained native player runtime".into())
}
fn vector(v: &Value, key: &str) -> Result<[i32; 2]> {
    let Value::Vector(p) = v.required(key)? else {
        return Err(format!("Missing native cohort {key}"));
    };
    if p.len() != 2 || p.iter().any(|v| !v.is_finite() || v.fract() != 0.) {
        return Err(format!("Invalid native cohort {key}"));
    }
    Ok([p[0] as i32, p[1] as i32])
}
fn rows(v: &Value) -> Result<&[(String, Value)]> {
    match v {
        Value::Object(v) | Value::Table(v) => Ok(v),
        _ => Err("Expected native player-name selection".into()),
    }
}
/// ui.manager.teamList2.print_man_name after the caller has resolved any chat
/// alias to its campaign identity. A leading+ bypasses aliases in native code.
pub fn display_name(player: &Value, alias: Option<&str>) -> Result<String> {
    if player.member("team").is_none() {
        return rows(player)?
            .first()
            .ok_or("Empty native player-name selection")?
            .1
            .required("name")?
            .text()
            .map(str::to_string)
            .ok_or("Invalid selected native player name".into());
    }
    let name = player
        .required("name")?
        .text()
        .ok_or("Invalid native player name")?;
    if name.len() > 1 && name.starts_with('+') {
        return Ok(name[1..].to_string());
    }
    Ok(alias.unwrap_or(name).to_string())
}
fn predecessor(
    links: &Value,
    target: usize,
    active: &[Option<Man>],
    used: &[Option<Man>],
) -> Result<Option<Man>> {
    let Value::Vector(links) = links else {
        return Err("Missing native replacement link vector".into());
    };
    if links.len() % 2 != 0 {
        return Err("Invalid native replacement links".into());
    }
    let mut target = target;
    for pair in links.chunks_exact(2).rev() {
        if pair
            .iter()
            .any(|v| !v.is_finite() || v.fract() != 0. || *v < 0. || *v as usize >= active.len())
        {
            return Err("Invalid native replacement link identity".into());
        }
        let a = pair[0] as usize;
        let b = pair[1] as usize;
        let other = if b == target {
            a
        } else if a == target {
            b
        } else {
            continue;
        };
        if let Some(found) = active[other].as_ref().or(used[other].as_ref()) {
            return Ok(Some(found.clone()));
        }
        target = other;
    }
    Ok(None)
}
/// Rebuild the actual native cohort atomically. Requires the enclosing
/// load_changes saves/repair to have run, as in field_reload::load_with.
pub fn replace(roster: &mut Capture, o: Options<'_>) -> Result<Cohort> {
    if o.side > 1 || !o.other_score.is_finite() {
        return Err("Invalid native cohort options".into());
    }
    let mut next = roster.clone();
    let result = replace_inner(&mut next, o, false)?;
    *roster = next;
    Ok(result)
}
/// Fresh setup_team differs from load_replace: man_stat is created as an empty
/// typed array by setup_team_finish, after initial parameter loading. It must
/// not materialize a row for every campaign player during that initial load.
pub(crate) fn initialize(roster:&mut Capture,o:Options<'_>)->Result<Cohort> {
    if o.side>1 || o.time!=0. || o.red_cards!=0 || !o.other_score.is_finite()
        || !roster.active.is_empty() || !roster.changed.is_empty() || !roster.disabled.is_empty() {
        return Err("Fresh native cohort requires an empty initial field".into());
    }
    let mut next=roster.clone();
    // The caller owns the pristine preparation base. Preserve any already
    // materialized default rows there (e.g. retained planning checkpoints),
    // but do not create new rows merely to load initial player parameters.
    next.statistics.as_ref().ok_or("Missing initial native statistics schema")?;
    let result=replace_inner(&mut next,o,true)?;*roster=next;Ok(result)
}
fn replace_inner(next: &mut Capture, o: Options<'_>, fresh:bool) -> Result<Cohort> {
    let original = next.active.clone();
    let mut reload = next
        .reload
        .clone()
        .ok_or("Native reload metadata was not captured")?;
    let hard = next
        .formation_context
        .as_ref()
        .ok_or("Missing native cohort difficulty")?
        .global_hard;
    next.finalize_pending(o.time)?;
    let count = next.players.len();
    let stats = next
        .statistics
        .as_mut()
        .ok_or("Missing native cohort statistics")?;
    if !fresh {stats.players.resize(count, stats.template.clone());}
    let ball_link = if reload.ball_slot >= 0 {
        Some(
            next.active
                .get(reload.ball_slot as usize)
                .ok_or("Invalid native ball slot before reload")?
                .link_id,
        )
    } else {
        None
    };
    let mut active: Vec<Option<Man>> = vec![None; count];
    let mut used = active.clone();
    for man in &next.changed {
        let slot = used
            .get_mut(man.manage_id as usize)
            .ok_or("Invalid native changed identity")?;
        *slot = Some(Rc::new(RefCell::new(man.clone())));
    }
    let mut disabled: Vec<Man> = next
        .disabled
        .iter()
        .cloned()
        .map(|m| Rc::new(RefCell::new(m)))
        .collect();
    let mut effect = field_reload::ReloadEffect::default();
    for old in &next.active {
        let man = Rc::new(RefCell::new(old.clone()));
        if old.card == 2 || old.injured {
            let mut m = man.borrow_mut();
            m.start_position = None;
            rt_mut(&mut m)?.values.put("p0", Value::Null)?;
        }
        if old.card == 2 {
            effect.removed_card += 1;
            disabled.push(man.clone());
        }
        if old.injured {
            effect.removed_trauma += 1;
            disabled.push(man.clone());
        }
        let id = old.manage_id as usize;
        *active.get_mut(id).ok_or("Invalid native active identity")? = Some(man.clone());
        used[id] = Some(man);
    }
    let order = next.gather_order()?;
    reload.first_kicker_slot = field_reload::first_kicker(&next.players, &order)?;
    let links = next.replacement.required("link")?.clone();
    let names = reload
        .display_names
        .as_ref()
        .ok_or("Native incoming player names were not captured")?;
    if names.len() != count {
        return Err("Invalid native player-name count".into());
    }
    let team = Value::Object(
        reload
            .motivation
            .clone()
            .map(|m| vec![("motivation".into(), m)])
            .unwrap_or_default(),
    );
    let mut cohort: Vec<Man> = vec![];
    let mut changes: Vec<(Man, Man, Option<String>)> = vec![];
    // Native context is a function local: no reset occurs between iterations.
    let mut context: Option<String> = None;
    for (slot, id) in order.iter().copied().enumerate() {
        let campaign = &next.players[id];
        let public = o.side as u32 * 100 + slot as u32 + 1;
        let man = if let Some(man) = &active[id] {
            let man = man.clone();
            {
                let mut m = man.borrow_mut();
                m.field_id = public;
                let r = rt_mut(&mut m)?;
                r.values.put("id", number(slot as f32))?;
                field_player::load_position(&mut r.values, campaign, o.side)?;
            }
            man
        } else {
            effect.changed += 1;
            let mut values = field_player::create(slot, o.side)?;
            values.put("manage_id", number(id as f32))?;
            field_player::load_position(&mut values, campaign, o.side)?;
            field_player::load_motivation(&mut values, campaign, &team, hard)?;
            let prev = predecessor(&links, id, &active, &used)?;
            let (link, pos) = if let Some(prev) = &prev {
                let p = prev.borrow();
                let pos = rt(&p)?.values.required("p")?.clone();
                values.put("p", pos.clone())?;
                values.put("turn_p0", pos)?;
                if next.score - o.other_score >= 2. {
                    context = Some("happy".into());
                }
                if o.other_score - next.score >= 2. {
                    context = Some("sad".into());
                }
                if p.energy < 50. {
                    context = Some("tired".into());
                }
                if p.injured {
                    context = Some("trauma".into());
                }
                (p.link_id, p.position)
            } else {
                let pos = values.required("p0")?.clone();
                let at = vector(&values, "p0")?;
                values.put("p", pos)?;
                let link = reload.next_link_id;
                reload.next_link_id = link.checked_add(1).ok_or("Native link counter overflow")?;
                (link, at)
            };
            values.put("link_id", number(link as f32))?;
            let nation = campaign
                .required("nation")?
                .text()
                .ok_or("Invalid incoming nationality")?;
            let man = Rc::new(RefCell::new(Identity {
                field_id: public,
                manage_id: id as u32,
                link_id: link,
                card: 0,
                injured: false,
                energy: 0.,
                position: pos,
                start_position: None,
                class_exp: vec![],
                success_count: 0.,
                fake_parameters: None,
                runtime: Some(Runtime {
                    values:values.into(),
                    patches: vec![],
                    nation_definition: reload.nation_definitions.member(nation).cloned(),
                }),
            }));
            if let Some(prev) = prev {
                changes.push((man.clone(), prev, context.clone()));
            }
            man
        };
        let inherited = used[id].take().map(|old| old.borrow().clone());
        {
            let mut m = man.borrow_mut();
            if let Some(class) = campaign.selected_class()? {
                rt_mut(&mut m)?.values.put("class", Value::Text(class))?;
            }
            if let Some(old) = inherited {
                m.class_exp = old.class_exp.clone();
                m.success_count = old.success_count;
                let r = rt_mut(&mut m)?;
                r.values.put("class_exp", Value::Vector(old.class_exp))?;
                r.values.put("success_count", number(old.success_count))?;
            }
        }
        cohort.push(man);
    }
    let previous_keeper = cohort.iter().position(|m| {
        let m = m.borrow();
        m.runtime
            .as_ref()
            .and_then(|r| r.values.member("role"))
            .and_then(Value::text)
            == Some("gk")
    });
    for man in &cohort {
        let mut m = man.borrow_mut();
        let r = rt_mut(&mut m)?;
        let at = vector(&r.values, "p0")?;
        r.values.put(
            "role",
            Value::Text(field_reload::role(o.side as usize, at)?.into()),
        )?;
    }
    if let Some(first) = cohort.first() {
        let keeper = rt(&first.borrow())?.values.required("role")?.text() == Some("gk");
        if keeper {
            let old = rt(&first.borrow())?.values.required("p")?.clone();
            {
                let mut first = first.borrow_mut();
                let r = rt_mut(&mut first)?;
                let position=r.values.required("p0")?.clone();
                r.values.put("p",position)?;
            }
            if let Some(i) = previous_keeper {
                rt_mut(&mut cohort[i].borrow_mut())?.values.put("p", old)?;
            }
        }
    }
    for man in &cohort {
        let mut m = man.borrow_mut();
        let id = m.manage_id as usize;
        let campaign = &next.players[id];
        let r = rt_mut(&mut m)?;
        r.nation_definition = reload
            .nation_definitions
            .member(
                campaign
                    .required("nation")?
                    .text()
                    .ok_or("Invalid reloaded nationality")?,
            )
            .cloned();
        r.values.put(
            "name",
            Value::Text(
                names[id]
                    .as_ref()
                    .ok_or("Missing selected native player name")?
                    .clone(),
            ),
        )?;
        field_player::load_parameters(
            &mut r.values,
            campaign,
            if fresh {None}else{Some(&next.statistics.as_ref().unwrap().players[id])},
            field_player::Parameters {
                genius_factor: o.genius_factor,
                nation_definition: r.nation_definition.as_ref(),
                license_game: reload.license_game,
            },
        )?;
        field_player::update_physics(
            &mut r.values,
            o.weather,
            o.genius_factor,
            o.red_cards,
            &r.patches,
        )?;
    }
    for man in &cohort {
        let mut m = man.borrow_mut();
        let r = rt_mut(&mut m)?;
        field_player::update_goalkeeper(
            &mut r.values,
            o.weather,
            o.genius_factor,
            o.red_cards,
            &mut r.patches,
        )?;
    }
    let mut players = vec![];
    let mut contacts = vec![];
    for man in &cohort {
        let mut m = man.borrow_mut();
        let campaign = &next.players[m.manage_id as usize];
        let r = rt(&m)?;
        let recovery = campaign
            .member("trauma_recover")
            .map(Value::number)
            .transpose()?
            .unwrap_or(0.);
        let (p, n) = field_projection::project(
            &r.values,
            field_projection::Context {
                weather: o.weather,
                genius_factor: o.genius_factor,
                red_cards: o.red_cards,
                anger_rate: reload.anger_rate,
                recovery_days: recovery,
                wall: false,
                is_presser: false,
            },
            &r.patches,
        )?;
        m.position = n.position;
        m.start_position = n.start_position;
        m.energy = n.energy;
        m.card = n.card;
        m.injured = n.injured;
        // load_man_param clears fake_param in this installed build. Keep the
        // campaign-save mirror consistent instead of reviving old fake values.
        m.fake_parameters = None;
        if let Value::Vector(v) = rt(&m)?.values.required("class_exp")? {
            m.class_exp = v.clone();
        }
        players.push(p);
        contacts.push(n);
    }
    next.active = cohort.iter().map(|m| m.borrow().clone()).collect();
    next.disabled = disabled.iter().map(|m| m.borrow().clone()).collect();
    let mut removed_manage = vec![];
    next.changed = vec![];
    for (id, man) in used.into_iter().enumerate() {
        if let Some(man) = man {
            if active[id].is_some() {
                removed_manage.push(id as u32);
            }
            next.changed.push(man.borrow().clone());
        }
    }
    reload.ball_slot = ball_link
        .and_then(|link| next.active.iter().position(|m| m.link_id == link))
        .map(|i| i as i32)
        .unwrap_or_else(|| {
            if reload.ball_slot != -1 {
                reload.first_kicker_slot as i32
            } else {
                -1
            }
        });
    let references = original
        .iter()
        .map(|m| {
            (
                m.field_id,
                next.active
                    .iter()
                    .find(|n| n.link_id == m.link_id)
                    .map(|n| n.field_id),
            )
        })
        .collect();
    let changes = changes
        .into_iter()
        .map(|(man, prev, context)| {
            let m = man.borrow();
            let p = prev.borrow();
            Ok(Change {
                incoming: m.field_id,
                outgoing: p.field_id,
                incoming_manage: m.manage_id,
                outgoing_manage: p.manage_id,
                context,
                previous: rt(&p)?.values.as_value().clone(),
                player: rt(&m)?.values.as_value().clone(),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    next.reload = Some(reload);
    Ok(Cohort {
        effect,
        players,
        contacts,
        changes,
        removed_manage,
        references,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    fn obj(v: Vec<(&str, Value)>) -> Value {
        Value::Object(v.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }
    fn player(id: usize, class: usize, placement: [f32; 2]) -> Value {
        let (name, attr, skill, genius) = match id {
            0 => ("Keeper", [1., 2., 35., 60.], None, 1.),
            1 => (
                "Outgoing",
                [1., 80., 20., 2.],
                Some(("skill_far_pass", 2.)),
                3.,
            ),
            2 => (
                "+Incoming",
                [90., 1., 10., 12.],
                Some(("skill_cannon_kick", 3.)),
                4.,
            ),
            _ => (
                "Defender",
                [1., 1., 99., 30.],
                Some(("skill_roll_up", 1.)),
                2.,
            ),
        };
        obj(vec![
            ("team", number(0.)),
            ("name", Value::Text(name.into())),
            ("level", number(15.)),
            ("genius", number(genius)),
            ("look", Value::Null),
            (
                "nation",
                Value::Text(if id == 2 { "england" } else { "poland" }.into()),
            ),
            ("energy", number(93.)),
            ("class", number(class as f32)),
            ("class_star", number(2.)),
            ("param", Value::Vector(attr.to_vec())),
            ("placement", Value::Vector(placement.to_vec())),
            ("tree", obj(vec![("talent_bonus", number(1.))])),
            (
                "skill",
                obj(vec![
                    (
                        "",
                        skill
                            .map(|(id, level)| {
                                obj(vec![
                                    ("id", Value::Text(id.into())),
                                    ("level", number(level)),
                                ])
                            })
                            .unwrap_or(Value::Null),
                    ),
                    ("", Value::Null),
                ]),
            ),
            ("class_exp", Value::Vector(vec![0.; 13])),
        ])
    }
    fn identity(p: &Value, id: usize, slot: usize, link: u32) -> Identity {
        let mut v = field_player::create(slot, 0).unwrap();
        v.put("manage_id", number(id as f32)).unwrap();
        v.put("link_id", number(link as f32)).unwrap();
        v.put("name", Value::Text(display_name(p, None).unwrap()))
            .unwrap();
        field_player::load_position(&mut v, p, 0).unwrap();
        let at = vector(&v, "p0").unwrap();
        v.put("p", v.required("p0").unwrap().clone()).unwrap();
        v.put("turn_p0", v.required("p0").unwrap().clone()).unwrap();
        v.put(
            "role",
            Value::Text(field_reload::role(0, at).unwrap().into()),
        )
        .unwrap();
        field_player::load_parameters(
            &mut v,
            p,
            None,
            field_player::Parameters {
                genius_factor: 3.,
                nation_definition: None,
                license_game: false,
            },
        )
        .unwrap();
        let mut patches = vec![];
        field_player::update_physics(&mut v, "normal", 3., 0, &patches).unwrap();
        field_player::update_goalkeeper(&mut v, "normal", 3., 0, &mut patches).unwrap();
        Identity {
            field_id: slot as u32 + 1,
            manage_id: id as u32,
            link_id: link,
            card: 0,
            injured: false,
            energy: 93.,
            position: at,
            start_position: Some(at),
            class_exp: vec![0.; 13],
            success_count: 0.,
            fake_parameters: None,
            runtime: Some(Runtime {
                values: v.into(),
                patches,
                nation_definition: None,
            }),
        }
    }
    pub(crate) fn fixture() -> Capture {
        let players = vec![
            player(0, 0, [3., 0.]),
            player(1, 2, [3., 5.]),
            player(2, 3, [0., -1.]),
            player(3, 1, [0., -1.]),
        ];
        let names = players
            .iter()
            .map(|p| Some(display_name(p, None).unwrap()))
            .collect();
        let active = vec![
            identity(&players[0], 0, 0, 10),
            identity(&players[1], 1, 1, 31),
        ];
        let mut c = Capture {
            human: true,
            profile: true,
            local: true,
            automatic: false,
            top_club: false,
            limited_formation: Some(false),
            score: 0.,
            match_id: Some("amateur".into()),
            team_fields: vec![],
            players,
            replacement: obj(vec![
                ("required", number(0.)),
                ("loaded", number(0.)),
                ("change_left", number(3.)),
                ("link", Value::Vector(vec![])),
                ("backup", obj(vec![])),
            ]),
            active,
            changed: vec![],
            disabled: vec![],
            statistics: Some(crate::roster::Statistics {
                players: vec![Value::Null; 4],
                template: Value::Null,
                trace: obj(vec![]),
            }),
            nationality: Some(crate::roster::NationalityRules {
                minimum_native: None,
                formation_enabled: Some(false),
            }),
            formation_context: Some(crate::roster::FormationContext {
                global_hard: false,
                repair_hard: false,
                nation_universal: false,
                nation_intercept: false,
            }),
            reload: Some(crate::roster::ReloadState {
                next_link_id: 32,
                ball_slot: 1,
                first_kicker_slot: 1,
                license_game: false,
                anger_rate: 50.,
                motivation: Some(obj(vec![
                    ("id", Value::Text("important".into())),
                    ("level", number(1.)),
                ])),
                nation_definitions: obj(vec![("england", obj(vec![("universal", Value::Null)]))]),
                display_names: Some(names),
            }),
        };
        c.save_replacement_backup(0.).unwrap();
        c
    }
    fn options() -> Options<'static> {
        Options {
            side: 0,
            time: 0.2,
            other_score: 0.,
            weather: "normal",
            genius_factor: 3.,
            red_cards: 0,
        }
    }
    #[test]
    fn unchanged_reload_reuses_own_runtime_and_does_not_accumulate_bonuses() {
        let mut c = fixture();
        let first = replace(&mut c, options()).unwrap();
        assert_eq!(first.effect.changed, 0);
        assert!(first.changes.is_empty());
        assert!(first.removed_manage.is_empty());
        assert_eq!(first.references, vec![(1, Some(1)), (2, Some(2))]);
        assert_eq!(c.reload.as_ref().unwrap().next_link_id, 32);
        assert_eq!(c.reload.as_ref().unwrap().ball_slot, 1);
        let before = serde_json::to_value(&c).unwrap();
        let second = replace(&mut c, options()).unwrap();
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
        assert_eq!(
            serde_json::to_value(&first.players).unwrap(),
            serde_json::to_value(&second.players).unwrap()
        );
    }
    #[test]
    fn actual_substitution_keeps_link_and_current_tile_but_gets_own_attributes_and_status() {
        let mut c = fixture();
        let out = &mut c.active[1];
        out.position = [7, 3];
        out.energy = 35.;
        out.card = 1;
        let r = out.runtime.as_mut().unwrap();
        r.values.put("p", Value::Vector(vec![7., 3.])).unwrap();
        r.values.put("energy", number(35.)).unwrap();
        r.values.put("card", number(1.)).unwrap();
        r.values.put("on", number(0.)).unwrap();
        r.values.put("card0", number(42.)).unwrap();
        c.insert_replacement(1, 2, None, false).unwrap();
        c.save_replacement_backup(0.2).unwrap();
        let result = replace(&mut c, options()).unwrap();
        assert_eq!(result.effect.changed, 1);
        assert_eq!(result.removed_manage, vec![1]);
        assert_eq!(c.active[1].manage_id, 2);
        assert_eq!(c.changed[0].manage_id, 1);
        assert_eq!(c.active[1].link_id, 31);
        assert_eq!(c.active[1].position, [7, 3]);
        assert_eq!(c.active[1].start_position, Some([5, 3]));
        assert_eq!(c.reload.as_ref().unwrap().next_link_id, 32);
        let p = &result.players[1];
        let n = &result.contacts[1];
        assert_eq!(p.name, "Incoming");
        assert_eq!(p.class, "FW");
        assert_eq!(p.abilities.get("skill_cannon_kick"), Some(&3));
        assert!(!p.abilities.contains_key("skill_far_pass"));
        assert_eq!(p.giftedness, 4);
        assert_eq!(
            n.base_attributes.unwrap(),
            [90f32, 1., 10., 12.].map(|v| (v / 100.) as f64 * 100.)
        );
        assert_eq!(n.card, 0);
        assert!(!n.unavailable);
        assert_eq!(n.card_risk, 0.);
        assert_eq!(n.sporting_anger.as_ref().unwrap().duration_bonus, 2);
        assert_eq!(result.changes[0].context.as_deref(), Some("tired"));
        assert_eq!(
            vector(&rt(&c.active[1]).unwrap().values, "turn_p0").unwrap(),
            [7, 3]
        );
        assert_eq!(
            c.players[1].member("replace").and_then(Value::text),
            Some("del")
        );
        assert!(c.players[2].member("replace").is_none());
    }
    #[test]
    fn formation_reorder_moves_the_previous_keeper_and_preserves_ball_link() {
        let mut c = fixture();
        c.players[0]
            .put("placement", Value::Vector(vec![3., 5.]))
            .unwrap();
        c.players[1]
            .put("placement", Value::Vector(vec![3., 0.]))
            .unwrap();
        let result = replace(&mut c, options()).unwrap();
        assert_eq!(result.effect.changed, 0);
        assert_eq!(
            c.active.iter().map(|p| p.manage_id).collect::<Vec<_>>(),
            vec![1, 0]
        );
        assert_eq!(c.active[0].position, [0, 3]);
        assert_eq!(c.active[1].position, [5, 3]);
        assert_eq!(result.contacts[0].role.as_deref(), Some("gk"));
        assert_eq!(result.references, vec![(1, Some(2)), (2, Some(1))]);
        assert_eq!(c.reload.as_ref().unwrap().ball_slot, 0);
        assert!(!result.contacts[1]
            .native_patches
            .as_ref()
            .unwrap()
            .iter()
            .any(|p| p.id == "class_bonus_gk"));
    }
    #[test]
    fn red_and_injured_player_is_appended_twice_and_ball_falls_back_to_first_kicker() {
        let mut c = fixture();
        c.active[1].card = 2;
        c.active[1].injured = true;
        c.players[1]
            .put("placement", Value::Vector(vec![0., -1.]))
            .unwrap();
        let result = replace(&mut c, options()).unwrap();
        assert_eq!(
            (result.effect.removed_card, result.effect.removed_trauma),
            (1, 1)
        );
        assert_eq!(c.disabled.len(), 2);
        assert_eq!(c.disabled[0].manage_id, 1);
        assert!(c.disabled.iter().all(|m| m.start_position.is_none()));
        assert_eq!(result.removed_manage, vec![1]);
        assert_eq!(c.reload.as_ref().unwrap().ball_slot, 0);
        assert_eq!(result.references, vec![(1, Some(1)), (2, None)]);
    }
    #[test]
    fn unlinked_incoming_allocates_a_new_link_and_late_error_rolls_back_everything() {
        let mut c = fixture();
        c.players[2]
            .put("placement", Value::Vector(vec![5., 8.]))
            .unwrap();
        let result = replace(&mut c, options()).unwrap();
        assert_eq!(result.effect.changed, 1);
        assert_eq!(c.active[2].link_id, 32);
        assert_eq!(c.reload.as_ref().unwrap().next_link_id, 33);
        assert_eq!(
            rt(&c.active[2])
                .unwrap()
                .values
                .required("turn_p0")
                .unwrap(),
            &Value::Null
        );
        let mut bad = fixture();
        bad.players[2]
            .put("placement", Value::Vector(vec![5., 8.]))
            .unwrap();
        bad.players[2].put("genius", number(99.)).unwrap();
        let before = serde_json::to_value(&bad).unwrap();
        assert!(replace(&mut bad, options()).is_err());
        assert_eq!(serde_json::to_value(&bad).unwrap(), before);
    }
    #[test]
    fn returning_campaign_player_keeps_own_success_and_xp_but_is_created_afresh() {
        let mut c = fixture();
        let mut old_campaign = c.players[2].clone();
        old_campaign
            .put("placement", Value::Vector(vec![5., 8.]))
            .unwrap();
        let mut historical = identity(&old_campaign, 2, 4, 77);
        historical.success_count = 9.;
        historical.class_exp = vec![0.75; 13];
        historical
            .runtime
            .as_mut()
            .unwrap()
            .values
            .put("class_exp", Value::Vector(vec![0.75; 13]))
            .unwrap();
        historical
            .runtime
            .as_mut()
            .unwrap()
            .values
            .put("success_count", number(9.))
            .unwrap();
        historical
            .runtime
            .as_mut()
            .unwrap()
            .values
            .put("on", number(0.))
            .unwrap();
        c.changed.push(historical);
        c.players[2]
            .put("placement", Value::Vector(vec![5., 8.]))
            .unwrap();
        let result = replace(&mut c, options()).unwrap();
        assert_eq!(result.effect.changed, 1);
        assert_eq!(c.active[2].manage_id, 2);
        assert_eq!(c.active[2].success_count, 9.);
        assert_eq!(c.active[2].class_exp, vec![0.75; 13]);
        assert_eq!(c.active[2].link_id, 32);
        assert!(!result.contacts[2].unavailable);
        assert!(c.changed.is_empty());
        assert!(result.removed_manage.is_empty());
    }
    #[test]
    fn missing_campaign_placement_rolls_back_finalization_and_stat_resize() {
        let mut c = fixture();
        c.players.push(Value::Null);
        c.reload
            .as_mut()
            .unwrap()
            .display_names
            .as_mut()
            .unwrap()
            .push(None);
        c.save_replacement_backup(0.2).unwrap();
        let before = serde_json::to_value(&c).unwrap();
        assert!(replace(&mut c, options()).is_err());
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
    #[test]
    fn name_format_follows_selection_prefix_and_alias_precedence() {
        let p = player(2, 3, [0., -1.]);
        assert_eq!(display_name(&p, Some("Alias")).unwrap(), "Incoming");
        assert_eq!(
            display_name(&obj(vec![("", p)]), None).unwrap(),
            "+Incoming"
        );
        let p = player(1, 2, [3., 5.]);
        assert_eq!(display_name(&p, Some("Alias")).unwrap(), "Alias");
        let selected = obj(vec![("", p)]);
        assert_eq!(display_name(&selected, None).unwrap(), "Outgoing");
    }
    #[test]
    fn reused_player_does_not_retain_fake_parameters_cleared_by_native_loader() {
        let mut c = fixture();
        c.active[1].fake_parameters = Some(crate::roster::FakeParameters {
            attributes: vec![9.; 4],
            giftedness: 5.,
        });
        c.active[1]
            .runtime
            .as_mut()
            .unwrap()
            .values
            .put("fake_param", obj(vec![("old", number(1.))]))
            .unwrap();
        let result = replace(&mut c, options()).unwrap();
        assert!(c.active[1].fake_parameters.is_none());
        assert_eq!(
            rt(&c.active[1])
                .unwrap()
                .values
                .required("fake_param")
                .unwrap(),
            &Value::Null
        );
        assert_eq!(result.players[1].giftedness, 3);
    }
    #[test]
    fn pending_link_chain_reaches_original_field_object() {
        let mut c = fixture();
        c.insert_replacement(1, 2, None, false).unwrap();
        c.insert_replacement(2, 3, None, false).unwrap();
        c.save_replacement_backup(0.2).unwrap();
        let result = replace(&mut c, options()).unwrap();
        assert_eq!(c.active[1].manage_id, 3);
        assert_eq!(c.active[1].link_id, 31);
        assert_eq!(result.changes[0].outgoing_manage, 1);
        assert_eq!(result.removed_manage, vec![1]);
        assert_eq!(c.reload.as_ref().unwrap().next_link_id, 32);
        assert_eq!(result.players[1].abilities.get("skill_roll_up"), Some(&1));
        assert!(!result.players[1].abilities.contains_key("skill_far_pass"));
    }
    #[test]
    fn native_context_local_is_retained_between_two_incoming_players() {
        let mut c = fixture();
        c.players[3]
            .put("placement", Value::Vector(vec![5., 8.]))
            .unwrap();
        c.active.push(identity(&c.players[3], 3, 2, 44));
        c.players.push(player(4, 1, [0., -1.]));
        c.statistics.as_mut().unwrap().players.push(Value::Null);
        let reload = c.reload.as_mut().unwrap();
        reload.next_link_id = 45;
        reload
            .display_names
            .as_mut()
            .unwrap()
            .push(Some("Defender".into()));
        c.active[1].energy = 35.;
        c.active[1]
            .runtime
            .as_mut()
            .unwrap()
            .values
            .put("energy", number(35.))
            .unwrap();
        c.insert_replacement(1, 2, None, false).unwrap();
        c.insert_replacement(3, 4, None, false).unwrap();
        c.save_replacement_backup(0.2).unwrap();
        let result = replace(&mut c, options()).unwrap();
        assert_eq!(result.changes.len(), 2);
        assert_eq!(result.changes[0].context.as_deref(), Some("tired"));
        assert_eq!(result.changes[1].context.as_deref(), Some("tired"));
        assert_eq!(
            c.active.iter().map(|m| m.manage_id).collect::<Vec<_>>(),
            vec![0, 2, 4]
        );
        assert_eq!(c.reload.as_ref().unwrap().next_link_id, 45);
    }
}
