//! field_team.update_man resets skill additions, applies weather and focus,
//! then runs the ordered patch vector. Never reverse a rounded native sum.
use crate::{
    discipline::{Captured, Player},
    format::Result,
    play_calculator::{Footballer, SkillModifiers},
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Baseline {
    pub before_weather: f32,
    pub potential_bonus: f32,
}
impl Baseline {
    pub fn validate(&self) -> Result<()> {
        if [self.before_weather, self.potential_bonus]
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 1000.)
        {
            return Err("Invalid native skill baseline".into());
        }
        Ok(())
    }
}
pub(crate) fn validate(c: &Captured) -> Result<()> {
    for n in c.players.values() {
        if let Some(b) = &n.skill_baseline {
            b.validate()?;
        }
    }
    Ok(())
}
pub(crate) fn rebuild(p: &mut Footballer, n: &Player, weather: &str, gf: f64) -> Result<bool> {
    let Some(b) = &n.skill_baseline else {
        return Ok(false);
    };
    b.validate()?;
    let patches = n
        .native_patches
        .as_deref()
        .ok_or("Missing native patches for skill refresh")?;
    if patches.iter().any(|p| !p.modeled) {
        return Err("Unsupported native skill patch".into());
    }
    let m = p.skill_modifiers.get_or_insert(SkillModifiers {
        base: (5f32 + p.giftedness as f32 * gf as f32) as f64,
        before_weather: 0.,
        after_weather: 0.,
        initial_only: 0.,
        snow_penalty: None,
    });
    let snow = if weather == "snow" {
        crate::native_math::snow_penalty(
            m.base,
            b.before_weather as f64,
            p.energy,
            p.max_energy,
            gf,
        ) as f32
    } else {
        0.
    };
    let mut initial = b.before_weather - snow;
    let mut passive = b.before_weather;
    initial += b.potential_bonus;
    passive += b.potential_bonus;
    for patch in patches {
        initial += patch.initial_skill_delta as f32;
        passive += patch.passive_skill_delta as f32;
    }
    m.before_weather = b.before_weather as f64;
    m.after_weather = passive as f64 - b.before_weather as f64;
    m.initial_only = initial as f64 - passive as f64 + snow as f64;
    m.snow_penalty = Some(snow as f64);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn player() -> Footballer {
        serde_json::from_value(serde_json::json!({"id":1,"name":"Player","team":0,"class":"M","x":4,"y":3,"attributes":[10,20,30,40],"giftedness":0,"energy":100,"skill_modifiers":{"base":1,"before_weather":0,"after_weather":6.5,"initial_only":0,"snow_penalty":0}})).unwrap()
    }
    #[test]
    fn removing_patch_reconstructs_information_lost_in_rounded_native_sum() {
        let mut p = player();
        let n = Player {
            skill_baseline: Some(Baseline {
                before_weather: 0.,
                potential_bonus: f32::from_bits(0x3efffff8),
            }),
            native_patches: Some(vec![]),
            ..Default::default()
        };
        let delta_reversal = (6.5f64 - 6.) as f32;
        assert_eq!(crate::native_math::round(1. + delta_reversal), 2.);
        rebuild(&mut p, &n, "normal", 3.).unwrap();
        let exact = (p.skill_modifiers.as_ref().unwrap().after_weather) as f32;
        assert_eq!(exact.to_bits(), 0x3efffff8);
        assert_eq!(crate::native_math::round(1. + exact), 1.);
    }
    #[test]
    fn focus_follows_snow_and_patch_application_keeps_vector_order() {
        let mut p = player();
        p.energy = 48.;
        p.skill_modifiers.as_mut().unwrap().base = 9.;
        let n = Player {
            skill_baseline: Some(Baseline {
                before_weather: 0.,
                potential_bonus: 0.3,
            }),
            native_patches: Some(vec![
                crate::match_attributes::Patch {
                    id: "luck".into(),
                    initial_skill_delta: 6.,
                    passive_skill_delta: 6.,
                    modeled: true,
                    ..Default::default()
                },
                crate::match_attributes::Patch {
                    id: "pressing_target".into(),
                    passive_skill_delta: -3.,
                    modeled: true,
                    ..Default::default()
                },
            ]),
            ..Default::default()
        };
        rebuild(&mut p, &n, "snow", 3.).unwrap();
        let m = p.skill_modifiers.as_ref().unwrap();
        assert_eq!(
            m.snow_penalty,
            Some(1.),
            "focus0.3 is added after the snow reference"
        );
        let init = (m.before_weather + m.after_weather + m.initial_only - 1.) as f32;
        let passive = (m.before_weather + m.after_weather) as f32;
        assert_eq!(init.to_bits(), 0x40a9999a);
        assert_eq!(passive.to_bits(), 0x40533334);
        let original = serde_json::to_value(&p).unwrap();
        let mut bad = n.clone();
        bad.native_patches.as_mut().unwrap()[0].modeled = false;
        assert!(rebuild(&mut p, &bad, "snow", 3.).is_err());
        assert_eq!(serde_json::to_value(&p).unwrap(), original);
    }
}
