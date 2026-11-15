//! Light rigs (`a:lightRig rig= dir=`) and materials (`a:sp3d prstMaterial=`) for 3-D shapes:
//! how bright a surface is for its normal.
//!
//! The three-point rig with the matte material is fitted to PowerPoint's exports (see
//! [`crate::bevel`]): `c · (0.453 + 0.731 · max(0, n · L)) + 14.7` with the key light from the upper
//! left. Chilly translucent powder and dark edge front faces are also fitted to export colours.
//! The remaining pairs are modelled, not measured: each rig is a set of
//! directional lights with an ambient level and a colour tint, each material scales the diffuse
//! and ambient terms and adds a specular highlight.

use deckcraft_color::Rgba;

/// A light rig and material: what lights a 3-D surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Lighting {
    /// Unit directions from the surface towards each light (x right, y down, z to the viewer)
    /// and their strengths.
    pub lights: Vec<([f64; 3], f64)>,
    pub ambient: f64,
    pub diffuse: f64,
    /// Constant light per channel (the three-point rig has a measured lift of 14.7).
    pub lift: [f64; 3],
    /// Colour of the light, per channel.
    pub tint: [f64; 3],
    pub specular: f64,
    pub shininess: f64,
    /// `flat`: no shading at all.
    pub flat: bool,
}

fn dir(az: f64, el: f64) -> [f64; 3] {
    let (az, el) = (az.to_radians(), el.to_radians());
    [el.cos() * az.cos(), el.cos() * az.sin(), el.sin()]
}

fn value_after<'a>(raw: &'a str, key: &str) -> Option<&'a str> {
    let s = raw.find(key)? + key.len();
    let rest = raw.get(s..)?;
    rest.get(..rest.find('"')?)
}

/// The rig's lights as (azimuth, elevation, strength), its ambient level and tint.
fn rig(name: &str) -> (Vec<(f64, f64, f64)>, f64, [f64; 3]) {
    const WHITE: [f64; 3] = [1.0, 1.0, 1.0];
    match name {
        "balanced" => (vec![(240.0, 40.0, 0.75), (300.0, 40.0, 0.35), (90.0, 30.0, 0.25)], 0.47, WHITE),
        "soft" => (vec![(270.0, 60.0, 0.6)], 0.58, WHITE),
        "harsh" => (vec![(225.0, 30.0, 1.15)], 0.3, WHITE),
        "flood" => (vec![(270.0, 70.0, 0.8), (240.0, 40.0, 0.35)], 0.5, WHITE),
        "contrasting" => (vec![(210.0, 30.0, 1.05), (30.0, 20.0, 0.3)], 0.33, WHITE),
        "morning" => (vec![(240.0, 35.0, 0.9)], 0.45, [1.0, 0.95, 0.85]),
        "sunrise" => (vec![(200.0, 20.0, 0.95)], 0.42, [1.0, 0.88, 0.75]),
        "sunset" => (vec![(340.0, 20.0, 0.95)], 0.42, [1.0, 0.82, 0.7]),
        "chilly" => (vec![(240.0, 45.0, 0.85)], 0.45, [0.88, 0.94, 1.0]),
        "freezing" => (vec![(240.0, 45.0, 0.85)], 0.45, [0.8, 0.9, 1.0]),
        "twoPt" => (vec![(225.0, 45.0, 0.8), (315.0, 45.0, 0.45)], 0.42, WHITE),
        "glow" => (vec![(270.0, 85.0, 0.55)], 0.68, WHITE),
        "brightRoom" => (vec![(270.0, 60.0, 0.45)], 0.75, WHITE),
        // threePt and the legacy rigs.
        _ => (vec![(240.0, 45.0, 1.0)], 0.453, WHITE),
    }
}

/// The rig direction (`dir`) turns the lights about the view axis.
fn dir_turn(d: &str) -> f64 {
    match d {
        "tr" => 45.0,
        "r" => 90.0,
        "br" => 135.0,
        "b" => 180.0,
        "bl" => 225.0,
        "l" => 270.0,
        "tl" => 315.0,
        _ => 0.0,
    }
}

