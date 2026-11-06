use deckcraft_color::{ColorTransform, Rgba, apply};

#[test]
fn single_luminance_steps_keep_their_previous_results() {
    for c in [Rgba::rgb(14, 40, 65), Rgba::rgb(128, 128, 128), Rgba::BLACK, Rgba::WHITE] {
        let c = Rgba { a: 73, ..c };
        let (h, s, l) = c.to_hsl();
        for v in [i32::MIN, -50_000, 0, 20_000, 60_000, 100_000, i32::MAX] {
            let k = v as f64 / 100_000.0;
            assert_eq!(apply(c, &[ColorTransform::LumMod(v)]), Rgba::from_hsl(h, s, l * k, c.a));
            assert_eq!(apply(c, &[ColorTransform::LumOff(v)]), Rgba::from_hsl(h, s, l + k, c.a));
        }
    }
}

#[test]
fn luminance_clamps_each_step_without_losing_hue_or_alpha() {
    let c = Rgba { r: 14, g: 40, b: 65, a: 73 };
    let (h, s, _) = c.to_hsl();
    for steps in
        [[ColorTransform::LumOff(200_000), ColorTransform::LumMod(50_000)], [ColorTransform::LumMod(-100_000), ColorTransform::LumOff(50_000)]]
    {
        assert_eq!(apply(c, &steps), Rgba::from_hsl(h, s, 0.5, c.a));
    }
}

#[test]
fn other_transforms_end_luminance_and_gamma_runs() {
    let c = Rgba { r: 14, g: 40, b: 65, a: 73 };
    for separator in [
        ColorTransform::Alpha(50_000),
        ColorTransform::SatMod(80_000),
        ColorTransform::HueOff(60_000),
        ColorTransform::Gamma,
        ColorTransform::InvGamma,
    ] {
        let first = ColorTransform::LumMod(40_000);
        let last = ColorTransform::LumOff(60_000);
        let mid = apply(apply(c, &[first]), &[separator]);
        assert_eq!(apply(c, &[first, separator, last]), apply(mid, &[last]));
    }
    let steps = [ColorTransform::InvGamma, ColorTransform::LumMod(40_000), ColorTransform::Gamma];
    let staged = steps.iter().fold(c, |c, t| apply(c, &[*t]));
    assert_eq!(apply(c, &steps), staged);
}
