//! Script numeric values are floats. Keep bytecode operation boundaries and
//! normalized attribute units until the native multiplication by 100.
/// Native builtin at 0x1401C0FF0: promote input, add0.5, narrow, floorf.
pub(crate) fn round(value: f32) -> f32 {
    (value + 0.5).floor()
}
pub(crate) fn base_attribute(display: f64, energy: f64, weather: &str, a: usize) -> f32 {
    let mut v = (display / 100.) as f32;
    if energy < 50. {
        v *= energy as f32 / 50.;
    }
    if weather == "rain" && a == 1 {
        v *= 0.6;
    }
    v
}
pub(crate) fn effective_attribute(
    display: f64,
    post: f64,
    energy: f64,
    weather: &str,
    a: usize,
) -> f64 {
    (base_attribute(display, energy, weather, a) + (post / 100.) as f32) as f64 * 100.
}
pub(crate) fn attribute_roll(display: f64, factor: f64) -> u32 {
    round(((display / 100.) as f32 * factor as f32) * 100.).max(1.) as u32
}
pub(crate) fn add_attributes(a: f64, b: f64) -> f64 {
    ((a / 100.) as f32 + (b / 100.) as f32) as f64 * 100.
}
pub(crate) fn skill_base(base: f64, energy: f64, max: f64) -> f32 {
    (base as f32 * energy as f32) / max as f32
}
pub(crate) fn snow_penalty(base: f64, before: f64, energy: f64, max: f64, genius: f64) -> f64 {
    let reference = round(skill_base(base, energy, max) + before as f32).max(1.);
    (genius as f32 * 2.).min((reference - 3.).max(0.)) as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_round_narrows_after_half_addition_before_floor() {
        assert_eq!(round(-1.5), -1.);
        assert_eq!(round(f32::from_bits(0x3effffff)), 1.);
        assert_eq!(round(7.499999523162842), 7.);
    }
    #[test]
    fn native_attribute_below_half_must_not_be_decimal_normalized_upward() {
        let raw = f32::from_bits(0x3d999999);
        assert_eq!(raw, 0.07499999552965164_f32);
        assert_eq!(attribute_roll(raw as f64 * 100., 1.), 7);
        assert_eq!(crate::play_calculator::max_roll(raw as f64 * 100.), 7);
        let above = f32::from_bits(0x3d99999a);
        assert_eq!(attribute_roll(above as f64 * 100., 1.), 8);
    }
    #[test]
    fn live_inverse_conditions_and_residual_preserve_every_native_float_bit() {
        for bits in [
            0x3c23d70a, 0x3d999999, 0x3d99999a, 0x3eaaaaab, 0x3f199999, 0x3f800001, 0x40ffffff,
        ] {
            let raw = f32::from_bits(bits);
            for energy in [0., 1., 25., 49., 50., 100.] {
                for weather in ["normal", "rain"] {
                    for a in 0..4 {
                        let factor = crate::play_calculator::energy_factor(energy)
                            * crate::play_calculator::weather_factor(weather, a);
                        let input = if factor > 0. {
                            raw as f64 * 100. / factor
                        } else {
                            10.
                        };
                        let correction =
                            (raw - base_attribute(input, energy, weather, a)) as f64 * 100.;
                        assert_eq!(
                            ((effective_attribute(input, correction, energy, weather, a) / 100.)
                                as f32)
                                .to_bits(),
                            bits
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn native_skill_multiply_and_divide_each_round_to_single_precision() {
        let e = 58.33333206176758;
        assert!((6. * e / 100.) < 3.5);
        assert_eq!(skill_base(6., e, 100.), 3.5);
        assert_eq!(snow_penalty(11., 0., 59.09090805053711, 100., 3.), 4.);
    }
}
