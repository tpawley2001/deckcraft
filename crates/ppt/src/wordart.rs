//! WordArt ([MS-ODRAW] geometry text): an OfficeArt text shape keeps its words, font and style in
//! its own properties rather than in a client text box. DeckCraft shows it as a text body with the
//! matching preset text warp (ECMA-376 `ST_TextShapeType`).

use deckcraft_model::text::Align;

use crate::draw::{Props, prop};

/// What a WordArt shape's geometry text says.
#[derive(Clone, Debug, PartialEq)]
pub struct WordArt {
    /// The preset text warp.
    pub warp: &'static str,
    /// One entry per line (paragraph).
    pub lines: Vec<String>,
    pub font: Option<String>,
    /// Points.
    pub size: f64,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    /// How every line sits in the box (`gtextAlign`).
    pub align: Align,
}

/// Preset warps for shape types 136 (`msosptTextPlainText`) to 175 (`msosptTextCanDown`).
const WARPS: [&str; 40] = [
    "textPlain",
    "textStop",
    "textTriangle",
    "textTriangleInverted",
    "textChevron",
    "textChevronInverted",
    "textRingInside",
    "textRingOutside",
    "textArchUp",
    "textArchDown",
    "textCircle",
    "textButton",
    "textArchUpPour",
    "textArchDownPour",
    "textCirclePour",
    "textButtonPour",
    "textCurveUp",
    "textCurveDown",
    "textCascadeUp",
    "textCascadeDown",
    "textWave1",
    "textWave2",
    "textDoubleWave1",
    "textWave4",
    "textInflate",
    "textDeflate",
    "textInflateBottom",
    "textDeflateBottom",
    "textInflateTop",
    "textDeflateTop",
    "textDeflateInflate",
    "textDeflateInflateDeflate",
    "textFadeRight",
    "textFadeLeft",
    "textFadeUp",
    "textFadeDown",
    "textSlantUp",
    "textSlantDown",
    "textCanUp",
    "textCanDown",
];

/// The preset warp of a WordArt shape type, `None` for other shapes.
pub fn warp_of(shape_type: u16) -> Option<&'static str> {
    match shape_type {
        24..=31 => Some("textPlain"),
        136..=175 => WARPS.get(usize::from(shape_type - 136)).copied(),
        _ => None,
    }
}

/// The geometry text of a WordArt shape, `None` when it is not WordArt or has no text.
pub fn word_art(shape_type: u16, props: &Props) -> Option<WordArt> {
    let warp = warp_of(shape_type)?;
    let text = props.string(prop::GTEXT_UNICODE)?;
    let lines: Vec<String> = text.replace("\r\n", "\n").split(['\r', '\n']).map(str::to_owned).collect();
    let size = props.fixed(prop::GTEXT_SIZE).filter(|s| s.is_finite() && *s > 0.0).map_or(36.0, |s| s.min(4000.0));
    Some(WordArt {
        warp,
        lines,
        font: props.string(prop::GTEXT_FONT),
        size,
        bold: props.flag(prop::GTEXT_BOOLS, 5),
        italic: props.flag(prop::GTEXT_BOOLS, 4),
        underline: props.flag(prop::GTEXT_BOOLS, 3),
        strike: props.flag(prop::GTEXT_BOOLS, 0),
        align: align_of(props.get(prop::GTEXT_ALIGN)),
    })
}

/// The paragraph alignment of a `gtextAlign` value (an MSOTXALIGN); absent or invalid is centre.
fn align_of(value: Option<u32>) -> Align {
    match value {
        Some(2) => Align::Left,
        Some(3) => Align::Right,
        Some(4) => Align::Distributed,
        Some(5) => Align::Justify,
        // 0 (stretch), 1 (centre), absent and anything else.
        _ => Align::Center,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warp_table_covers_every_type() {
        assert_eq!(warp_of(136), Some("textPlain"));
        assert_eq!(warp_of(144), Some("textArchUp"));
        assert_eq!(warp_of(175), Some("textCanDown"));
        assert_eq!(warp_of(176), None);
        assert_eq!(warp_of(1), None);
        assert_eq!(warp_of(31), Some("textPlain"));
    }

    #[test]
    fn no_text_is_not_word_art() {
        let mut p = Props::default();
        p.set(prop::GTEXT_SIZE, 40 << 16);
        assert_eq!(word_art(136, &p), None);
    }

    #[test]
    fn gtext_align_values() {
        assert_eq!(align_of(None), Align::Center);
        assert_eq!(align_of(Some(0)), Align::Center);
        assert_eq!(align_of(Some(1)), Align::Center);
        assert_eq!(align_of(Some(2)), Align::Left);
        assert_eq!(align_of(Some(3)), Align::Right);
        assert_eq!(align_of(Some(4)), Align::Distributed);
        assert_eq!(align_of(Some(5)), Align::Justify);
        assert_eq!(align_of(Some(u32::MAX)), Align::Center);
    }
}