/// The light rig's revolution about the view axis in degrees: `rev` of the `a:rot` child of
/// `a:lightRig` (ECMA-376 Part 1, 20.1.5.9 / 20.1.5.11; 60000ths of a degree), 0 when absent. Only the
/// rig's own `a:rot` counts, not the camera's. A positive `rev` turns the lights the same way as the
/// rig direction does (`dir="t"` → `"tr"` → `"r"`, clockwise on the slide): in PowerPoint's exports,
/// `rev` 125° under `threePt dir="t"` darkens the top bevel and lights the right bevel brightest.
/// `lat` and `lon` (tilting the rig out of the view plane) are not modelled.
fn rig_revolution(raw: &str) -> f64 {
    let Some(start) = raw.find("<a:lightRig") else { return 0.0 };
    let Some(rest) = raw.get(start..) else { return 0.0 };
    let Some(open_end) = rest.find('>') else { return 0.0 };
    if rest.get(..open_end).is_some_and(|t| t.ends_with('/')) {
        return 0.0;
    }
    let Some(body) = rest.get(open_end..) else { return 0.0 };
    let body = body.get(..body.find("</a:lightRig>").unwrap_or(body.len())).unwrap_or("");
    let Some(rot) = body.find("<a:rot").and_then(|i| body.get(i..)) else { return 0.0 };
    let rot = rot.get(..rot.find('>').unwrap_or(rot.len())).unwrap_or("");
    value_after(rot, " rev=\"")
        .and_then(|v| v.trim().parse::<i64>().ok())
        .map(|v| (v.rem_euclid(21_600_000)) as f64 / 60_000.0)
        .filter(|d| d.is_finite())
        .unwrap_or(0.0)
}

impl Lighting {
    /// The lighting of 3-D XML kept from the file; the three-point rig and warm matte material
    /// when unset.
    pub fn from_raw(raw: &str) -> Lighting {
        let rig_name = value_after(raw, "rig=\"").unwrap_or("threePt");
        let turn = dir_turn(value_after(raw, " dir=\"").unwrap_or("t")) + rig_revolution(raw);
        let material = value_after(raw, "prstMaterial=\"").unwrap_or("warmMatte");
        let (lights, ambient, tint) = rig(rig_name);
        let (dk, ak, specular, shininess) = match material {
            "plastic" => (1.0, 1.0, 0.45, 24.0),
            "metal" => (0.8, 0.9, 0.7, 40.0),
            "softmetal" => (0.9, 0.95, 0.35, 12.0),
            "powder" | "translucentPowder" => (0.85, 1.12, 0.0, 1.0),
            "dkEdge" => (1.12, 0.8, 0.1, 8.0),
            "softEdge" => (0.9, 1.08, 0.05, 6.0),
            "clear" => (0.9, 1.0, 0.6, 50.0),
            _ => (1.0, 1.0, 0.0, 1.0),
        };
        let mut lighting = Lighting {
            lights: lights.into_iter().map(|(az, el, s)| (dir(az + turn, el), s)).collect(),
            ambient: ambient * ak,
            diffuse: 0.731 * dk,
            lift: [14.7; 3],
            tint,
            specular,
            shininess,
            flat: rig_name == "flat" || material == "flat",
        };
        match (rig_name, material) {
            ("chilly", "translucentPowder") => {
                // Four opaque fill samples from PowerPoint PDF exports fit these channel
                // gains and constant light terms. Keep the rig's normal-dependent diffuse
                // response, normalizing its front face to the measured gains.
                let front = lighting.factor([0.0, 0.0, 1.0]);
                lighting.tint = [0.6825 / front, 0.6954 / front, 0.7200 / front];
                lighting.lift = [78.1, 77.1, 77.7];
            }
            ("chilly", "dkEdge") => {
                // The measured (208,227,234) fill lights to about (205,222,242) before
                // compositing. Retain the material's diffuse and specular responses;
                // the chilly tint needs less red/green attenuation and more blue.
                lighting.tint = [1.01, 1.012, 1.083];
            }
            _ => {}
        }
        lighting
    }

