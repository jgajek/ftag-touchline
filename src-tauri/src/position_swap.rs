//! Installed action_swap: both active outfield players move; possession stays
//! with its owner, and moving that owner can provoke centre-back reactions.
use super::*;
pub(super) fn reason(s: &Scene, a: &Footballer) -> Option<&'static str> {
    let Some(b) = s.players.iter().find(|p| !p.wall && point(p) == s.target) else {
        return Some("Swap positions with an adjacent teammate");
    };
    if b.id == a.id || b.team != a.team || (a.x - b.x).abs().max((a.y - b.y).abs()) != 1 {
        return Some("Swap positions with an adjacent teammate");
    }
    if a.is_goalkeeper() || b.is_goalkeeper() {
        return Some("Goalkeepers cannot swap positions");
    }
    None
}
impl Run {
    pub(super) fn swap_positions(&mut self, a: usize) -> Result<()> {
        let b = occupant(&self.scene, self.scene.target).ok_or("Missing swap teammate")?;
        let p0 = point(&self.scene.players[a]);
        let p1 = point(&self.scene.players[b]);
        self.experience(a, "action_swap", 1)?;
        self.experience(b, "action_swap", 1)?;
        set_pos(&mut self.scene, a, p1);
        set_pos(&mut self.scene, b, p0);
        let energy = support_actions::energy("action_swap");
        self.energy.entry(a).or_default().push(energy);
        self.energy.entry(b).or_default().push(energy);
        self.flush_experience(None)?;
        self.outcome = "Positions swapped".into();
        self.stage(
            "swap",
            a,
            Some(b),
            p1,
            "Both teammates exchange positions; possession stays with the ball carrier",
        );
        if let Some(carrier) = [a, b]
            .into_iter()
            .find(|i| self.ball == Some(self.scene.players[*i].id))
        {
            self.ball_pos = point(&self.scene.players[carrier]);
            self.react(carrier, 1., None, None)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Scene, discipline::Captured, Snapshot) {
        let (mut s, mut c, mut r) = crate::turn_patches::tests::fixture();
        s.action = "swap".into();
        s.players[0].class = "M".into();
        let mut mate = s.players[0].clone();
        mate.id = 2;
        mate.name = "Teammate".into();
        mate.y = 1;
        s.target = point(&mate);
        let mut native = c.players[&1].clone();
        native.id = 2;
        native.position = point(&mate);
        c.players.insert(2, native);
        s.players.push(mate);
        c.restarts[0].turns_remaining = 2.;
        r.balanced = false;
        for p in &mut s.players {
            p.energy = 100.;
            c.players.get_mut(&p.id).unwrap().energy = 100.;
        }
        (s, c, r)
    }
    #[test]
    fn swaps_move_both_players_and_charge_both_while_possession_follows_its_owner() {
        for owner in [Some(1), Some(2), Some(101), None] {
            let (mut s, mut c, r) = fixture();
            s.ball = owner.unwrap_or(1);
            c.restarts[0].ball_slot = owner.filter(|id| *id < 100).map_or(-1, |id| id as i32 - 1);
            c.restarts[1].ball_slot = if owner == Some(101) { 0 } else { -1 };
            c.ball_head = matches!(owner, Some(1) | Some(2));
            c.ball_position = owner
                .and_then(|id| s.players.iter().find(|p| p.id == id))
                .map(point)
                .unwrap_or([8, 6]);
            let before = serde_json::to_value((&s, &c, &r)).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.outcome, "Positions swapped");
            assert_eq!(point(&f.players[0]), [4, 1]);
            assert_eq!(point(&f.players[2]), [4, 0]);
            assert_eq!(f.ball_owner, owner);
            assert_eq!(
                f.contact_context.ball_head,
                matches!(owner, Some(1) | Some(2))
            );
            assert!(f.raw.is_empty());
            assert_eq!(f.contact_context.game.duration, 22.);
            assert_eq!(f.contact_context.restarts[0].turns_remaining, 1.);
            assert_eq!(f.players[0].energy, 97.);
            assert_eq!(f.players[2].energy, 97.);
            assert_eq!(f.players[1].energy, 100.);
            assert!(
                !f.contact_context.players[&1].unavailable
                    && !f.contact_context.players[&2].unavailable
            );
            let expected = match owner {
                Some(1) => [4, 1],
                Some(2) => [4, 0],
                Some(101) => [5, 1],
                _ => [8, 6],
            };
            assert_eq!(f.ball_position, expected);
            assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), before);
        }
    }
    #[test]
    fn swaps_reject_unavailable_teammates_goalkeepers_restarts_and_blocked_carriers() {
        let (mut s, mut c, r) = fixture();
        s.ball = 1;
        c.ball_position = point(&s.players[0]);
        c.restarts[0].ball_slot = 0;
        for kind in 0..6 {
            let mut s = s.clone();
            let mut c = c.clone();
            match kind {
                0 => c.players.get_mut(&2).unwrap().unavailable = true,
                1 => s.players[0].goalkeeper = Some(true),
                2 => s.players[2].goalkeeper = Some(true),
                3 => c.restarts[0].free_kick = true,
                4 => c.restarts[0].corner = true,
                _ => c.players.get_mut(&1).unwrap().movement_blocked = true,
            }
            assert!(forecast(&s, &r, &c).is_err());
        }
    }
    #[test]
    fn carrier_swap_keeps_aerial_state_and_invokes_centre_back_reactions_when_grounded_or_aerial() {
        for head in [false, true] {
            let (mut s, mut c, mut r) = fixture();
            s.ball = 1;
            c.restarts[0].ball_slot = 0;
            c.restarts[1].ball_slot = -1;
            set_pos(&mut s, 0, [8, 2]);
            set_pos(&mut s, 2, [9, 3]);
            set_pos(&mut s, 1, [8, 3]);
            s.target = [9, 3];
            c.ball_position = [8, 2];
            c.ball_head = head;
            s.players[1].class = "CD".into();
            s.players[1].attributes[2] = 1000.;
            s.players[0].attributes[3] = 1.;
            r.generator.words.fill(0);
            r.generator.cursor = 0;
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.ball_owner, Some(101));
            assert_eq!(f.outcome, "Centre back wins the ball");
            assert_eq!(point(&f.players[2]), [8, 2]);
            assert_eq!(f.raw.len(), 1); // Control potential 1 is fixed and consumes no RNG.assert_eq!(f.stages.iter().filter(|e|e.kind=="duel").count(),1);
        }
    }
}
