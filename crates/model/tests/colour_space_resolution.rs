use deckcraft_color::{ColorScheme, ColorTransform, Rgba};
use deckcraft_model::{ColorBase, ColorRef};

#[test]
fn source_coordinates_resolve_like_the_previous_import_conversion() {
    let scheme = ColorScheme { name: String::new(), colors: [Rgba::BLACK; 12], system_colors: Default::default() };
    let mods = vec![ColorTransform::Shade(70_000), ColorTransform::Tint(20_000), ColorTransform::Alpha(80_000)];
    for (r, g, b) in [(12345, 45678, 78901), (0, 313, 314), (-25000, 150000, 50000), (i32::MIN, i32::MAX, 0)] {
        let previous_channel = |v: i32| {
            let v = (v as f64 / 100_000.0).clamp(0.0, 1.0);
            if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
        };
        let previous = Rgba::from_f64(previous_channel(r), previous_channel(g), previous_channel(b), 1.0);
        let c = ColorRef { base: ColorBase::ScRgb { r, g, b }, mods: mods.clone() };
        assert_eq!(c.resolve(&scheme, None), deckcraft_color::apply(previous, &mods));
        let decoded: ColorRef = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(decoded, c);
    }
    for (hue, sat, lum) in [(1234567, 45678, 67890), (0, -25000, 150000), (21599999, 100000, 50000)] {
        let previous = Rgba::from_hsl(hue as f64 / 60_000.0, sat as f64 / 100_000.0, lum as f64 / 100_000.0, 255);
        let c = ColorRef { base: ColorBase::Hsl { hue, sat, lum }, mods: mods.clone() };
        assert_eq!(c.resolve(&scheme, None), deckcraft_color::apply(previous, &mods));
        let decoded: ColorRef = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(decoded, c);
    }
}

#[test]
fn old_native_rgb_without_mods_still_loads() {
    let c: ColorRef = serde_json::from_str(r#"{"base":{"kind":"rgb","rgb":{"r":18,"g":52,"b":86,"a":255}}}"#).unwrap();
    assert_eq!(c, ColorRef::rgb(Rgba::rgb(18, 52, 86)));
}