    /// The lighting of a legacy 3-D shape under the `legacyFlat3` rig (PowerPoint 97-2003 3-D
    /// shapes), or `None` for other rigs. One light from the right, a little up and towards the
    /// viewer, with no specular term and no constant lift (black stays black), fitted to
    /// PowerPoint's exports: the front face draws 0.75 × its fill colour, and under
    /// `legacyObliqueTopRight` the top side (drawn with [`Lighting::shade_side`]) 0.58 × the side
    /// colour, the right side 0.87 ×. The rig direction turns the light like the other rigs'.
    pub fn legacy_oblique(raw: &str) -> Option<Lighting> {
        if value_after(raw, "rig=\"")? != "legacyFlat3" {
            return None;
        }
        // With a = ambient, D = diffuse · L and k = 1/√2: face a + Dz = 0.75; right side
        // k·a + k·(Dx + Dz) = 0.87; top side k·a + k·(Dz − Dy) = 0.58.
        const AMBIENT: f64 = 0.41;
        let k = std::f64::consts::FRAC_1_SQRT_2;
        let dz = 0.75 - AMBIENT;
        let d = [0.87 / k - AMBIENT - dz, dz + AMBIENT - 0.58 / k, dz];
        let diffuse = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let (sin, cos) = dir_turn(value_after(raw, " dir=\"").unwrap_or("t")).to_radians().sin_cos();
        let l = [d[0] / diffuse, d[1] / diffuse, d[2] / diffuse];
        Some(Lighting {
            lights: vec![([l[0] * cos - l[1] * sin, l[0] * sin + l[1] * cos, l[2]], 1.0)],
            ambient: AMBIENT,
            diffuse,
            lift: [0.0; 3],
            tint: [1.0; 3],
            specular: 0.0,
            shininess: 1.0,
            flat: false,
        })
    }

    /// The diffuse brightness factor for unit normal `n` (the three-point matte rig: 0.453 +
    /// 0.731 · max(0, n · L)).
    pub fn factor(&self, n: [f64; 3]) -> f64 {
        if self.flat {
            return 1.0;
        }
        let dot = |l: &[f64; 3]| (n[0] * l[0] + n[1] * l[1] + n[2] * l[2]).max(0.0);
        self.ambient + self.diffuse * self.lights.iter().map(|(l, s)| s * dot(l)).sum::<f64>()
    }

