//! Installed action_trick_move (AM false kick): draws an opponent one square
//! towards the carrier; it does not move the attacking midfielder.
use super::*;
use std::sync::OnceLock;
fn rules() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../data/am-feint.json")).unwrap())
}
pub(super) fn destination(s: &Scene, a: &Footballer) -> Option<(usize, [i32; 2])> {
    let d = occupant(s, s.target)?;
    let p = &s.players[d];
    if p.team == a.team || p.is_goalkeeper() {
        return None;
    }
    let range = (a.x - p.x).abs().max((a.y - p.y).abs());
    if range < 2 || range > rules()["action"]["range"].as_f64().unwrap() as i32 {
        return None;
    }
    let to = *trace(point(p), point(a)).first()?;
    // The installed fallback probes p2, the occupied FIRST step, rather than
    // p3 (the candidate). Raw local loads at 0x57d4 and 0x5864 confirm this.
    // Therefore a blocked direct first step produces no legal alternative.
    if occupant(s, to).is_some() {
        return None;
    }
    Some((d, to))
}
pub(super) fn reason(s: &Scene, a: &Footballer) -> Option<&'static str> {
    if s.ball != a.id
        || a.class != "AM"
        || !crate::match_attributes::class_zone("am", a.team, point(a))
    {
        return Some("False kick requires the ball carrier to be an AM in the specialization zone");
    }
    if s.players.iter().any(|p| p.team != a.team && p.wall) {
        return Some("An opposing free-kick wall prevents the AM false kick");
    }
    if destination(s, a).is_none() {
        return Some("Choose an opposing outfield player two or three tiles away with an empty first step towards the AM");
    }
    None
}
pub(super) fn validate(s: &Scene, c: &discipline::Captured) -> Result<()> {
    let a = s.players.iter().find(|p| p.id == s.actor).unwrap();
    let r = &c.restarts[a.team as usize];
    match r.trick_used {
        Some(0) => {}
        Some(_) => return Err("The team's AM false kick has already been used this turn".into()),
        None => {
            return Err("Read the running game to capture the team's AM false-kick counter".into())
        }
    }
    if r.free_kick
        || r.corner
        || !c.wall_members[1 - a.team as usize].is_empty()
        || !c.walls[1 - a.team as usize].is_empty()
    {
        return Err(
            "AM false kick is unavailable during this restart or against a free-kick wall".into(),
        );
    }
    Ok(())
}
impl Run {
    pub(super) fn am_feint(&mut self, a: usize) -> Result<()> {
        let (d, to) = destination(&self.scene, &self.scene.players[a])
            .ok_or("Missing AM feint destination")?;
        let team = self.scene.players[a].team;
        self.context.restarts[team as usize].trick_used = Some(1);
        self.experience(a, "action_trick_move", 1)?;
        self.experience(d, "reaction_move", 1)?;
        self.energy
            .entry(a)
            .or_default()
            .push(rules()["action_energy"]["d0"].as_f64().unwrap());
        self.energy
            .entry(d)
            .or_default()
            .push(rules()["reaction_energy"]["d0"].as_f64().unwrap());
        set_pos(&mut self.scene, d, to);
        self.flush_experience(None)?;
        self.outcome = "AM false kick draws the defender".into();
        self.stage(
            "am-feint",
            a,
            Some(d),
            to,
            "The opponent steps towards the AM; the ball carrier stays in place",
        );
        crate::turns::reverse_action(&mut self.context, team)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(mirror: bool) -> (Scene, discipline::Captured, Snapshot) {
        let (mut s, mut c, mut r) = crate::turn_patches::tests::fixture();
        s.action = "am_feint".into();
        s.actor = 1;
        s.ball = 1;
        set_pos(&mut s, 0, [6, 3]);
        s.players[0].class = "AM".into();
        set_pos(&mut s, 1, [8, 3]);
        s.target = [8, 3];
        c.restarts[0].turns_remaining = 2.;
        c.restarts[0].ball_slot = 0;
        c.restarts[0].trick_used = Some(0);
        c.ball_position = [6, 3];
        c.players
            .get_mut(&1)
            .unwrap()
            .attribute_model
            .as_mut()
            .unwrap()
            .class = "am".into();
        for p in &mut s.players {
            p.energy = 100.;
            c.players.get_mut(&p.id).unwrap().energy = 100.;
        }
        r.balanced = false;
        if mirror {
            for p in &mut s.players {
                p.team = 1 - p.team;
                p.x = 11 - p.x;
                p.y = 6 - p.y;
            }
            for n in c.players.values_mut() {
                n.team = 1 - n.team;
                if let Some(m) = n.attribute_model.as_mut() {
                    m.team = n.team;
                }
            }
            c.restarts.swap(0, 1);
            s.target = [3, 3];
            c.ball_position = [5, 3];
        }
        (s, c, r)
    }
    #[test]
    fn false_kick_pulls_the_defender_refunds_clock_and_points_and_spends_both_players_energy() {
        for mirror in [false, true] {
            let (s, c, r) = fixture(mirror);
            let team = u8::from(mirror);
            let original = serde_json::to_value((&s, &c, &r)).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.outcome, "AM false kick draws the defender");
            assert_eq!(point(&f.players[0]), if mirror { [5, 3] } else { [6, 3] });
            assert_eq!(point(&f.players[1]), if mirror { [4, 3] } else { [7, 3] });
            assert_eq!(f.ball_owner, Some(1));
            assert_eq!(f.ball_position, c.ball_position);
            assert_eq!(
                f.contact_context.restarts[team as usize].turns_remaining,
                2.
            );
            assert_eq!(f.contact_context.game.duration, 20.);
            assert_eq!(
                f.contact_context.restarts[team as usize].trick_used,
                Some(1)
            );
            assert_eq!(f.players[0].energy, 96.);
            assert_eq!(f.players[1].energy, 98.);
            assert!(!f.contact_context.players[&1].unavailable);
            assert!(f.raw.is_empty() && f.campaign_raw.is_empty());
            assert_eq!(
                serde_json::to_value(&f.snapshot).unwrap(),
                serde_json::to_value(&r).unwrap()
            );
            let mut next = s.clone();
            next.players = f.players;
            next.target = point(&next.players[1]);
            assert!(forecast(&next, &f.snapshot, &f.contact_context).is_err());
            assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), original);
        }
    }
    #[test]
    fn unavailable_defender_can_be_drawn_and_aerial_possession_stays_with_the_am() {
        let (s, mut c, r) = fixture(false);
        c.players.get_mut(&101).unwrap().unavailable = true;
        c.ball_head = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.contact_context.players[&101].unavailable);
        assert!(f.contact_context.ball_head);
        assert_eq!(f.ball_owner, Some(1));
        assert_eq!(f.players[1].energy, 98.);
    }
    #[test]
    fn false_kick_keeps_luck_action_age_but_ages_other_action_patches_like_the_script() {
        let (s, mut c, r) = fixture(false);
        c.players
            .get_mut(&1)
            .unwrap()
            .native_patches
            .as_mut()
            .unwrap()
            .extend([
                crate::match_attributes::Patch {
                    id: "luck".into(),
                    action_age: Some(2),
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
        let f = forecast(&s, &r, &c).unwrap();
        let p = f.contact_context.players[&1]
            .native_patches
            .as_ref()
            .unwrap();
        assert_eq!(
            p.iter().find(|p| p.id == "luck").unwrap().action_age,
            Some(2)
        );
        assert_eq!(
            p.iter().find(|p| p.id == "lofted_pass").unwrap().action_age,
            Some(1)
        );
    }
    #[test]
    fn native_blocked_first_step_does_not_offer_an_invented_sideways_detour() {
        let (mut s, mut c, r) = fixture(false);
        let mut blocker = s.players[1].clone();
        blocker.id = 102;
        blocker.x = 7;
        s.players.push(blocker);
        let mut n = c.players[&101].clone();
        n.id = 102;
        n.position = [7, 3];
        c.players.insert(102, n);
        assert!(destination(&s, &s.players[0]).is_none());
        assert!(forecast(&s, &r, &c).is_err());
        assert!(s.players.iter().all(|p| point(p) != [8, 2])); // Adjacent alternatives are free, but native p2 stays blocked.
    }
    #[test]
    fn false_kick_requires_native_counter_zone_and_restart_legality() {
        let (s, c, r) = fixture(false);
        for kind in 0..7 {
            let mut s = s.clone();
            let mut c = c.clone();
            match kind {
                0 => c.restarts[0].trick_used = None,
                1 => c.restarts[0].trick_used = Some(1),
                2 => c.restarts[0].free_kick = true,
                3 => c.restarts[0].corner = true,
                4 => c.walls[1].push([7, 6]),
                5 => s.players[0].class = "M".into(),
                _ => {
                    set_pos(&mut s, 0, [5, 3]);
                }
            }
            assert!(forecast(&s, &r, &c).is_err());
        }
    }
}
