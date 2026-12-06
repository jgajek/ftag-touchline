//! field_team.update_man up to the ordered patch loop. Values stay unclamped
//! after fatigue: patch expiry must rebuild them, not invert a clamped result.
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

fn data() -> &'static serde_json::Value {
    static DATA: OnceLock<serde_json::Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/match-attributes.json")).unwrap()
    })
}
fn value(v: &serde_json::Value) -> f32 {
    v.as_f64().unwrap_or(0.) as f32
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NativeAttributes {
    /// Display units; the native pipeline operates in hundredths using floats.
    pub base: [f64; 4],
    pub class: String,
    pub tier: u8,
    pub goalkeeper: bool,
    pub team: u8,
    pub position: [i32; 2],
    pub team_turn: bool,
    pub has_ball: bool,
    pub interception: u8,
    pub universal_nation: bool,
    pub strong_flank_nation: bool,
    pub red_cards: u32,
}
/// Ordered native patch effects, kept separately from the final clamped values.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Patch {
    pub id: String,
    pub turn_age: Option<u32>,
    /// Native action counter; separate from the turn-boundary counter.
    pub action_age: Option<i32>,
    pub source: Option<u32>,
    pub attribute_delta: [f64; 4],
    pub boost_param: f32,
    pub initial_skill_delta: f64,
    pub passive_skill_delta: f64,
    pub modeled: bool,
    pub blocks_movement: bool,
    pub pressing_move_energy: f32,
    pub press_ball: Option<[i32; 2]>,
    pub luck_delta: i32,
    pub action_energy_delta: f32,
}
pub(crate) fn class_zone(class: &str, team: u8, position: [i32; 2]) -> bool {
    let group = match class {
        "cd" | "ld" | "rd" | "sw" => "df_bonus",
        "lm" | "rm" | "cm" | "dm" | "am" => "mf_bonus",
        "lf" | "rf" | "cf" => "fw_bonus",
        _ => return false,
    };
    zone(&data()["zones"][group], Some(class), team, position)
}
fn zone(map: &serde_json::Value, class: Option<&str>, team: u8, [x, y]: [i32; 2]) -> bool {
    if team > 1 || !(0..12).contains(&x) || !(0..7).contains(&y) {
        return false;
    }
    let (x, y) = if team == 0 { (11 - x, y) } else { (x, 6 - y) };
    let row = &map[x as usize];
    let text = match class {
        Some(c) => &row[c],
        None => &row[0],
    };
    text.as_str().and_then(|s| s.as_bytes().get(y as usize)) == Some(&b'0')
}
/// reaction.check_strong_flank_map, shared by full reloads and the AI's
/// reversible field_team.update_man_move projection.
pub(crate) fn strong_flank_zone(class: &str, team: u8, position: [i32; 2]) -> bool {
    class != "gk" && zone(&data()["zones"]["strong_flank_bonus"], None, team, position)
}
pub(crate) fn strong_flank_factor() -> f32 {
    1. + value(&data()["strong_flank"]["v"]) / 100.
}
pub(crate) fn forward_cd_factor() -> f32 {
    value(&data()["class_bonus"]["fw"]["damp_cd%"])
}
impl NativeAttributes {
    pub(crate) fn goalkeeper_patch(&self) -> Option<Patch> {
        let key = if self.tier == 0 {
            "empty"
        } else if self.class == "gk" {
            if self.tier > 1 {
                "gk"
            } else {
                "gk0"
            }
        } else {
            return None;
        };
        let d = &data()["class_bonus"][key];
        let mut delta = [0.; 4];
        delta[2] = ((value(&d["gk_atak%"]) - 1.) * (self.base[2] / 100.) as f32) as f64 * 100.;
        if key != "empty" {
            delta[3] = ((value(&d["gk_cont%"]) - 1.) * (self.base[3] / 100.) as f32) as f64 * 100.;
        }
        Some(Patch {
            id: "class_bonus_gk".into(),
            attribute_delta: delta,
            modeled: true,
            ..Default::default()
        })
    }
    pub fn with_patches(&self, energy: f64, weather: &str, patches: &[Patch]) -> [f64; 4] {
        let mut p = self
            .before_patches(energy, weather)
            .map(|v| (v / 100.) as f32);
        let mut scale = 1f32;
        for patch in patches {
            for (a, v) in p.iter_mut().enumerate() {
                *v += (patch.attribute_delta[a] / 100.) as f32;
            }
            scale += patch.boost_param;
        }
        p.map(|v| (v * scale).max(0.01) as f64 * 100.)
    }
    pub fn before_patches(&self, energy: f64, weather: &str) -> [f64; 4] {
        let d = data();
        let mut p = self.base.map(|v| (v / 100.) as f32);
        if self.universal_nation {
            p = p.map(|v| v * (1. + 30. / 100.));
        }
        if self.strong_flank_nation
            && strong_flank_zone(&self.class, self.team, self.position)
        {
            p = p.map(|v| v * strong_flank_factor());
        }
        if self.red_cards != 0 {
            let r = (1. - value(&d["card2"]["param_reduction"]) * self.red_cards as f32).max(0.);
            p = p.map(|v| (v * r).max(0.01));
        }
        if energy < 50. {
            p = p.map(|v| v * (energy as f32 / 50.));
        }
        if weather == "rain" {
            p[1] *= value(&d["weather"]["rain"]["pass%"]);
        }
        if self.class == "gk" && self.tier > 0 && !self.goalkeeper {
            p = p.map(|v| v * value(&d["formation_bonus"]["gk_as_fp"]));
        }
        if self.class != "gk" && self.tier > 0 && self.goalkeeper {
            p[2] *= value(&d["formation_bonus"]["fp_as_gk"]);
        }
        if self.class == "fw" && self.tier > 1 && !self.team_turn && self.has_ball {
            p[3] *= value(&d["class_bonus"]["fw"]["cont%"]);
        }
        if class_zone(&self.class, self.team, self.position) {
            let c = &d["class_bonus"];
            match self.class.as_str() {
                "cm" => p[1] *= value(&c["cm"]["pass%"]),
                "dm" => {
                    p[1] *= value(&c["dm"]["pass%"]);
                    if self.interception as u16 + u16::from(value(&c["dm"]["intercept"]) != 0.) >= 4
                    {
                        p[2] *= value(&c["dm"]["atak4%"]);
                    }
                }
                "lf" | "rf" => {
                    p[0] *= value(&c["rf"]["prec%"]);
                    p[1] *= value(&c["rf"]["pass%"]);
                }
                _ => {}
            }
        }
        p.map(|v| v as f64 * 100.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independently_captured_goalkeeper_patches_match_native_attributes() {
        let rows: Vec<serde_json::Value> = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-attribute-goalkeepers.json"
        ))
        .unwrap();
        assert_eq!(rows.len(), 2);
        for r in rows {
            let m: NativeAttributes = serde_json::from_value(r["model"].clone()).unwrap();
            let patches: Vec<Patch> = serde_json::from_value(r["patches"].clone()).unwrap();
            assert!(patches.iter().all(|p| p.modeled));
            let actual = m.with_patches(
                r["energy"].as_f64().unwrap(),
                r["weather"].as_str().unwrap(),
                &patches,
            );
            for (a, v) in actual.iter().enumerate() {
                assert!((v - r["observed"][a].as_f64().unwrap()).abs() < 0.001);
            }
        }
    }
    #[test]
    fn independently_captured_outfield_attributes_match_pre_patch_rebuild() {
        let v: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/native-attribute-baseline.json"
        ))
        .unwrap();
        let rows = v["players"].as_array().unwrap();
        assert_eq!(rows.len(), 20);
        for r in rows {
            let m: NativeAttributes = serde_json::from_value(r["model"].clone()).unwrap();
            let actual = m.before_patches(
                r["energy"].as_f64().unwrap(),
                r["weather"].as_str().unwrap(),
            );
            for (a, value) in actual.iter().enumerate() {
                assert!(
                    (value - r["observed"][a].as_f64().unwrap()).abs() < 0.001,
                    "Native class {} at {:?}, attribute {a}",
                    m.class,
                    m.position
                );
            }
        }
    }
    #[test]
    fn native_role_and_possession_modifiers_are_distinct_from_learned_class() {
        let mut m = NativeAttributes {
            base: [10., 20., 30., 40.],
            class: "gk".into(),
            tier: 2,
            ..Default::default()
        };
        let p = m.before_patches(100., "normal");
        assert!((p[2] - 4.5).abs() < 0.00001);
        m.class = "fw".into();
        m.goalkeeper = true;
        assert!((m.before_patches(100., "normal")[2] - 15.).abs() < 0.00001);
        m.goalkeeper = false;
        m.has_ball = true;
        assert!((m.before_patches(100., "normal")[3] - 52.).abs() < 0.00001);
        m.team_turn = true;
        assert!((m.before_patches(100., "normal")[3] - 40.).abs() < 0.00001);
        m.has_ball = false;
        m.strong_flank_nation = true;
        m.position = [5, 0];
        assert!((m.before_patches(100., "normal")[2] - 39.).abs() < 0.00001);
    }
    #[test]
    fn zones_follow_native_team_mirroring_and_boundaries() {
        assert!(class_zone("lm", 0, [3, 0]));
        assert!(!class_zone("lm", 0, [3, 6]));
        assert!(class_zone("lm", 1, [8, 6]));
        assert!(class_zone("cm", 0, [3, 2]));
        assert!(!class_zone("cm", 0, [2, 2]));
        assert!(!class_zone("cm", 0, [0, 3]));
        assert!(class_zone("dm", 0, [3, 6]));
        assert!(class_zone("cf", 1, [1, 3]));
        assert!(!class_zone("gk", 0, [0, 3]));
    }
    #[test]
    fn rebuild_keeps_pre_clamp_values_and_native_modifier_order() {
        let mut m = NativeAttributes {
            base: [10., 20., 30., 40.],
            class: "cm".into(),
            tier: 2,
            team: 0,
            position: [4, 3],
            universal_nation: true,
            red_cards: 1,
            ..Default::default()
        };
        let p = m.before_patches(25., "rain");
        assert!((p[1] - 8.619).abs() < 0.00001);
        assert!((p[0] - 5.525).abs() < 0.00001);
        // A flat pressing penalty would clamp to 1; expiry must recover 5.525.
        assert_eq!((p[0] - 15.).max(1.), 1.);
        assert!((m.before_patches(25., "rain")[0] - 5.525).abs() < 0.00001);
        assert_eq!(m.before_patches(0., "rain"), [0.; 4]);
        m.class = "dm".into();
        m.position = [3, 3];
        m.interception = 3;
        assert!((m.before_patches(100., "normal")[2] - 49.725).abs() < 0.00001);
    }
    #[test]
    fn pressing_and_boost_patches_rebuild_before_the_final_minimum_clamp() {
        let m = NativeAttributes {
            base: [10., 20., 30., 40.],
            ..Default::default()
        };
        let press = Patch {
            id: "pressing_target".into(),
            attribute_delta: [-15., -15., 0., -15.],
            initial_skill_delta: -3.,
            passive_skill_delta: -3.,
            turn_age: Some(0),
            modeled: true,
            ..Default::default()
        };
        let block = Patch {
            id: "block_view".into(),
            boost_param: -0.5,
            modeled: true,
            ..Default::default()
        };
        let both = m.with_patches(25., "rain", &[press.clone(), block.clone()]);
        assert!((both[0] - 1.).abs() < 0.00001);
        assert!((both[1] - 1.).abs() < 0.00001);
        assert!((both[2] - 7.5).abs() < 0.00001);
        assert!((both[3] - 2.5).abs() < 0.00001);
        let expired = m.with_patches(25., "rain", &[block]);
        assert!((expired[0] - 2.5).abs() < 0.00001);
        assert!((expired[1] - 3.).abs() < 0.00001);
        // Removing the clamp/press cannot be modeled by adding 15 to 1.
        assert!((m.with_patches(25., "rain", &[])[0] - 5.).abs() < 0.00001);
    }
}
