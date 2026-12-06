//! Reversible, isolated board used by the installed AI's trace module.
//! Object identity is a stable player index; moving a player never clones its
//! identity. These projections do not execute game actions or consume RNG.
use crate::{format::Result, roster::Value};
use serde::{Deserialize, Serialize};

const ATTRIBUTES: [&str; 4] = ["prec", "pass", "atak", "cont"];
#[cfg(not(feature="native-map-cow"))]
pub type SharedValues=Value;
/// Share untouched native board player data. A mutation
/// detaches this player's values, preserving independently projected boards.
#[cfg(feature="native-map-cow")]
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
#[serde(transparent)]
pub struct SharedValues(std::sync::Arc<Value>);
#[cfg(all(test,feature="native-map-cow"))]
impl SharedValues {
    pub(crate) fn shares_storage_with(&self,other:&Self)->bool {std::sync::Arc::ptr_eq(&self.0,&other.0)}
}
#[cfg(feature="native-map-cow")]
impl From<Value> for SharedValues {
    fn from(value:Value)->Self {Self(std::sync::Arc::new(value))}
}
#[cfg(feature="native-map-cow")]
impl std::ops::Deref for SharedValues {
    type Target=Value;
    fn deref(&self)->&Value {&self.0}
}
#[cfg(feature="native-map-cow")]
impl std::ops::DerefMut for SharedValues {
    fn deref_mut(&mut self)->&mut Value {std::sync::Arc::make_mut(&mut self.0)}
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Man {
    pub field_id: u32,
    pub values: SharedValues,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature="native-map-cow")]
    #[test]
    fn shared_board_values_detach_on_mutation_and_keep_serialization() {
        let original=sample();let before=serde_json::to_value(&original).unwrap();
        let mut projected=original.clone();
        projected.initialize(&[]).unwrap();
        assert!(std::sync::Arc::ptr_eq(&original.players[0].values.0,&projected.players[0].values.0));
        set_position(&mut projected.players[0].values,[5,4]).unwrap();
        assert!(!std::sync::Arc::ptr_eq(&original.players[0].values.0,&projected.players[0].values.0));
        assert!(std::sync::Arc::ptr_eq(&original.players[1].values.0,&projected.players[1].values.0));
        assert_eq!(position(&original.players[0].values).unwrap(),[3,3]);
        assert_eq!(position(&projected.players[0].values).unwrap(),[5,4]);
        assert_eq!(serde_json::to_value(&original).unwrap(),before);
        let restored:Map=serde_json::from_value(before.clone()).unwrap();
        assert_eq!(serde_json::to_value(restored).unwrap(),before);
        let mut zeros=Map::new(vec![man(0,0,[0,3],false)],0).unwrap();
        zeros.players[0].values.put("p",Value::Vector(vec![-0.,3.])).unwrap();
        zeros.players[0].values.put("on",Value::Number(-0.)).unwrap();
        zeros.load_backup().unwrap();
        let Value::Vector(p)=zeros.players[0].values.required("p").unwrap() else {panic!()};
        assert_eq!(p[0].to_bits(),0f32.to_bits());
        let Value::Number(on)=zeros.players[0].values.required("on").unwrap() else {panic!()};
        assert_eq!(on.to_bits(),0f64.to_bits());
    }
    fn man(team: u8, slot: usize, p: [i32; 2], on: bool) -> Man {
        let mut values = crate::field_player::create(slot, team).unwrap();
        set_position(&mut values, p).unwrap();
        values
            .put("on", Value::Number(f32::from(on) as f64))
            .unwrap();
        values.put("class", Value::Text("cm".into())).unwrap();
        for (key, v) in ATTRIBUTES.iter().zip([1., 2., 3., 4.]) {
            values
                .member_mut("param")
                .unwrap()
                .put(key, Value::Number(v))
                .unwrap();
        }
        Man {
            field_id: team as u32 * 100 + slot as u32 + 1,
            values: values.into(),
        }
    }
    fn sample() -> Map {
        Map::new(
            vec![
                man(0, 0, [3, 3], true),
                man(0, 1, [4, 3], true),
                man(1, 0, [8, 3], true),
            ],
            0,
        )
        .unwrap()
    }
    #[test]
    fn replayed_patch_metadata_reaches_native_ai_luck_pressing_and_shot_checks() {
        let mut input = crate::native_ai_forecast::tests::projected();
        let id = input
            .scene
            .players
            .iter()
            .find(|p| p.team == 0 && p.class != "G")
            .unwrap()
            .id;
        let state = input.contact_context.players.get_mut(&id).unwrap();
        state.luck_bonus = 1;
        state.native_patches = Some(vec![
            crate::match_attributes::Patch {
                id: "luck".into(),
                action_age: Some(4),
                modeled: true,
                ..Default::default()
            },
            crate::match_attributes::Patch {
                id: "pressing_target".into(),
                modeled: true,
                ..Default::default()
            },
            crate::match_attributes::Patch {
                id: "lofted_pass".into(),
                action_age: Some(2),
                modeled: true,
                ..Default::default()
            },
        ]);
        let original = serde_json::to_value(&input.contact_context).unwrap();
        let mut map = Map::from_match(&input.scene, &input.contact_context, 0).unwrap();
        let actor = map.players.iter().position(|p| p.field_id == id).unwrap();
        assert!(crate::native_ai_skill::luck(&map, actor, 3.).unwrap());
        assert!(!crate::native_ai_skill::luck(&map, actor, 4.).unwrap());
        let capture = crate::native_ai_capture::Context::from_match(&map, &input.contact_context)
            .unwrap()
            .unwrap();
        let candidate = crate::native_ai_capture::Candidate {
            action: crate::native_ai_capture::Action::HardTackle,
            origin: crate::native_ai_capture::Origin {
                p0: position(&map.players[actor].values).unwrap(),
                p1: capture.ball_position,
                offset: false,
            },
            chance: 1.,
            bonus: 0.,
            free: 0.,
        };
        let mut trace = map.clone();
        assert!(
            crate::native_ai_capture::trace(&mut trace, candidate, actor, 3., &capture, None)
                .unwrap()
                .chance
                >= 0.
        );
        assert_eq!(
            crate::native_ai_capture::trace(&mut map.clone(), candidate, actor, 4., &capture, None)
                .unwrap()
                .chance,
            -1.
        );
        assert!(crate::native_ai_movement::enumerate_basic(
            &map,
            actor,
            crate::native_ai_movement::BasicAction::CarryBall,
            0
        )
        .unwrap()
        .is_empty());
        let p0 = position(&map.players[actor].values).unwrap();
        let shot = crate::native_ai_flight::Shot {
            action: crate::native_ai_flight::Action::Precision,
            p0,
            p1: [11, 3],
            free_kick: false,
        };
        let estimate = crate::native_ai_flight::trace_shot(
            &mut map,
            shot,
            actor,
            1.,
            &crate::native_ai_flight::Context::default(),
        )
        .unwrap();
        assert_eq!(estimate.chance, -1.);
        assert_eq!(
            serde_json::to_value(&input.contact_context).unwrap(),
            original
        );
    }
    #[test]
    fn projected_chain_and_partial_revert_restore_the_exact_players_and_cells() {
        let mut map = sample();
        let original = serde_json::to_value(&map).unwrap();
        map.queue(Move::new(0, [3, 3], [3, 4], true)).unwrap();
        map.update().unwrap();
        map.queue(Move::new(0, [3, 4], [5, 4], true)).unwrap();
        map.queue(Move::new(1, [4, 3], [4, 2], false)).unwrap();
        map.update().unwrap();
        assert_eq!(map.applied, 3);
        assert_eq!(map.at([5, 4]), Some(0));
        assert_eq!(map.at([3, 3]), None);
        assert!(!map.players[1].values.required("on").unwrap().truthy());
        map.revert(Some(2)).unwrap();
        assert_eq!(position(&map.players[0].values).unwrap(), [3, 4]);
        assert_eq!(map.at([4, 3]), Some(1));
        assert!(map.players[1].values.required("on").unwrap().truthy());
        map.revert(None).unwrap();
        assert_eq!(serde_json::to_value(&map).unwrap(), original);
    }
    #[test]
    fn capture_undo_does_not_erase_the_next_occupant_of_a_shared_square() {
        let mut map = sample();
        map.queue(Move::new(1, [4, 3], [4, -1], false)).unwrap();
        map.queue(Move::new(0, [3, 3], [4, 3], true)).unwrap();
        map.update().unwrap();
        assert_eq!(map.at([4, 3]), Some(0));
        map.revert(Some(1)).unwrap();
        assert_eq!(map.at([4, 3]), None);
        map.revert(None).unwrap();
        assert_eq!(map.at([4, 3]), Some(1));
        assert_eq!(map.at([3, 3]), Some(0));
    }
    #[test]
    fn unavailable_players_remain_on_map_and_are_not_reenabled_by_undo() {
        let mut map = Map::new(vec![man(0, 0, [3, 3], false)], 0).unwrap();
        assert_eq!(map.at([3, 3]), Some(0));
        map.queue(Move::new(0, [3, 3], [4, 3], false)).unwrap();
        map.update().unwrap();
        assert_eq!(map.moves[0].on, 0);
        map.revert(None).unwrap();
        assert!(!map.players[0].values.required("on").unwrap().truthy());
    }
    #[test]
    fn flank_projection_matches_reload_scaling_and_undo_uses_saved_floats() {
        for team in 0..2 {
            let inside = (0..12)
                .flat_map(|x| (0..7).map(move |y| [x, y]))
                .find(|p| crate::match_attributes::strong_flank_zone("cm", team, *p))
                .unwrap();
            let outside = (1..11)
                .flat_map(|x| (0..7).map(move |y| [x, y]))
                .find(|p| !crate::match_attributes::strong_flank_zone("cm", team, *p))
                .unwrap();
            let mut m = man(team, 0, outside, true);
            m.values
                .member_mut("nation_skill")
                .unwrap()
                .put("strong_flank", Value::Number(1.))
                .unwrap();
            let original = m.values.clone();
            let mut map = Map::new(vec![m], team).unwrap();
            map.queue(Move::new(0, outside, inside, true)).unwrap();
            map.update().unwrap();
            let expected =
                [1., 2., 3., 4.].map(|v| v * crate::match_attributes::strong_flank_factor());
            assert_eq!(attributes(&map.players[0].values).unwrap(), expected);
            map.queue(Move::new(0, inside, outside, true)).unwrap();
            map.update().unwrap();
            assert_eq!(
                attributes(&map.players[0].values).unwrap(),
                expected.map(|v| v / crate::match_attributes::strong_flank_factor())
            );
            map.revert(None).unwrap();
            assert_eq!(map.players[0].values, original);
        }
    }
    #[test]
    fn move_undo_restores_callback_skill_snapshots_and_discards_unapplied_suffix() {
        let mut map = sample();
        let before = map.players[0].values.clone();
        let mut movement = Move::new(0, [3, 3], [3, 4], true);
        movement.skill0 = Some(Value::Number(0.));
        movement.skill_init0 = Some(Value::Number(0.));
        map.players[0]
            .values
            .put("action_skill", Value::Number(2.))
            .unwrap();
        map.players[0]
            .values
            .put("action_skill_init", Value::Number(3.))
            .unwrap();
        map.queue(movement).unwrap();
        map.update().unwrap();
        map.queue(Move::new(0, [3, 4], [4, 4], true)).unwrap();
        map.revert(Some(0)).unwrap();
        assert_eq!(map.moves.len(), 1);
        map.revert(None).unwrap();
        assert_eq!(map.players[0].values, before);
    }
    #[test]
    fn native_occupancy_order_and_removed_wall_squares_are_preserved() {
        let mut map = Map::new(vec![man(0, 0, [4, 3], true), man(1, 0, [4, 3], true)], 0).unwrap();
        assert_eq!(map.at([4, 3]), Some(1));
        map.initialize(&[[4, 3]]).unwrap();
        assert_eq!(map.at([4, 3]), None);
        assert!(Map::new(vec![man(1, 0, [4, 3], true), man(0, 0, [3, 3], true)], 0).is_err());
    }
    #[test]
    fn sweeper_trace_is_mirrored_reversible_and_checks_six_tile_boundary() {
        for team in 0..2 {
            let p0 = [if team == 0 { 1 } else { 10 }, 3];
            let mut sw = man(team, 0, p0, true);
            sw.values.put("class", Value::Text("sw".into())).unwrap();
            let mut map = Map::new(vec![sw], 1 - team).unwrap();
            let before = serde_json::to_value(&map).unwrap();
            assert_eq!(map.opposing_sweeper().unwrap(), Some(0));
            assert_eq!(
                map.trace_sweeper(0, [if team == 0 { 6 } else { 5 }, 1])
                    .unwrap(),
                0
            );
            assert_eq!(
                map.trace_sweeper(0, [if team == 0 { 5 } else { 6 }, 1])
                    .unwrap(),
                1
            );
            assert_eq!(
                position(&map.players[0].values).unwrap(),
                p0,
                "projection is queued"
            );
            map.update().unwrap();
            assert_eq!(position(&map.players[0].values).unwrap(), [p0[0], 2]);
            assert_eq!(
                map.trace_sweeper(0, [p0[0], 0]).unwrap(),
                0,
                "cannot leave bonus zone"
            );
            map.revert(None).unwrap();
            assert_eq!(serde_json::to_value(&map).unwrap(), before);
        }
    }
    #[test]
    fn unavailable_second_sweeper_still_suppresses_reaction_and_occupants_block_it() {
        let mut sw = man(1, 0, [10, 3], true);
        sw.values.put("class", Value::Text("sw".into())).unwrap();
        let mut other = man(1, 1, [10, 4], false);
        other.values.put("class", Value::Text("sw".into())).unwrap();
        let map = Map::new(vec![sw.clone(), other], 0).unwrap();
        assert_eq!(map.opposing_sweeper().unwrap(), None);
        let mut map = Map::new(vec![sw, man(1, 1, [10, 2], false)], 0).unwrap();
        assert_eq!(map.opposing_sweeper().unwrap(), Some(0));
        assert_eq!(map.trace_sweeper(0, [8, 0]).unwrap(), 0);
    }
    #[test]
    fn reinitialization_retains_wall_removal_and_uses_restored_reserve_positions() {
        let mut map = sample();
        map.wall_squares.push([8, 3]);
        map.queue(Move::new(0, [3, 3], [3, 4], true)).unwrap();
        map.update().unwrap();
        map.initialize_reserved(&[0]).unwrap();
        assert_eq!(map.reserves, [0]);
        assert_eq!(position(&map.players[0].values).unwrap(), [3, 3]);
        assert_eq!(map.at([3, 3]), None);
        assert_eq!(map.at([3, 4]), None);
        assert_eq!(map.at([8, 3]), None);
        assert_eq!(map.at([4, 3]), Some(1));
        map.initialize(&[]).unwrap();
        assert!(map.reserves.is_empty());
        assert_eq!(map.at([3, 3]), Some(0));
        assert_eq!(map.at([8, 3]), None);
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Move {
    pub player: usize,
    pub p0: [i32; 2],
    pub p1: [i32; 2],
    /// Native move.on: zero requests disabling; -1 records that disabling
    /// actually occurred and therefore must be undone by revert_map.
    pub on: i8,
    pub param0: Option<[f32; 4]>,
    pub skill0: Option<Value>,
    pub skill_init0: Option<Value>,
}
impl Move {
    pub fn new(player: usize, p0: [i32; 2], p1: [i32; 2], on: bool) -> Self {
        Self {
            player,
            p0,
            p1,
            on: i8::from(on),
            param0: None,
            skill0: None,
            skill_init0: None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Refresh {
    pub weather: String,
    pub genius_factor: f32,
    pub red_cards: [u32; 2],
    /// One ordered patch list for each entry in Map.players.
    pub patches: Vec<Vec<crate::match_attributes::Patch>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Map {
    pub players: Vec<Man>,
    /// Own players first, then opponents, in each native team's list order.
    pub own_team: u8,
    pub cells: [[Option<usize>; 7]; 12],
    pub moves: Vec<Move>,
    /// Number applied; native base.move_i is this minus one.
    pub applied: usize,
    /// First native breach-wall square for each team, removed on every init.
    pub wall_squares: Vec<[i32; 2]>,
    /// base.move_reserve retains player identity independently of occupancy.
    pub reserves: Vec<usize>,
    /// Environment required by native callbacks which run update_man on a copy.
    #[serde(default)]
    pub refresh: Option<Refresh>,
    backup: Vec<([i32; 2], Value)>,
}
pub(crate) fn position(values: &Value) -> Result<[i32; 2]> {
    match values.required("p")? {
        Value::Vector(v)
            if v.len() == 2
                && v.iter()
                    .all(|n| n.is_finite() && n.fract() == 0. && n.abs() <= 4096.) =>
        {
            Ok([v[0] as i32, v[1] as i32])
        }
        _ => Err("Invalid native AI player position".into()),
    }
}
fn in_field([x, y]: [i32; 2]) -> bool {
    (0..12).contains(&x) && (0..7).contains(&y)
}
fn set_position(values: &mut Value, p: [i32; 2]) -> Result<()> {
    values.put("p", Value::Vector(p.map(|n| n as f32).to_vec()))
}
pub(crate) fn attributes(values: &Value) -> Result<[f32; 4]> {
    let p = values.required("param")?;
    let mut ret = [0.; 4];
    for (i, key) in ATTRIBUTES.iter().enumerate() {
        ret[i] = p.required(key)?.number()?;
    }
    Ok(ret)
}
fn set_attributes(values: &mut Value, attrs: [f32; 4]) -> Result<()> {
    let p = values
        .member_mut("param")
        .ok_or("Missing native AI attributes")?;
    for (key, v) in ATTRIBUTES.iter().zip(attrs) {
        p.put(key, Value::Number(v as f64))?;
    }
    Ok(())
}
impl Map {
    pub fn new(players: Vec<Man>, own_team: u8) -> Result<Self> {
        if own_team > 1 || players.len() > 22 {
            return Err("Invalid native AI map teams".into());
        }
        let mut ids = std::collections::BTreeSet::new();
        let mut backup = vec![];
        let mut enemy_started = false;
        for man in &players {
            let team = man.values.required("team")?.number()?;
            if ![0., 1.].contains(&team)
                || man.field_id / 100 != team as u32
                || !(1..=11).contains(&(man.field_id % 100))
                || !ids.insert(man.field_id)
            {
                return Err("Invalid native AI map player identity".into());
            }
            if team as u8 != own_team {
                enemy_started = true;
            } else if enemy_started {
                return Err("Native AI map must preserve team list order".into());
            }
            let p = position(&man.values)?;
            if !(0..12).contains(&p[0]) {
                return Err("Native AI player outside board width".into());
            }
            attributes(&man.values)?;
            man.values
                .required("class")?
                .text()
                .ok_or("Invalid native AI player class")?;
            let on = man.values.required("on")?.clone();
            on.number()?;
            backup.push((p, on));
        }
        let mut map = Self {
            players,
            own_team,
            cells: [[None; 7]; 12],
            moves: vec![],
            applied: 0,
            wall_squares: vec![],
            reserves: vec![],
            refresh: None,
            backup,
        };
        map.initialize(&[])?;
        Ok(map)
    }
    /// Import the replay's current field cohort, synchronizing retained runtime
    /// values on a private copy first. No captured match objects are borrowed.
    pub fn from_match(
        scene: &crate::play_calculator::Scene,
        context: &crate::discipline::Captured,
        own_team: u8,
    ) -> Result<Self> {
        if own_team > 1 {
            return Err("Invalid native AI map team".into());
        }
        let mut captured = context.clone();
        captured.synchronize_roster(scene)?;
        let mut players = vec![];
        for team in [own_team, 1 - own_team] {
            let roster = captured.restarts[team as usize]
                .roster
                .as_ref()
                .ok_or("Missing native AI map roster")?;
            for man in &roster.active {
                let runtime = man
                    .runtime
                    .as_ref()
                    .ok_or("Missing native AI map runtime")?;
                let mut values = runtime.values.clone();
                // Captures omit callback-bearing patch objects. AI traces still
                // read ids/lifetimes for anger, pressing and lofted-pass limits.
                // Restore only that metadata on this isolated policy board.
                values.put(
                    "patch",
                    Value::Object(
                        runtime
                            .patches
                            .iter()
                            .map(|patch| {
                                let mut fields = vec![("id".into(), Value::Text(patch.id.clone()))];
                                if let Some(age) = patch.action_age {
                                    fields.push(("action_age".into(), Value::Number(age as f64)));
                                }
                                (String::new(), Value::Object(fields))
                            })
                            .collect(),
                    ),
                )?;
                players.push(Man {
                    field_id: man.field_id,
                    values: values.into(),
                });
            }
        }
        let mut map = Self::new(players, own_team)?;
        let mut patches = vec![];
        for man in &map.players {
            let identity = captured.restarts[(man.field_id / 100) as usize]
                .roster
                .as_ref()
                .and_then(|r| r.active.iter().find(|p| p.field_id == man.field_id))
                .ok_or("Missing native AI refresh identity")?;
            patches.push(
                identity
                    .runtime
                    .as_ref()
                    .ok_or("Missing native AI refresh runtime")?
                    .patches
                    .clone(),
            );
        }
        map.refresh = Some(Refresh {
            weather: scene.weather.clone(),
            genius_factor: scene.genius_factor as f32,
            red_cards: captured.game.teams.each_ref().map(|t| t.red_cards),
            patches,
        });
        let mut remove = vec![];
        for team in [own_team, 1 - own_team] {
            // Native breach_wall.p0 is the wall square, not the player's
            // formation p0. Wall members can share this projected square.
            if let Some(wall) = captured.wall_members[team as usize].first() {
                if !map.players.iter().any(|m| m.field_id == wall.player) {
                    return Err("Missing native AI wall player".into());
                }
                remove.push(wall.position);
            }
        }
        map.wall_squares = remove;
        map.initialize(&[])?;
        Ok(map)
    }
    pub fn at(&self, p: [i32; 2]) -> Option<usize> {
        if in_field(p) {
            self.cells[p[0] as usize][p[1] as usize]
        } else {
            None
        }
    }
    /// calc_gk_param copies the runtime, scales BASE Control, then invokes
    /// update_man. Rebuild from that player's own retained base and patches;
    /// current projected attributes are not an adequate replacement.
    pub fn refreshed_player(&self, index: usize, control_factor: f32) -> Result<Value> {
        let env = self
            .refresh
            .as_ref()
            .ok_or("Native AI player refresh environment unavailable")?;
        let man = self
            .players
            .get(index)
            .ok_or("Missing native AI refresh player")?;
        let patches = env
            .patches
            .get(index)
            .ok_or("Missing native AI refresh patches")?;
        if env.patches.len() != self.players.len() || !control_factor.is_finite() {
            return Err("Invalid native AI refresh context".into());
        }
        let mut values = Value::clone(&man.values);
        let param = values
            .member_mut("base")
            .and_then(|v| v.member_mut("param"))
            .ok_or("Missing native AI refresh base attributes")?;
        let control = param.required("cont")?.number()? * control_factor;
        param.put("cont", Value::Number(control as f64))?;
        crate::field_player::update_physics(
            &mut values,
            &env.weather,
            env.genius_factor,
            env.red_cards[(man.field_id / 100) as usize],
            patches,
        )?;
        Ok(values)
    }
    /// reaction.test_sw counts every opposing SW in its bonus zone first;
    /// only after requiring exactly one does it test that player's on flag.
    pub fn opposing_sweeper(&self) -> Result<Option<usize>> {
        let mut found = None;
        for (index, man) in self.players.iter().enumerate() {
            if man.field_id / 100 == self.own_team as u32
                || man.values.required("class")?.text() != Some("sw")
                || !crate::match_attributes::class_zone(
                    "sw",
                    (man.field_id / 100) as u8,
                    position(&man.values)?,
                )
            {
                continue;
            }
            if found.replace(index).is_some() {
                return Ok(None);
            }
        }
        Ok(found.filter(|&i| {
            self.players[i]
                .values
                .member("on")
                .is_some_and(Value::truthy)
        }))
    }
    /// reaction.trace_sw appends a reversible move. Its caller applies queued
    /// moves separately. The sweeper reference is selected once at trace start,
    /// so this function must not re-run the uniqueness test at each command.
    pub fn trace_sweeper(&mut self, sweeper: usize, ball_position: [i32; 2]) -> Result<usize> {
        let man = self
            .players
            .get(sweeper)
            .ok_or("Invalid native AI sweeper identity")?;
        if !man.values.required("on")?.truthy() {
            return Ok(0);
        }
        let team = man.field_id / 100;
        let goal = if team == 0 { 0i64 } else { 11i64 };
        if (ball_position[0] as i64 - goal).abs() >= 6 {
            return Ok(0);
        }
        let p0 = position(&man.values)?;
        let dy = (ball_position[1] as i64 - p0[1] as i64).signum() as i32;
        if dy == 0 {
            return Ok(0);
        }
        let p1 = [p0[0], p0[1] + dy];
        if !crate::match_attributes::class_zone("sw", team as u8, p1) || self.at(p1).is_some() {
            return Ok(0);
        }
        self.queue(Move::new(sweeper, p0, p1, true))?;
        Ok(1)
    }
    /// init_map_param: restore baseline positions/on, fill every list member
    /// (including on=0), then clear wall origins and reserved/removed squares.
    pub fn initialize(&mut self, remove: &[[i32; 2]]) -> Result<()> {
        self.load_backup()?;
        self.cells = [[None; 7]; 12];
        for (index, man) in self.players.iter().enumerate() {
            let p = position(&man.values)?;
            if in_field(p) {
                self.cells[p[0] as usize][p[1] as usize] = Some(index);
            }
        }
        for p in self.wall_squares.iter().chain(remove) {
            if !in_field(*p) {
                return Err("Invalid native AI removed square".into());
            }
            self.cells[p[0] as usize][p[1] as usize] = None;
        }
        self.moves.clear();
        self.applied = 0;
        self.reserves.clear();
        Ok(())
    }
    /// init_map_param(remove_list): retain the native object references while
    /// clearing their restored positions from occupancy. This is distinct from
    /// clearing wall squares and from disabling a player.
    pub fn initialize_reserved(&mut self, players: &[usize]) -> Result<()> {
        if players.iter().any(|i| *i >= self.players.len()) {
            return Err("Invalid native AI reserved player".into());
        }
        self.load_backup()?;
        let remove = players
            .iter()
            .map(|&i| position(&self.players[i].values))
            .collect::<Result<Vec<_>>>()?;
        self.initialize(&remove)?;
        self.reserves = players.to_vec();
        Ok(())
    }
    /// Native load_backup only restores p/on; attribute/skill undo belongs to
    /// revert_map. Keeping those separate preserves the installed callback order.
    pub fn load_backup(&mut self) -> Result<()> {
        for (man, (p, on)) in self.players.iter_mut().zip(&self.backup) {
            // Avoid detaching an untouched player merely to restore identical
            // values. Compare float bits to retain signed-zero serialization.
            #[cfg(feature="native-map-cow")]
            if matches!(man.values.member("p"),Some(Value::Vector(v)) if v.len()==2
                && v.iter().zip(p).all(|(actual,expected)|actual.to_bits()==(*expected as f32).to_bits()))
                && matches!((man.values.member("on"),on),(Some(Value::Number(a)),Value::Number(b)) if a.to_bits()==b.to_bits()) {
                continue;
            }
            set_position(&mut man.values, *p)?;
            man.values.put("on", on.clone())?;
        }
        Ok(())
    }
    pub fn queue(&mut self, movement: Move) -> Result<()> {
        if movement.player >= self.players.len()
            || !in_field(movement.p0)
            || !(0..12).contains(&movement.p1[0])
            || !(-4096..=4096).contains(&movement.p1[1])
            || ![0, 1].contains(&movement.on)
        {
            return Err("Invalid native AI projected move".into());
        }
        if movement
            .param0
            .is_some_and(|v| v.iter().any(|n| !n.is_finite()))
        {
            return Err("Invalid native AI move attributes".into());
        }
        self.moves.push(movement);
        Ok(())
    }
    /// update_map_param: commit all queued moves in order. Existing occupants
    /// are overwritten exactly as in the script; a prior square is cleared only
    /// when it still holds this same player object.
    pub fn update(&mut self) -> Result<()> {
        while self.applied < self.moves.len() {
            let movement = &mut self.moves[self.applied];
            let man = &mut self.players[movement.player];
            set_position(&mut man.values, movement.p1)?;
            if movement.on == 0 && man.values.required("on")?.truthy() {
                movement.on = -1;
                man.values.put("on", Value::Number(0.))?;
            }
            if movement.p0 != movement.p1
                && man
                    .values
                    .member("nation_skill")
                    .and_then(|v| v.member("strong_flank"))
                    .is_some_and(Value::truthy)
            {
                let class = man
                    .values
                    .required("class")?
                    .text()
                    .ok_or("Invalid native AI player class")?;
                let team = (man.field_id / 100) as u8;
                let before = crate::match_attributes::strong_flank_zone(class, team, movement.p0);
                let after = crate::match_attributes::strong_flank_zone(class, team, movement.p1);
                if before != after {
                    let old = attributes(&man.values)?;
                    movement.param0 = Some(old);
                    let factor = crate::match_attributes::strong_flank_factor();
                    set_attributes(
                        &mut man.values,
                        old.map(|v| if after { v * factor } else { v / factor }),
                    )?;
                }
            }
            let p0 = movement.p0;
            if self.cells[p0[0] as usize][p0[1] as usize] == Some(movement.player) {
                self.cells[p0[0] as usize][p0[1] as usize] = None;
            }
            let p1 = movement.p1;
            if in_field(p1) {
                self.cells[p1[0] as usize][p1[1] as usize] = Some(movement.player);
            }
            self.applied += 1;
        }
        Ok(())
    }
    /// revert_map(n): None is native n=-1 (all); zero leaves the applied prefix
    /// and discards pending moves. Skill snapshots may originate in callbacks.
    pub fn revert(&mut self, count: Option<usize>) -> Result<()> {
        let stop = self.applied.saturating_sub(count.unwrap_or(self.applied));
        while self.applied > stop {
            let movement = &self.moves[self.applied - 1];
            let man = &mut self.players[movement.player];
            set_position(&mut man.values, movement.p0)?;
            if movement.on == -1 {
                man.values.put("on", Value::Number(1.))?;
            }
            if let Some(p) = movement.param0 {
                set_attributes(&mut man.values, p)?;
            }
            if let Some(v) = &movement.skill0 {
                man.values.put("action_skill", v.clone())?;
            }
            if let Some(v) = &movement.skill_init0 {
                man.values.put("action_skill_init", v.clone())?;
            }
            let p1 = movement.p1;
            if in_field(p1) && self.cells[p1[0] as usize][p1[1] as usize] == Some(movement.player) {
                self.cells[p1[0] as usize][p1[1] as usize] = None;
            }
            let p0 = movement.p0;
            self.cells[p0[0] as usize][p0[1] as usize] = Some(movement.player);
            self.applied -= 1;
        }
        self.moves.truncate(self.applied);
        Ok(())
    }
}
