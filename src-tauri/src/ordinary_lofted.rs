//! Installed action_lofted_pass, with its shared neutral factor draw.
use super::*;
use std::sync::OnceLock;
fn rules() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../data/lofted-pass.json")).unwrap())
}

#[cfg(test)]
mod tests {
    use super::super::tests::{context, player, snapshot};
    use super::*;
    // Generator.words hold untempered MT state, not the emitted raw values.
    fn word(mut y: u32) -> u32 {
        let mut x = y;
        for _ in 0..2 {
            x = y ^ (x >> 18);
        }
        y = x;
        for _ in 0..3 {
            x = y ^ ((x << 15) & 0xefc60000);
        }
        y = x;
        for _ in 0..5 {
            x = y ^ ((x << 7) & 0x9d2c5680);
        }
        y = x;
        for _ in 0..3 {
            x = y ^ (x >> 11);
        }
        x
    }
    fn scene() -> Scene {
        let a = player(1, 0, 3, 3, "M", 10., 40.);
        let b = player(2, 0, 5, 3, "F", 10., 40.);
        serde_json::from_value(serde_json::json!({"players":[a,b],"actor":1,"ball":1,
            "target":[5,3],"action":"lofted","rng":"normal","weather":"normal"}))
        .unwrap()
    }
    fn capture(s: &Scene, r: &Snapshot) -> discipline::Captured {
        let mut c = context(s, r);
        c.game.tutorial_offside = -1;
        for p in &s.players {
            let n = c.players.get_mut(&p.id).unwrap();
            n.native_patches = Some(vec![]);
            n.attribute_model = Some(crate::match_attributes::NativeAttributes {
                base: p.attributes,
                class: p.class.to_lowercase(),
                tier: 1,
                goalkeeper: p.is_goalkeeper(),
                team: p.team,
                position: point(p),
                team_turn: p.team == 0,
                has_ball: p.id == s.ball,
                ..Default::default()
            });
            n.sporting_anger = Some(crate::sporting_anger::State {
                progress: 0.,
                factor: 1.,
                rate: 1.,
                duration_bonus: 0,
                energy_loss: 0.,
            });
        }
        c
    }
    fn meter(c: &discipline::Captured, id: u32) -> f32 {
        c.players[&id].sporting_anger.as_ref().unwrap().progress
    }
    fn effect(c: &discipline::Captured, id: u32) -> Option<i32> {
        c.players[&id]
            .native_patches
            .as_ref()
            .unwrap()
            .iter()
            .find(|p| p.id == "lofted_pass")
            .and_then(|p| p.action_age)
    }
    #[test]
    fn aerial_reception_on_an_occupied_goal_tile_does_not_invent_a_carried_goal() {
        for action in ["lofted", "throwin"] {
            let mut s = scene();
            s.players[0].x = 8;
            s.players[0].y = 0;
            s.players[1].x = 11;
            s.target = [11, 3];
            s.action = action.into();
            s.players[0].abilities.insert("skill_throw_in".into(), 2);
            let r = snapshot(0);
            let mut c = capture(&s, &r);
            c.restarts[0].throw_in = action == "throwin";
            let f = forecast(&s, &r, &c).unwrap();
            assert_eq!(f.ball_owner, Some(2));
            assert_eq!(f.ball_position, [11, 3]);
            assert!(!f.stages.iter().any(|s| s.kind == "restart"));
            assert_eq!(
                f.outcome,
                if action == "lofted" {
                    "Lofted pass received"
                } else {
                    "Throw received"
                }
            );
        }
    }
    #[test]
    fn offside_rolls_back_the_full_lofted_struggle_rating_but_keeps_xp() {
        use crate::roster::Value;
        let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_head_play", 1.);
        for i in [2, 3] {
            c.restarts[0].roster.as_mut().unwrap().players[i]
                .put("placement", Value::Vector(vec![3., i as f32]))
                .unwrap();
        }
        crate::field_match_reload::replace(
            &mut c,
            &mut s,
            0,
            crate::field_reload::ReloadRequest {
                time: 0.2,
                remove_keeper: false,
                touch_formation: false,
            },
        )
        .unwrap();
        crate::field_match_reload::process(
            &mut c,
            &mut s,
            crate::field_match_reload::ProcessOptions {
                affected_team: 0,
                card: 0,
                injury: false,
            },
            &mut snapshot(0).generator,
            &mut vec![],
        )
        .unwrap();
        s.actor = 2;
        s.ball = 2;
        s.action = "lofted".into();
        s.target = [5, 3];
        c.ball_position = [3, 3];
        c.game.tutorial_offside = 0;
        s.players.iter_mut().find(|p| p.id == 2).unwrap().attributes[1] = 100.;
        c.players
            .get_mut(&2)
            .unwrap()
            .attribute_model
            .as_mut()
            .unwrap()
            .base[1] = 100.;
        for p in s
            .players
            .iter_mut()
            .filter(|p| p.team == 1 && !p.is_goalkeeper())
        {
            p.x = 1;
        }
        for (id, at) in [
            (2, [3, 3]),
            (1, [5, 3]),
            (3, [3, 2]),
            (4, [5, 2]),
            (103, [4, 2]),
        ] {
            let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
            p.x = at[0];
            p.y = at[1];
            c.players.get_mut(&id).unwrap().position = at;
        }
        let mut r = snapshot(0);
        r.generator.words[1] = word(u32::MAX);
        r.generator.words[4] = word(u32::MAX);
        r.generator.words[5] = word(u32::MAX);
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.outcome.contains("Offside"));
        assert!(
            f.stages
                .iter()
                .any(|s| s.kind == "rebound" && s.tile == [5, 2]),
            "{:?}",
            f.stages
        );
        let winner = f.contact_context.restarts[0]
            .roster
            .as_ref()
            .unwrap()
            .active
            .iter()
            .find(|p| p.field_id == 3)
            .unwrap();
        assert_eq!(
            winner.success_count, 0.,
            "ordinary lofted struggle is worth 1, not the throw-in's 0.5"
        );
        assert!(
            winner.class_exp.iter().sum::<f32>() > 0.,
            "offside keeps the earned positional XP"
        );
    }
    #[test]
    fn native_progress_keeps_delivery_rewards_separate_from_later_aerial_failure() {
        for kind in [
            "free",
            "scatter",
            "intercept_wins",
            "intercept_beaten",
            "struggle_wins",
            "struggle_beaten",
        ] {
            let (mut c, mut s) = super::super::tests::skill_progress_fixture("skill_head_play", 1.);
            s.actor = 2;
            s.ball = 2;
            s.action = "lofted".into();
            s.target = [5, 2];
            c.game.tutorial_offside = -1;
            c.ball_position = [5, 0];
            let defender = if kind.starts_with("intercept") {
                [5, 1]
            } else if kind.starts_with("struggle") {
                [6, 2]
            } else {
                [6, 4]
            };
            for (id, at) in [(2, [5, 0]), (1, [5, 2]), (103, defender)] {
                let p = s.players.iter_mut().find(|p| p.id == id).unwrap();
                p.x = at[0];
                p.y = at[1];
                c.players.get_mut(&id).unwrap().position = at;
            }
            s.players.iter_mut().find(|p| p.id == 2).unwrap().attributes[1] = 100.;
            c.players
                .get_mut(&2)
                .unwrap()
                .attribute_model
                .as_mut()
                .unwrap()
                .base[1] = 100.;
            let mut r = snapshot(0);
            if kind == "scatter" {
                r.generator.words[1] = word(u32::MAX);
            }
            if kind == "intercept_beaten" {
                r.generator.words[0] = word(u32::MAX);
                r.generator.words[1] = word(u32::MAX);
            }
            if kind == "intercept_wins" {
                r.generator.words[2] = word(u32::MAX);
            }
            if kind == "struggle_wins" {
                r.generator.words[3] = word(u32::MAX);
            }
            let original = serde_json::to_value(&c).unwrap();
            let f = forecast(&s, &r, &c).unwrap();
            let own = f.contact_context.restarts[0].roster.as_ref().unwrap();
            let other = f.contact_context.restarts[1].roster.as_ref().unwrap();
            let a = own.active.iter().find(|p| p.field_id == 2).unwrap();
            let receiver = own.active.iter().find(|p| p.field_id == 1).unwrap();
            let d = other.active.iter().find(|p| p.field_id == 103).unwrap();
            assert_eq!(
                a.class_exp[6],
                if kind == "scatter" { 2. } else { 5. },
                "{kind}"
            );
            assert_eq!(
                a.success_count,
                if kind == "scatter" { 0. } else { 0.5 },
                "{kind}"
            );
            assert_eq!(
                d.class_exp[6],
                match kind {
                    "intercept_wins" | "struggle_wins" => 5.,
                    "intercept_beaten" => 1.,
                    "struggle_beaten" => 2.,
                    _ => 0.,
                },
                "{kind}"
            );
            assert_eq!(
                d.success_count,
                if kind.ends_with("wins") { 1. } else { 0. },
                "{kind}"
            );
            assert_eq!(
                receiver.class_exp[0],
                match kind {
                    "struggle_wins" => 3.,
                    "struggle_beaten" => 8.,
                    _ => 0.,
                },
                "{kind}"
            );
            assert_eq!(
                receiver.success_count,
                if kind == "struggle_beaten" { 1. } else { 0. },
                "{kind}"
            );
            let remembered = own
                .statistics
                .as_ref()
                .unwrap()
                .trace
                .member("last_action_pass");
            if f.success {
                assert_eq!(remembered.unwrap().text(), Some("action_lofted_pass"));
            } else {
                assert!(remembered.is_none(), "{kind}");
            }
            assert!(own.active.iter().chain(other.active.iter()).all(|p| p
                .runtime
                .as_ref()
                .unwrap()
                .values
                .member("learning")
                .is_none()));
            assert_eq!(serde_json::to_value(&c).unwrap(), original);
        }
    }
    #[test]
    fn range_nationality_weather_and_neutral_draw_settings_match_native_factors() {
        for range in 2..=5 {
            for plus in [false, true] {
                let mut s = scene();
                s.players[1].x = 3 + range;
                s.target = [3 + range, 3];
                let r = snapshot(0);
                let mut c = capture(&s, &r);
                c.players.get_mut(&1).unwrap().nice_lofted_pass_nation = plus;
                let before = serde_json::to_value((&s, &r, &c)).unwrap();
                let f = forecast(&s, &r, &c).unwrap();
                let factor = if plus {
                    [15, 25, 50, 95]
                } else {
                    [25, 35, 60, 110]
                }[(range - 2) as usize];
                assert_eq!(f.stages[0].potentials, Some([10, factor]));
                assert_eq!(f.stages[0].rolls, Some([1, 1]));
                assert_eq!(f.raw.len(), 2);
                assert_eq!(f.ball_owner, Some(2));
                assert_eq!(f.players[0].energy, 94.);
                assert_eq!(effect(&f.contact_context, 2), Some(1));
                assert!(!f.contact_context.ball_head);
                assert_eq!(serde_json::to_value((&s, &r, &c)).unwrap(), before);
            }
        }
        let mut s = scene();
        s.players[0].attributes[1] = 45.;
        s.players[0].energy = 25.;
        s.weather = "rain".into();
        let r = snapshot(0);
        let c = capture(&s, &r);
        let f = forecast(&s, &r, &c).unwrap();
        assert_eq!(f.stages[0].potentials, Some([14, 25]));
        let s = scene();
        let mut r = snapshot(0);
        r.low_random = 2;
        r.human = [true, false];
        r.generator.words[1] = word(u32::MAX);
        let f = forecast(&s, &r, &capture(&s, &r)).unwrap();
        assert_eq!(f.stages[0].rolls, Some([9, 1]));
        assert_eq!(f.raw.len(), 3);
        let mut r = snapshot(0);
        r.low_random = 3;
        let mut s = scene();
        s.players[0].giftedness = 5;
        let f = forecast(&s, &r, &capture(&s, &r)).unwrap();
        assert_eq!(f.stages[0].rolls, Some([6, 1]));
    }
    #[test]
    fn scatter_uses_native_xy_order_and_only_flank_targets_draw_out_chance() {
        for y in [0, 3, 6] {
            for out in [false, true] {
                let mut s = scene();
                s.players[0].y = y;
                s.players[1].y = y;
                s.target = [5, y];
                let mut r = snapshot(0);
                r.generator.words[1] = word(u32::MAX);
                if !out {
                    r.generator.words[2] = word(u32::MAX);
                }
                let f = forecast(&s, &r, &capture(&s, &r)).unwrap();
                let scatter = f.stages.iter().find(|p| p.kind == "scatter").unwrap().tile;
                let expected = if y == 3 {
                    if out {
                        [4, 2]
                    } else {
                        [6, 4]
                    }
                } else if out {
                    [4, if y == 0 { -1 } else { 7 }]
                } else {
                    [4, if y == 0 { 0 } else { 5 }]
                };
                assert_eq!(scatter, expected, "y={y} out={out}");
                assert_eq!(f.raw.len(), if y == 3 { 3 } else { 4 });
                assert_eq!(
                    meter(&f.contact_context, 1),
                    0.,
                    "delivery misses do not count Motivation"
                );
                assert_eq!(effect(&f.contact_context, 2), None);
            }
        }
    }
    #[test]
    fn moskwik_report_reconstructed_rebound_lands_on_adjacent_free_tile() {
        #[derive(serde::Deserialize)]
        struct Input {
            scene: Scene,
            snapshot: Snapshot,
            context: discipline::Captured,
        }
        // Reconstruct the immediately preceding Pena -> Wolkowicz pass from
        // the captured post-play MT words, six retained rolls and energy costs.
        // This is a reconstructed pre-state, not a prospective capture.
        let input: Input = serde_json::from_str(include_str!(
            "../../tests/fixtures/lofted-moskwik-reconstructed.json"
        ))
        .unwrap();
        let f = forecast(&input.scene, &input.snapshot, &input.context).unwrap();
        assert_eq!(
            f.stages.iter().filter_map(|s| s.rolls).collect::<Vec<_>>(),
            vec![[1, 11], [8, 19]]
        );
        assert_eq!(f.ball_position, [1, 4]);
        assert_eq!(f.ball_owner, None);
        assert_eq!(f.next_index, 11);
        assert_eq!(&f.snapshot.history[14..], &[20, 3, 1, 11, 8, 19]);
        assert_eq!(f.players.iter().find(|p| p.id == 6).unwrap().energy, 95.);
        assert_eq!(f.players.iter().find(|p| p.id == 7).unwrap().energy, 94.);
    }
    #[test]
    fn scattered_reception_requires_a_player_on_the_actual_landing_tile() {
        // Installed bounce.lofted_pass enumerates x first, then y, excluding
        // the intended receiver's square. Its eight interior candidates are:
        let tiles = [
            [4, 2],
            [4, 3],
            [4, 4],
            [5, 2],
            [5, 4],
            [6, 2],
            [6, 3],
            [6, 4],
        ];
        for (index, tile) in tiles.into_iter().enumerate() {
            let mut s = scene();
            s.players.push(player(3, 0, 4, 2, "M", 10., 40.));
            let mut r = snapshot(0);
            r.generator.words[1] = word(u32::MAX); // Delivery misses.
                                                   // Midpoint of each of the eight native IntRnd buckets.
            r.generator.words[2] = word(((index as u64 * 2 + 1) << 28) as u32);
            let f = forecast(&s, &r, &capture(&s, &r)).unwrap();
            assert_eq!(f.ball_position, tile);
            assert_eq!(f.ball_owner, if index == 0 { Some(3) } else { None });
            assert_eq!(f.raw.len(), 3);
            assert_eq!(f.outcome, "Lofted pass scattered");
            assert!(!f.success);
            assert_eq!(f.contact_context.ball_position, tile);
            let owned = f.contact_context.restarts.iter().any(|t| t.ball_slot >= 0);
            assert_eq!(
                owned,
                index == 0,
                "free landing must remain free in successor state"
            );
            assert_eq!(effect(&f.contact_context, 2), None);
            assert_eq!(effect(&f.contact_context, 3), None);
        }
    }
    #[test]
    fn interceptor_reuses_factor_and_only_a_failed_header_counts_anger() {
        for wins in [false, true] {
            let mut s = scene();
            s.players[0].attributes[1] = 100.;
            s.players.push(player(101, 1, 4, 3, "D", 10., 40.));
            let mut r = snapshot(0);
            r.generator.words[0] = word(u32::MAX);
            if wins {
                r.generator.words[2] = word(u32::MAX);
            } else {
                r.generator.words[1] = word(u32::MAX);
            }
            let f = forecast(&s, &r, &capture(&s, &r)).unwrap();
            let header = f
                .stages
                .iter()
                .find(|s| s.kind == "aerial-intercept")
                .unwrap();
            assert_eq!(header.rolls, Some(if wins { [24, 1] } else { [1, 24] }));
            assert_eq!(header.potentials, Some([25, 25]));
            assert_eq!(f.raw.len(), if wins { 5 } else { 3 });
            assert_eq!(meter(&f.contact_context, 101), if wins { 0. } else { 1. });
            assert_eq!(meter(&f.contact_context, 1), 0.);
            assert_eq!(f.players[2].energy, 95.);
            assert_eq!(f.success, !wins);
        }
    }
    #[test]
    fn friendly_header_can_intercept_a_miss_before_an_opponent_receives_it() {
        for wins in [false, true] {
            let mut s = scene();
            s.players[0].x = 2;
            s.players[1].x = 6;
            s.target = [6, 3];
            let mut h = player(3, 0, 4, 2, "M", 10., 40.);
            h.abilities.insert("skill_head_play".into(), 3);
            s.players.extend([h, player(101, 1, 5, 2, "D", 10., 40.)]);
            let mut r = snapshot(0);
            r.generator.words[1] = word(u32::MAX);
            if wins {
                r.generator.words[3] = word(u32::MAX);
            }
            let f = forecast(&s, &r, &capture(&s, &r)).unwrap();
            let header = f
                .stages
                .iter()
                .find(|p| p.kind == "aerial-intercept")
                .unwrap();
            assert_eq!(header.actor, 3);
            assert_eq!(header.rolls, Some(if wins { [84, 59] } else { [1, 59] }));
            assert_eq!(f.raw.len(), if wins { 6 } else { 4 });
            assert_eq!(f.ball_owner, if wins { None } else { Some(101) });
            assert_eq!(f.last_touch, 0); // Clean foot reception still records the passer.
            assert!(!f.contact_context.ball_hand);
        }
    }
    #[test]
    fn reported_corner_lofted_pass_rebounds_off_keeper_instead_of_offering_a_tackle_goal() {
        let v: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/reported-lofted-keeper-corner.json"
        ))
        .unwrap();
        let s: Scene = serde_json::from_value(v["scene"].clone()).unwrap();
        let r: Snapshot = serde_json::from_value(v["snapshot"].clone()).unwrap();
        let c: discipline::Captured = serde_json::from_value(v["context"].clone()).unwrap();
        let packet: crate::match_execution::Snapshot =
            serde_json::from_value(v["executionSnapshot"].clone()).unwrap();
        let c = packet.restore(&c).unwrap();
        let before = serde_json::to_value((&s, &r, &c)).unwrap();
        let out = forecast(&s, &r, &c).unwrap();
        // Native replay records RNG 74 -> 84 and ball [11,4] before
        // resetting the pitch for another attacking corner.
        assert_eq!(out.raw.len(), 10);
        assert_eq!(out.snapshot.generator.index, 84);
        assert_eq!(
            out.stages.iter().find(|stage| stage.kind == "rebound").unwrap().tile,
            [11, 4]
        );
        assert_eq!(out.ball_position, [11, 6]);
        assert_eq!(
            out.contact_context.restarts[0].phase.as_ref().unwrap().kind,
            "corner"
        );
        assert_eq!(
            out.contact_context.restarts[0]
                .phase
                .as_ref()
                .unwrap()
                .kick_team,
            0
        );
        assert_eq!(
            out.contact_context.restarts[0]
                .roster
                .as_ref()
                .unwrap()
                .score,
            0.
        );
        assert_eq!(
            out.contact_context.restarts[1]
                .roster
                .as_ref()
                .unwrap()
                .score,
            0.
        );
        assert_eq!(out.outcome, "Goalkeeper deflects lofted pass for a corner");
        assert!(out
            .stages
            .iter()
            .any(|stage| stage.detail == "Protected goalkeeper repels the scattered lofted pass"));
        assert_eq!(serde_json::to_value((&s, &r, &c)).unwrap(), before);
    }
    #[test]
    fn scattered_ball_at_a_protected_keeper_uses_rebound_without_another_duel() {
        let mut s = scene();
        s.players[0].x = 6;
        s.players[1].x = 10;
        s.target = [10, 3];
        s.players.push(player(101, 1, 10, 2, "GK", 40., 40.));
        let mut r = snapshot(0);
        r.generator.words[1] = word(u32::MAX);
        r.generator.words[2] = word(0x60000000);
        let f = forecast(&s, &r, &capture(&s, &r)).unwrap();
        assert_eq!(f.stages.iter().filter(|p| p.rolls.is_some()).count(), 1);
        assert_eq!(f.raw.len(), 5);
        assert_eq!(f.ball_position, [10, 4]);
        assert_eq!(f.last_touch, 1);
        assert_eq!(f.players[2].energy, 100.);
        assert!(!f.success);
        assert!(!f.contact_context.ball_hand);
    }
    #[test]
    fn aerial_struggle_uses_two_draws_and_original_target_for_rebounds() {
        for lost in [false, true] {
            let mut s = scene();
            let mut d = player(101, 1, 6, 3, "D", 10., 40.);
            d.abilities.insert("skill_head_play".into(), 3);
            s.players.push(d);
            let mut r = snapshot(0);
            if lost {
                r.generator.words[3] = word(u32::MAX);
            }
            let f = forecast(&s, &r, &capture(&s, &r)).unwrap();
            let duel = f.stages.iter().find(|p| p.kind == "duel").unwrap();
            assert_eq!(duel.potentials, Some([25, 85]));
            assert_eq!(duel.rolls, Some([1, if lost { 84 } else { 1 }]));
            assert_eq!(f.raw.len(), if lost { 7 } else { 4 });
            assert_eq!(f.ball_position, if lost { [4, 3] } else { [5, 3] });
            assert_eq!(f.players[1].energy, 95.);
            assert_eq!(f.players[2].energy, 95.);
            assert_eq!(meter(&f.contact_context, if lost { 2 } else { 101 }), 1.);
            assert_eq!(
                effect(&f.contact_context, 2),
                if lost { None } else { Some(1) }
            );
        }
        // The pass misses to [4,2]; its rebound still originates at the
        // intended [5,3] target, not at that scattered reception square.
        let mut s = scene();
        s.players.push(player(101, 1, 4, 2, "D", 10., 40.));
        s.players.push(player(3, 0, 3, 2, "M", 10., 40.));
        let mut r = snapshot(0);
        r.generator.words[1] = word(u32::MAX);
        r.generator.words[4] = word(u32::MAX);
        let f = forecast(&s, &r, &capture(&s, &r)).unwrap();
        assert!(f.stages.iter().any(|p| p.kind == "duel"));
        assert_eq!(
            f.stages.iter().find(|p| p.kind == "rebound").unwrap().tile,
            [4, 3]
        );
    }
    #[test]
    fn reception_control_effect_expires_after_next_action_and_does_not_set_header_mode() {
        let mut s = scene();
        s.players[0].x = 5;
        s.players[1].x = 7;
        s.target = [7, 3];
        let r = snapshot(0);
        let f = forecast(&s, &r, &capture(&s, &r)).unwrap();
        let actual = effective_attributes(&f.players[1], "normal")[3];
        assert!((actual - 30.).abs() < 0.00001);
        assert!(!f.contact_context.ball_head);
        let mut next = s;
        next.players = f.players;
        next.actor = 2;
        next.ball = 2;
        next.action = "precision".into();
        next.target = [11, 3];
        assert!(forecast(&next, &f.snapshot, &f.contact_context)
            .err()
            .unwrap()
            .contains("lofted-pass effect"));
        next.action = "pass".into();
        next.target = [5, 3];
        let after = forecast(&next, &f.snapshot, &f.contact_context).unwrap();
        assert_eq!(effect(&after.contact_context, 2), None);
        assert!((effective_attributes(&after.players[1], "normal")[3] - 40.).abs() < 0.00001);
        assert!(after
            .stages
            .iter()
            .any(|s| s.detail == "Lofted pass effect expires"));
    }
    #[test]
    fn offside_and_target_restrictions_precede_reception_effect() {
        let s = scene();
        let r = snapshot(0);
        let mut c = capture(&s, &r);
        c.game.tutorial_offside = 0;
        let f = forecast(&s, &r, &c).unwrap();
        assert!(f.outcome.contains("Offside"));
        assert_eq!(effect(&f.contact_context, 2), None);
        let mut c = capture(&s, &r);
        c.ball_head = true;
        assert!(forecast(&s, &r, &c)
            .err()
            .unwrap()
            .contains("aerial possession"));
        let mut s = s;
        s.players[1].team = 1;
        assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
        s.players[1].team = 0;
        s.players[1].class = "GK".into();
        s.players[1].x = 1;
        s.target = [1, 3];
        assert!(!crate::play_calculator::calculate(&s).unwrap().legal);
    }
}
fn energy(key: &str) -> f64 {
    rules()["energy"][key].as_f64().unwrap()
}
pub(super) fn score(key: &str) -> f32 {
    rules()["score"][key].as_f64().unwrap() as f32
}
impl Run {
    fn lofted_scatter(&mut self) -> Result<[i32; 2]> {
        let p = self.scene.target;
        let out = [0, 6].contains(&p[1])
            && self.rng.float(1., &mut self.raw)
                < rules()["lofted"]["flank_out_chance"].as_f64().unwrap() as f32;
        let range = rules()["lofted"]["bounce_range"].as_f64().unwrap() as i32;
        let mut candidates = vec![];
        for dx in -range..=range {
            for dy in -range..=range {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let t = [p[0] + dx, p[1] + dy];
                if [-1, 7].contains(&t[1]) == out {
                    candidates.push(t);
                }
            }
        }
        if candidates.is_empty() {
            return Err("No native lofted-pass scatter destination".into());
        }
        let i = self.rng.integer(candidates.len() as u32, &mut self.raw) as usize;
        Ok(self.aerial_offset(candidates[i], true))
    }
    fn lofted_intercept(
        &mut self,
        a: usize,
        d: usize,
        factor: u32,
        shared: u32,
        base: [i32; 2],
        at: [i32; 2],
    ) -> Result<Option<[i32; 2]>> {
        let v = self.aerial_potential(d, false);
        let p = &self.scene.players[d];
        let r = self.rng.roll(v, p.giftedness, p.team, &mut self.raw);
        self.stage(
            "aerial-intercept",
            d,
            None,
            at,
            if r >= shared {
                if self.scene.action == "clearance" {
                    "Header intercepts the clearance"
                } else {
                    "Header intercepts the lofted pass"
                }
            } else {
                if self.scene.action == "clearance" {
                    "Header fails to intercept the clearance"
                } else {
                    "Header fails to intercept the lofted pass"
                }
            },
        );
        let step = self.stages.last_mut().unwrap();
        step.rolls = Some([r, shared]);
        step.potentials = Some([v, factor]);
        self.energy.entry(d).or_default().push(energy("intercept"));
        self.experience(d, "intercept", u8::from(r >= shared))?;
        if r < shared {
            crate::sporting_anger::loss(&mut self.context, self.scene.players[d].id, v, r);
            Ok(None)
        } else {
            self.score_success(d, self.aerial_score("intercept"))?;
            let landing = self.aerial_intercept_bounce(a, base, at)?;
            self.stage(
                "rebound",
                d,
                Some(a),
                landing,
                if self.scene.action == "clearance" {
                    "Clearance intercepted and deflected"
                } else {
                    "Lofted pass intercepted and deflected"
                },
            );
            Ok(Some(landing))
        }
    }
    fn aerial_score(&self, key: &str) -> f32 {
        if self.scene.action == "clearance" {
            crate::action_progress::throw_score(key)
        } else {
            score(key)
        }
    }
    pub(super) fn ordinary_lofted(&mut self, a: usize) -> Result<()> {
        let clearing = self.scene.action == "clearance";
        let param = super::clearance::parameter(&self.context, self.scene.players[a].team);
        let title = if clearing {
            param["title"].as_str().unwrap()
        } else {
            "action_lofted_pass"
        };
        let origin = point(&self.scene.players[a]);
        let team = self.scene.players[a].team;
        let range = (origin[0] - self.scene.target[0])
            .abs()
            .max((origin[1] - self.scene.target[1]).abs());
        let plus = self
            .context
            .players
            .get(&self.scene.players[a].id)
            .is_some_and(|p| p.nice_lofted_pass_nation);
        let factor = if clearing {
            let aim = &param["aim"];
            (if aim.is_array() {
                &aim[(range - 1) as usize]
            } else {
                aim
            })
            .as_f64()
            .ok_or("Missing clearance range factor")? as u32
        } else {
            rules()["lofted"][if plus { "aim_plus" } else { "aim" }][(range - 2) as usize]
                .as_f64()
                .ok_or("Missing lofted-pass range factor")? as u32
        };
        let v = self.potential(a, 1, 1.);
        let p = &self.scene.players[a];
        let delivery = self.rng.roll(v, p.giftedness, p.team, &mut self.raw);
        let shared = self.rng.neutral_roll(factor, &mut self.raw);
        self.stage(
            "delivery",
            a,
            None,
            self.scene.target,
            if delivery >= shared {
                if clearing {
                    "Clearance is on target"
                } else {
                    "Lofted pass is on target"
                }
            } else {
                if clearing {
                    "Clearance misses its target"
                } else {
                    "Lofted pass misses its target"
                }
            },
        );
        let step = self.stages.last_mut().unwrap();
        step.rolls = Some([delivery, shared]);
        step.potentials = Some([v, factor]);
        self.energy.insert(a, vec![energy("kick")]);
        let mut landing = self.scene.target;
        let mut failed = delivery < shared;
        if failed {
            landing = if clearing && title == "action_kick_out" {
                self.clearance_scatter(a, delivery as f32 / shared as f32)?
            } else {
                self.lofted_scatter()?
            };
            self.stage(
                "scatter",
                a,
                None,
                landing,
                if clearing {
                    "Missed clearance scatters to this square"
                } else {
                    "Missed lofted pass scatters to this square"
                },
            );
        } else {
            self.score_success(a, self.aerial_score("throw"))?;
        }
        self.experience(a, title, u8::from(!failed))?;
        if !clearing {
            crate::possession::mark_forward(&self.scene, &mut self.context, team, origin, landing);
        }
        let route = trace(origin, landing);
        let before = route
            .len()
            .checked_sub(2)
            .map(|i| route[i])
            .filter(|p| playable_point(*p));
        let mut intercept = None;
        let mut keeper_deflected = false;
        let enemy_landing =
            occupant(&self.scene, landing).is_some_and(|r| self.scene.players[r].team != team);
        if let Some(at) = before {
            if let Some(d) = occupant(&self.scene, at).filter(|&d| {
                if enemy_landing {
                    self.scene.players[d].team == team
                } else {
                    self.scene.players[d].team != team
                }
            }) {
                let base = if route.len() > 2 {
                    route[route.len() - 3]
                } else {
                    origin
                };
                if let Some(bounce) = self.lofted_intercept(a, d, factor, shared, base, at)? {
                    intercept = Some(d);
                    failed = true;
                    landing = bounce;
                }
            }
        }
        // After a valid penultimate flight square, native also checks the
        // landing keeper when a preceding friendly header did not intercept.
        if before.is_some() && enemy_landing && intercept.is_none() {
            let d = occupant(&self.scene, landing).unwrap();
            let keeper = aerial::keeper_zone(&self.scene.players[d]);
            self.experience(d, "protect", u8::from(keeper))?;
            if keeper {
                intercept = Some(d);
                failed = true;
                landing = self.power_rebound(a, d)?;
                keeper_deflected = true;
                self.stage(
                    "rebound",
                    d,
                    Some(a),
                    landing,
                    "Protected goalkeeper repels the scattered lofted pass",
                );
            }
        }
        let mut struggle_lost = false;
        let mut last = None;
        if intercept.is_none() {
            if let Some(r) = occupant(&self.scene, landing) {
                let p = &self.scene.players[r];
                let at = [p.x + if p.team == 0 { 1 } else { -1 }, p.y];
                if Some(at) != before && at != origin {
                    if let Some(d) = occupant(&self.scene, at)
                        .filter(|&d| self.scene.players[d].team != self.scene.players[r].team)
                    {
                        let potentials = [
                            self.aerial_potential(r, false),
                            self.aerial_potential(d, aerial::keeper_zone(&self.scene.players[d])),
                        ];
                        let rolls = self.duel(r, d, potentials, None, landing);
                        self.stages.last_mut().unwrap().detail =
                            "Receiver contests the lofted ball in the air".into();
                        self.experience(r, "struggle", u8::from(rolls[0] >= rolls[1]))?;
                        self.experience(d, "struggle", u8::from(rolls[0] < rolls[1]))?;
                        self.energy.entry(r).or_default().push(energy("struggle"));
                        self.energy.entry(d).or_default().push(energy("struggle"));
                        if rolls[0] < rolls[1] {
                            failed = true;
                            struggle_lost = true;
                            last = Some(d);
                            landing = self.aerial_struggle_bounce(a)?;
                            self.score_success(d, self.aerial_score("struggle"))?;
                            self.stage(
                                "rebound",
                                r,
                                Some(d),
                                landing,
                                "Receiver loses the lofted-ball contest",
                            );
                        } else {
                            self.score_success(r, self.aerial_score("struggle"))?;
                        }
                    }
                }
            }
        }
        self.native_failed = failed;
        self.success = !failed;
        if !failed {
            crate::action_progress::remember_pass(
                &mut self.context,
                self.scene.players[a].id,
                title,
            )?;
        }
        self.finish_aerial(a, landing, intercept, struggle_lost, last, clearing)?;
        if keeper_deflected && !self.goal && !self.offside {
            self.outcome = if [0, 11].contains(&landing[0])
                && landing[1] != 3
                && (0..=6).contains(&landing[1])
            {
                "Goalkeeper deflects lofted pass for a corner"
            } else {
                "Goalkeeper deflects lofted pass"
            }
            .into();
        }
        if !self.offside {
            self.wall_run(a)?;
        }
        Ok(())
    }
}
