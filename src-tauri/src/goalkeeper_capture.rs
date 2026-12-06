//! check_capture_gk selects the free keeper variant from the BALL square,
//! not from the keeper's position. The native quota is shared by the team.
use super::*;
pub(super) fn is_variant(s: &Scene, a: usize) -> bool {
    let p = &s.players[a];
    let Some(ball) = s.players.iter().find(|p| p.id == s.ball) else {
        return false;
    };
    p.is_goalkeeper() && ball.x == (if p.team == 0 { 1 } else { 10 }) && (2..=4).contains(&ball.y)
}
pub(super) fn validate(s: &Scene, c: &discipline::Captured, a: usize) -> Result<()> {
    let r = &c.restarts[s.players[a].team as usize];
    if c.ball_hand || r.free_kick || r.corner {
        return Err("Tackling is unavailable during this possession or restart".into());
    }
    if is_variant(s, a) {
        match r.capture_gk_used {
            Some(false) => {}
            Some(true) => {
                return Err("The goalkeeper tackle has already been used this turn".into())
            }
            None => {
                return Err("Read the running game to capture the goalkeeper tackle counter".into())
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Scene, discipline::Captured, Snapshot) {
        let (mut s, mut c, mut r) = crate::turn_patches::tests::fixture();
        s.action = "tackle".into();
        s.players[0].class = "G".into();
        s.players[0].goalkeeper = Some(true);
        set_pos(&mut s, 0, [0, 3]);
        set_pos(&mut s, 1, [1, 3]);
        s.target = [1, 3];
        c.ball_position = s.target;
        c.restarts[0].turns_remaining = 2.;
        c.restarts[0].capture_gk_used = Some(false);
        c.restarts[1].ball_slot = 0;
        for p in &mut s.players {
            p.energy = 100.;
            c.players.get_mut(&p.id).unwrap().energy = 100.;
        }
        let n = c.players.get_mut(&1).unwrap();
        n.role = Some("gk".into());
        let m = n.attribute_model.as_mut().unwrap();
        m.class = "gk".into();
        m.goalkeeper = true;
        m.tier = 1;
        r.balanced = false;
        r.generator.words.fill(0);
        r.generator.cursor = 0;
        (s, c, r)
    }
    #[test]
    fn keeper_stays_in_place_wins_possession_clears_attackers_and_refunds_the_action() {
        let (s, c, r) = fixture();
        let original = serde_json::to_value((&s, &c, &r)).unwrap();
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.ball_owner, Some(1));
        assert_eq!(f.ball_position, [0, 3]);
        assert!(f.contact_context.ball_hand);
        assert_eq!(point(&f.players[0]), [0, 3]);
        assert_eq!(point(&f.players[1]), [2, 3]);
        assert_eq!(f.contact_context.game.duration, 20.);
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 2.);
        assert_eq!(f.contact_context.restarts[0].capture_gk_used, Some(true));
        assert_eq!(f.players[0].energy, 92.);
        assert_eq!(f.players[1].energy, 97.);
        assert_eq!(f.raw.len(), 2);
        assert_eq!(serde_json::to_value((&s, &c, &r)).unwrap(), original);
    }
    #[test]
    fn the_ball_square_selects_the_free_variant_even_if_the_keeper_starts_outside_the_box() {
        let (mut s, mut c, r) = fixture();
        set_pos(&mut s, 0, [2, 2]);
        set_pos(&mut s, 1, [1, 2]);
        s.target = [1, 2];
        c.ball_position = s.target;
        assert!(is_variant(&s, 0));
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(point(&f.players[0]), [2, 2]);
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 2.);
        assert_eq!(f.contact_context.game.duration, 20.);
    }
    #[test]
    fn failed_keeper_tackle_keeps_positions_and_header_state_but_uses_the_free_allowance() {
        let (mut s, mut c, mut r) = fixture();
        s.players[1].attributes[3] = 100.;
        r.generator.words[1] = u32::MAX;
        c.game.tutorial_foul = -1;
        c.ball_head = true;
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.outcome, "Tackle failed");
        assert_eq!(f.ball_owner, Some(101));
        assert_eq!(point(&f.players[0]), [0, 3]);
        assert_eq!(point(&f.players[1]), [1, 3]);
        assert!(f.contact_context.ball_head);
        assert_eq!(f.contact_context.restarts[0].capture_gk_used, Some(true));
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 2.);
        assert_eq!(f.contact_context.game.duration, 20.);
        assert!(f.contact_context.players[&1].unavailable);
    }
    #[test]
    fn used_or_unknown_keeper_allowance_and_native_restart_flags_block_the_variant() {
        let (s, c, r) = fixture();
        for kind in 0..5 {
            let mut c = c.clone();
            match kind {
                0 => c.restarts[0].capture_gk_used = Some(true),
                1 => c.restarts[0].capture_gk_used = None,
                2 => c.ball_hand = true,
                3 => c.restarts[0].corner = true,
                _ => c.restarts[0].free_kick = true,
            };
            assert!(forecast(&s, &r, &c).is_err());
        }
    }
    #[test]
    fn keeper_tackles_outside_the_three_target_squares_use_the_paid_ordinary_variant() {
        let (mut s, mut c, r) = fixture();
        set_pos(&mut s, 0, [1, 3]);
        set_pos(&mut s, 1, [2, 3]);
        s.target = [2, 3];
        c.ball_position = s.target;
        c.restarts[0].capture_gk_used = Some(true);
        assert!(!is_variant(&s, 0));
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(point(&f.players[0]), [2, 3]);
        assert_eq!(f.contact_context.game.duration, 22.);
        assert_eq!(f.contact_context.restarts[0].turns_remaining, 1.);
    }
    #[test]
    fn receiving_a_new_turn_resets_that_teams_am_and_keeper_allowances() {
        let (mut s, mut c, mut r) = fixture();
        c.restarts[0].turns_remaining = 1.;
        for restart in &mut c.restarts {
            restart.capture_gk_used = Some(true);
            restart.trick_used = Some(1);
        }
        let mut ball = c.ball_position;
        crate::turns::advance(
            &mut s,
            &mut c,
            &mut r,
            &mut vec![],
            Some(101),
            &mut ball,
            0,
            1,
        )
        .unwrap();
        assert_eq!(c.restarts[1].capture_gk_used, Some(false));
        assert_eq!(c.restarts[1].trick_used, Some(0));
        assert_eq!(c.restarts[0].capture_gk_used, Some(true));
        assert_eq!(c.restarts[0].trick_used, Some(1));
    }
}