    /// The specular highlight (0–1) for unit normal `n`, seen from the front.
    pub fn highlight(&self, n: [f64; 3]) -> f64 {
        if self.flat || self.specular <= 0.0 {
            return 0.0;
        }
        self.lights
            .iter()
            .map(|(l, s)| {
                let h = [l[0], l[1], l[2] + 1.0];
                let len = (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt().max(1e-9);
                let d = ((n[0] * h[0] + n[1] * h[1] + n[2] * h[2]) / len).max(0.0);
                s * d.powf(self.shininess)
            })
            .sum::<f64>()
            * self.specular
    }

    /// The rig as a camera turned by `turn` sees it: the lights stay put in the scene, so their
    /// directions turn with the surfaces' normals.
    pub fn turned(&self, turn: impl Fn([f64; 3]) -> [f64; 3]) -> Lighting {
        Lighting { lights: self.lights.iter().map(|(l, s)| (turn(*l), *s)).collect(), ..self.clone() }
    }

    /// Colour `c` lit on a surface with unit normal `n`.
    pub fn shade(&self, c: Rgba, n: [f64; 3]) -> Rgba {
        self.shade_with(c, n, self.factor(n))
    }

    /// Colour `c` lit on a surface with unit normal `n` that the camera sees edge-on to some
    /// degree (an extrusion's side): the ambient term, fitted on surfaces facing the viewer, falls
    /// off with how squarely it faces the viewer (`n.z`).
    pub fn shade_side(&self, c: Rgba, n: [f64; 3]) -> Rgba {
        let face_on = n[2].clamp(0.0, 1.0);
        self.shade_with(c, n, self.factor(n) - self.ambient * (1.0 - face_on))
    }

    fn shade_with(&self, c: Rgba, n: [f64; 3], f: f64) -> Rgba {
        if self.flat {
            return c;
        }
        let hi = self.highlight(n) * 255.0;
        let ch = |v: u8, t: f64, lift: f64| (f64::from(v) * f * t + lift + hi).round().clamp(0.0, 255.0) as u8;
        Rgba::rgba(ch(c.r, self.tint[0], self.lift[0]), ch(c.g, self.tint[1], self.lift[1]), ch(c.b, self.tint[2], self.lift[2]), c.a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_flat3_oblique_sides_match_the_measured_factors() {
        let l = Lighting::legacy_oblique(r#"<a:lightRig rig="legacyFlat3" dir="t"/>"#).unwrap();
        let k = std::f64::consts::FRAC_1_SQRT_2;
        let top = l.shade_side(Rgba::rgb(200, 0, 0), [0.0, -k, k]);
        let right = l.shade_side(Rgba::rgb(200, 0, 0), [k, 0.0, k]);
        assert!((f64::from(top.r) - 0.58 * 200.0).abs() <= 2.0, "{top:?}");
        assert!((f64::from(right.r) - 0.87 * 200.0).abs() <= 2.0, "{right:?}");
        assert_eq!((top.g, right.b), (0, 0), "black stays black");
        let face = l.shade(Rgba::rgb(255, 255, 255), [0.0, 0.0, 1.0]);
        assert!((f64::from(face.r) - 0.75 * 255.0).abs() <= 2.0, "{face:?}");
        assert!(Lighting::legacy_oblique(r#"<a:lightRig rig="threePt" dir="t"/>"#).is_none());
    }

    #[test]
    fn rig_rotation_reads_only_the_light_rigs_rev() {
        let rig = |inner: &str| {
            format!(
                r#"<a:scene3d><a:camera prst="orthographicFront"><a:rot lat="0" lon="0" rev="5400000"/></a:camera><a:lightRig rig="threePt" dir="t">{inner}</a:lightRig></a:scene3d>"#
            )
        };
        assert_eq!(rig_revolution(&rig("")), 0.0, "the camera's rot is not the rig's");
        assert_eq!(rig_revolution(r#"<a:camera><a:rot rev="60000"/></a:camera><a:lightRig rig="threePt" dir="t"/>"#), 0.0);
        assert_eq!(rig_revolution(&rig(r#"<a:rot lat="0" lon="0" rev="7500000"/>"#)), 125.0);
        assert_eq!(rig_revolution(&rig(r#"<a:rot rev="-5400000"/>"#)), 270.0);
        assert_eq!(rig_revolution(&rig(r#"<a:rot rev="junk"/>"#)), 0.0);
        // rev 90 degrees turns the rig like dir="r".
        let turned = Lighting::from_raw(&rig(r#"<a:rot lat="0" lon="0" rev="5400000"/>"#));
        let right = Lighting::from_raw(r#"<a:lightRig rig="threePt" dir="r"/>"#);
        for ((a, _), (b, _)) in turned.lights.iter().zip(&right.lights) {
            assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9), "{a:?} vs {b:?}");
        }
    }

    #[test]
    fn three_point_matte_is_the_measured_formula() {
        let l = Lighting::from_raw(r#"<a:lightRig rig="threePt" dir="t"/>"#);
        let n = [0.0, 0.0, 1.0];
        let expect = 0.453 + 0.731 * 45f64.to_radians().sin();
        assert!((l.factor(n) - expect).abs() < 1e-9);
        assert_eq!(l.highlight(n), 0.0);
        let c = l.shade(Rgba::rgb(100, 100, 100), n);
        assert_eq!(c.r, (100.0 * expect + 14.7_f64).round() as u8);
    }

    #[test]
    fn chilly_calibrated_materials_keep_away_facing_surfaces_darker() {
        for material in ["translucentPowder", "dkEdge"] {
            for direction in ["t", "r", "b", "l"] {
                let l = Lighting::from_raw(&format!(r#"rig="chilly" dir="{direction}" prstMaterial="{material}""#));
                let fill = Rgba::rgba(79, 129, 189, 230);
                let front = l.shade(fill, [0.0, 0.0, 1.0]);
                // Opposite the key's horizontal direction, at several bevel slopes.
                let key = dir(240.0 + dir_turn(direction), 0.0);
                for angle in [15.0_f64, 45.0, 90.0] {
                    let (s, c) = angle.to_radians().sin_cos();
                    let normal = [-key[0] * s, -key[1] * s, c];
                    for shaded in [l.shade(fill, normal), l.shade_side(fill, normal)] {
                        assert!(
                            shaded.r < front.r && shaded.g < front.g && shaded.b < front.b,
                            "{material} {direction} {angle}: {shaded:?} vs {front:?}"
                        );
                        assert_eq!(shaded.a, fill.a);
                    }
                }
            }
        }
    }

    #[test]
    fn rigs_and_materials_differ_as_named() {
        let face = [0.0, 0.0, 1.0];
        let f = |raw: &str| Lighting::from_raw(raw).factor(face);
        assert!(f(r#"rig="brightRoom""#) > f(r#"rig="threePt""#), "a bright room is brighter");
        assert!(f(r#"rig="harsh""#) < f(r#"rig="soft""#) + 0.2);
        assert_eq!(Lighting::from_raw(r#"rig="flat""#).shade(Rgba::rgb(10, 20, 30), face), Rgba::rgb(10, 20, 30));
        // Metal shines where plastic shines less and matte not at all.
        let up_left = {
            let d = dir(240.0, 45.0);
            let h = [d[0], d[1], d[2] + 1.0];
            let l = (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt();
            [h[0] / l, h[1] / l, h[2] / l]
        };
        let hi = |m: &str| Lighting::from_raw(&format!(r#"prstMaterial="{m}""#)).highlight(up_left);
        assert!(hi("metal") > hi("plastic") && hi("plastic") > 0.0 && hi("matte") == 0.0);
        // Turning the rig to the right moves the key light: a right-facing surface gets brighter.
        let right = [0.7, 0.0, 0.7];
        assert!(Lighting::from_raw(r#"rig="threePt" dir="r""#).factor(right) > Lighting::from_raw(r#"rig="threePt" dir="t""#).factor(right));
        // Sunset is warm.
        let warm = Lighting::from_raw(r#"rig="sunset""#).shade(Rgba::rgb(200, 200, 200), face);
        assert!(warm.r > warm.b);
    }

    #[test]
    fn a_side_tilted_towards_the_viewer_is_darker_than_its_colour() {
        // An up-facing side seen from 30 degrees above, lit by the three-point rig from the top
        // that stays in the scene: PowerPoint draws it at about 0.75 x its colour.
        let (s, c) = (30f64.to_radians().sin(), 30f64.to_radians().cos());
        let tilt = |v: [f64; 3]| [v[0], v[1] * c - v[2] * -s, v[1] * -s + v[2] * c];
        let l = Lighting::from_raw(r#"<a:lightRig rig="threePt" dir="t"/>"#).turned(tilt);
        let side = l.shade_side(Rgba::rgb(0xC0, 0x50, 0x4D), tilt([0.0, -1.0, 0.0]));
        assert!((f64::from(side.r) / 192.0 - 0.75).abs() < 0.08, "{side:?}");
        assert!(side.r < 0xC0 && side.g < 0x50 + 15, "{side:?}");
        // Facing the viewer, a side is lit like a face.
        let front = [0.0, 0.0, 1.0];
        assert_eq!(l.shade_side(Rgba::rgb(100, 100, 100), front), l.shade(Rgba::rgb(100, 100, 100), front));
    }
}
