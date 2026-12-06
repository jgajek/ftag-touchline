//! Installed action_move.basic_move_range/check_move_range/action_move_allocate.
use crate::play_calculator::{point, Footballer, Scene};
use std::sync::OnceLock;
fn rules() -> &'static serde_json::Value {
    static RULES: OnceLock<serde_json::Value> = OnceLock::new();
    RULES.get_or_init(|| serde_json::from_str(include_str!("../data/movement-rules.json")).unwrap())
}
pub(crate) fn flank_capture(from: [i32; 2], to: [i32; 2]) -> bool {
    from[1] == to[1]
        && [0, 1, 5, 6].contains(&from[1])
        && (3..=4).contains(&(from[0] - to[0]).abs())
}
pub(crate) fn in_range(a: &Footballer, to: [i32; 2], ball: bool) -> bool {
    let from = point(a);
    let dx = (from[0] - to[0]).abs();
    let dy = (from[1] - to[1]).abs();
    let key = match a.class.as_str() {
        "M" => "mf0",
        "MF" => "mf",
        "FW" => "fw",
        _ => "",
    };
    let base = rules()["class_move"][key][if ball { "mvball" } else { "move" }]
        .as_f64()
        .unwrap_or(1.) as i32;
    if dx.max(dy) <= base {
        return dx.max(dy) != 0;
    }
    if dx.max(dy) > 4 {
        return false;
    }
    let bonus = match a.class.as_str() {
        "LM" | "RM" => {
            if dy == 0 {
                3
            } else {
                1
            }
        }
        "LD" | "RD" => {
            if dy == 0 {
                2
            } else {
                1
            }
        }
        "LF" | "RF" => 1,
        "DM" | "CM" if !ball => 1,
        _ => 0,
    };
    let route = crate::movement::trace(from, to);
    // The native loop checks the origin and every intermediate square, but
    // not the destination. Moving one square OUT of the bonus zone is legal.
    bonus > 0
        && route.len().saturating_sub(1) <= bonus as usize
        && std::iter::once(&from)
            .chain(route.iter().take(route.len().saturating_sub(1)))
            .all(|p| crate::match_attributes::class_zone(&a.class.to_lowercase(), a.team, *p))
}
pub(crate) fn reason(s: &Scene, a: &Footballer, ball: bool) -> Option<&'static str> {
    if !in_range(a, s.target, ball) {
        return Some("The destination is outside this class's movement range or bonus route");
    }
    if s.players.iter().any(|p| !p.wall && point(p) == s.target) {
        return Some("A run needs an empty destination square");
    }
    if ball
        && crate::movement::trace(point(a), s.target)
            .iter()
            .any(|t| s.players.iter().any(|p| !p.wall && point(p) == *t))
    {
        return Some("The running route must be empty");
    }
    let own = [if a.team == 0 { 0 } else { 11 }, 3];
    let goal = [11 - own[0], 3];
    if ball && s.target == goal || a.is_goalkeeper() && s.target == own {
        return None;
    }
    if s.target[0] == 0 || s.target[0] == 11 {
        return Some("Choose an interior tile or a legal goal tile");
    }
    let protected = a.is_goalkeeper()
        && (point(a) == own || (a.x == if a.team == 0 { 1 } else { 10 } && (2..=4).contains(&a.y)));
    if ball && protected {
        return Some("The goalkeeper cannot run with the ball out of the protected area");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::tests::player;
    #[test]
    fn movement_tables_shared_with_the_browser_match_native_attribute_zones() {
        let attrs: serde_json::Value =
            serde_json::from_str(include_str!("../data/match-attributes.json")).unwrap();
        for group in ["df_bonus", "mf_bonus", "fw_bonus"] {
            assert_eq!(rules()["zones"][group], attrs["zones"][group]);
        }
    }
    #[test]
    fn basic_universal_and_specialist_ranges_match_both_team_orientations() {
        let cases = [
            ("?", [4, 3], [6, 3], true, false),
            ("M", [4, 3], [6, 3], false, true),
            ("M", [4, 3], [6, 3], true, false),
            ("MF", [4, 3], [6, 3], true, true),
            ("FW", [4, 3], [6, 3], false, true),
            ("FW", [4, 3], [6, 3], true, false),
            ("F", [4, 3], [6, 3], false, false),
            ("LM", [4, 0], [8, 0], true, true),
            ("LM", [4, 1], [8, 1], true, true),
            ("LM", [4, 1], [6, 2], true, false),
            ("LM", [4, 0], [6, 1], true, true),
            ("LM", [4, 2], [6, 2], true, false),
            ("LM", [4, 0], [5, 3], true, false),
            ("LD", [4, 0], [7, 0], true, true),
            ("LD", [4, 0], [8, 0], true, false),
            ("RF", [9, 6], [10, 4], true, true),
            ("RF", [9, 6], [10, 3], true, false),
            ("DM", [3, 3], [5, 3], false, true),
            ("DM", [3, 3], [5, 3], true, false),
            ("CM", [5, 3], [7, 3], false, true),
            ("CM", [5, 3], [7, 3], true, false),
        ];
        for (class, from, to, ball, expected) in cases {
            for team in 0..2 {
                let orient = |p: [i32; 2]| if team == 0 { p } else { [11 - p[0], 6 - p[1]] };
                let from = orient(from);
                let to = orient(to);
                let a = player(1, team, from[0], from[1], class, 1., 1.);
                assert_eq!(
                    in_range(&a, to, ball),
                    expected,
                    "{class} team{team} {from:?}->{to:?} ball{ball}"
                );
            }
        }
    }
    #[test]
    fn runs_trace_occupied_tiles_but_offball_moves_ignore_them() {
        let a = player(1, 0, 5, 3, "MF", 1., 1.);
        let mut s:Scene=serde_json::from_value(serde_json::json!({"players":[a,player(2,1,6,3,"D",1.,1.)],"actor":1,"ball":1,"target":[7,3],"action":"move"})).unwrap();
        assert!(reason(&s, &s.players[0], false).is_none());
        assert!(reason(&s, &s.players[0], true).is_some());
        s.target = [6, 3];
        assert!(reason(&s, &s.players[0], false).is_some());
    }
}
