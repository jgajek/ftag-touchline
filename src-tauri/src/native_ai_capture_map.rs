//! Installed capture.capture_map/test_capture used by isolation planning.
//! Retains native duplicate entries and entry-identity exclusion: a second
//! range entry for the same player is not deduplicated into another player.
use crate::{
    format::Result,
    native_ai_capture as capture,
    native_ai_map::{attributes, position, Man, Map},
    native_ai_movement as movement,
    native_ai_skill::LocalContext,
    roster::Value,
};
#[derive(Clone)]
struct Entry {
    actor: usize,
    range: f32,
    actions: Vec<capture::Action>,
}
pub struct RiskMap {
    map: Map,
    entries: Vec<Vec<Vec<Entry>>>,
    context: capture::Context,
    local: LocalContext,
}
fn region(p: [i32; 2], goals: bool) -> impl Iterator<Item = [i32; 2]> {
    let lo = if goals { 0 } else { 1 };
    let hi = if goals { 11 } else { 10 };
    ((p[0] - 1).max(lo)..=(p[0] + 1).min(hi))
        .flat_map(move |x| ((p[1] - 1).max(0)..=(p[1] + 1).min(6)).map(move |y| [x, y]))
}
impl RiskMap {
    pub fn from_match(
        scene: &crate::play_calculator::Scene,
        c: &crate::discipline::Captured,
        holding_team: u8,
    ) -> Result<Self> {
        if holding_team > 1 {
            return Err("Invalid native retention team".into());
        }
        let other = 1 - holding_team;
        let original = Map::from_match(scene, c, other)?;
        // trace.init(invert=1) sets BOTH teams' on flags before backup_map.
        // The normal trace map still retains the actual action availability.
        let mut players = original.players.clone();
        for man in &mut players {
            man.values.put("on", Value::Number(1.))?;
        }
        let mut map = Map::new(players, other)?;
        map.wall_squares = original.wall_squares;
        map.refresh = original.refresh;
        map.initialize(&[])?;
        let local = LocalContext::from_match(&map, c, scene.genius_factor as f32)?;
        let context = if let Some(context) = capture::Context::from_match(&map, c)? {
            context
        } else {
            capture::Context {
                ball_carrier: map
                    .players
                    .iter()
                    .position(|p| p.field_id / 100 == holding_team as u32)
                    .ok_or("Missing native loose-ball target cohort")?,
                ball_position: c.ball_position,
                ball_hand: c.ball_hand,
                capture_gk_used: c.restarts[other as usize]
                    .capture_gk_used
                    .ok_or("Native keeper-tackle use was not captured")?,
                enemy_help: c.restarts[holding_team as usize]
                    .support
                    .as_ref()
                    .ok_or("Native support state was not captured")?
                    .help
                    .is_some(),
                red_cards: crate::roster::red_card_count(
                    &c.restarts[other as usize]
                        .roster
                        .as_ref()
                        .and_then(|r| r.statistics.as_ref())
                        .ok_or("Missing native capture-risk statistics")?
                        .trace,
                )?,
                enable_skill: crate::native_ai::time_info(c, holding_team)?.enable_skill,
            }
        };
        Self::build(&map, context, &local)
    }
    pub fn build(map: &Map, c: capture::Context, local: &LocalContext) -> Result<Self> {
        local.validate(map)?;
        let mut board = map.clone();
        board.initialize(&[])?;
        let mut entries = vec![vec![vec![]; 7]; 12];
        for (actor, man) in board
            .players
            .iter()
            .enumerate()
            .filter(|(_, m)| m.field_id / 100 == board.own_team as u32)
        {
            let mut actions = vec![];
            for action in [
                capture::Action::Capture,
                capture::Action::Keeper,
                capture::Action::HardTackle,
                capture::Action::RollUp,
            ] {
                if action == capture::Action::RollUp
                    && (!c.enable_skill
                        || man.values.required("skill")?.required("rlu")?.number()? == 0.)
                {
                    continue;
                }
                if capture::eligible_for_risk(&board, actor, action, &c)? {
                    actions.push(action);
                }
            }
            if actions.is_empty() {
                continue;
            }
            let at = position(&man.values)?;
            let attack = attributes(&man.values)?[2];
            let mut coverage = [[0f32; 7]; 12];
            for p in region(at, true) {
                coverage[p[0] as usize][p[1] as usize] = attack * 2.;
                entries[p[0] as usize][p[1] as usize].push(Entry {
                    actor,
                    range: 0.,
                    actions: actions.clone(),
                });
            }
            if man.values.required("role")?.text() == Some("gk") {
                continue;
            }
            let range = movement::basic_range(&board, actor, movement::BasicAction::Move)?;
            // rmap_move is the basic move menu only. Extra specialist movement and
            // skills do not enter this probability map, and it consumes no AI RNG.
            for x in (at[0] - range).max(1)..=(at[0] + range).min(10) {
                for y in (at[1] - range).max(0)..=(at[1] + range).min(6) {
                    let p = [x, y];
                    if p == at || board.at(p).is_some() {
                        continue;
                    }
                    for q in region(p, true) {
                        coverage[q[0] as usize][q[1] as usize] = attack - 0.2;
                    }
                }
            }
            // Native retains initial direct-neighbour values in rmap2, so their
            // range-one entries are present as well as the earlier range-zero entries.
            for x in 0..12 {
                for y in 0..7 {
                    if coverage[x][y] != 0. {
                        entries[x][y].push(Entry {
                            actor,
                            range: 1.,
                            actions: actions.clone(),
                        });
                    }
                }
            }
        }
        Ok(Self {
            map: board,
            entries,
            context: c,
            local: local.clone(),
        })
    }
    pub fn test(&self, target: &Man, at: [i32; 2]) -> Result<f32> {
        if !(0..12).contains(&at[0]) || !(0..7).contains(&at[1]) {
            return Err("Native capture-risk target outside field".into());
        }
        let mut board = self.map.clone();
        let target_index = board
            .players
            .iter()
            .position(|m| {
                m.field_id == target.field_id && m.field_id / 100 != board.own_team as u32
            })
            .ok_or("Missing native capture-risk target identity")?;
        let mut values = target.values.clone();
        values.put("p", Value::Vector(at.map(|v| v as f32).to_vec()))?;
        board.players[target_index].values = values;
        let mut c = self.context;
        c.ball_carrier = target_index;
        c.ball_position = at;
        let entries = &self.entries[at[0] as usize][at[1] as usize];
        let mut best: Option<(usize, f32, f32)> = None;
        for (index, entry) in entries.iter().enumerate() {
            for action in &entry.actions {
                let (chance, bonus) =
                    capture::preliminary(&board, entry.actor, *action, 0., &c, Some(&self.local))?;
                let value = chance * 100. + (bonus - entry.range) * 10.;
                if value > best.map_or(0., |b| b.1) {
                    best = Some((index, value, bonus));
                }
            }
        }
        let Some((first, value, bonus)) = best else {
            return Ok(0.);
        };
        let remaining = (2. - entries[first].range) + bonus;
        let mut second = 0.;
        for (index, entry) in entries.iter().enumerate() {
            if index == first || (remaining - 1.) - entry.range < 0. {
                continue;
            }
            for action in &entry.actions {
                let (chance, bonus) =
                    capture::preliminary(&board, entry.actor, *action, 0., &c, Some(&self.local))?;
                let candidate = chance * 100. + (bonus - entry.range) * 10.;
                if candidate > second {
                    second = candidate;
                }
            }
        }
        Ok(value + second)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_ai_movement_extra::tests::man;
    fn fixture() -> (Map, capture::Context, LocalContext) {
        let map = Map::new(vec![man(0, 0, [5, 3], "df"), man(1, 0, [6, 3], "cm")], 0).unwrap();
        let c = capture::Context {
            ball_carrier: 1,
            ball_position: [6, 3],
            ball_hand: false, capture_gk_used: false,
            enemy_help: false,
            red_cards: 0,
            enable_skill: false,
        };
        let local = LocalContext {
            genius_factor: 3.,
            ball: [None, Some(1)],
            pressing: Default::default(),
            wall: [None, None],
        };
        (map, c, local)
    }
    #[test]
    fn off_field_restart_ball_can_build_risk_without_relaxing_capture_origins() {
        let (map, mut c, local) = fixture();
        c.ball_position = [5, -1];
        assert!(capture::eligible(&map, 0, capture::Action::Capture, &c).is_err());
        let r = RiskMap::build(&map, c, &local).unwrap();
        assert_eq!(r.test(&map.players[1], [6, 3]).unwrap(), 91.);
    }
    #[test]
    fn native_risk_keeps_two_entries_for_one_capturer_and_uses_current_target_control() {
        let (map, c, local) = fixture();
        let before = serde_json::to_value(&map).unwrap();
        let r = RiskMap::build(&map, c, &local).unwrap();
        // Ordinary probability is 101/200. Its direct and range-one entries
        // contribute 50.5 and 40.5, even though they refer to the same player.
        assert_eq!(r.test(&map.players[1], [6, 3]).unwrap(), 91.);
        let mut controlled = map.players[1].clone();
        controlled
            .values
            .member_mut("param")
            .unwrap()
            .put("cont", Value::Number(2.))
            .unwrap();
        assert!(r.test(&controlled, [6, 3]).unwrap() < 91.);
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
    }
    #[test]
    fn goalkeeper_has_no_approach_entries() {
        let (mut map, mut c, local) = fixture();
        map.players[0]
            .values
            .put("role", Value::Text("gk".into()))
            .unwrap();
        c.ball_position = [7, 3];
        let r = RiskMap::build(&map, c, &local).unwrap();
        assert_eq!(r.test(&map.players[1], [8, 3]).unwrap(), 0.);
    }
    #[test]
    fn imported_inverse_trace_restores_hypothetical_availability_without_changing_capture() {
        let (mut c, s, _) = crate::field_match_reload::tests::fixture();
        for restart in &mut c.restarts {
            restart.pressing = Some(vec![]);
            restart.corner_cover = Some(vec![]);
            restart.capture_gk_used = Some(false);
        }
        c.players.get_mut(&102).unwrap().unavailable = true;
        let before = serde_json::to_value(&c).unwrap();
        let normal = Map::from_match(&s, &c, 1).unwrap();
        let actor = normal
            .players
            .iter()
            .position(|p| p.field_id == 102)
            .unwrap();
        assert!(!normal.players[actor]
            .values
            .required("on")
            .unwrap()
            .truthy());
        let inverse = RiskMap::from_match(&s, &c, 0).unwrap();
        assert!(inverse
            .map
            .players
            .iter()
            .all(|p| p.values.required("on").unwrap().truthy()));
        assert_eq!(serde_json::to_value(&c).unwrap(), before);
    }
}
