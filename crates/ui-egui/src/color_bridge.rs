//! The shared colour widgets speak craft-drawingml's colour types; the document model keeps its
//! own (`deckcraft-color`) with the same serialized shape. These convert between the two.

use serde::Serialize;
use serde::de::DeserializeOwned;

/// `value` as the other crate's type with the same serialized form, if it has one there (a
/// transform only the model knows, such as gamma, has none in the widgets' set).
pub(crate) fn bridge<T: Serialize, U: DeserializeOwned>(value: &T) -> Option<U> {
    serde_json::to_value(value).ok().and_then(|v| serde_json::from_value(v).ok())
}

/// The document's colour scheme as the colour widgets show it.
pub(crate) fn scheme_for_widgets(scheme: &deckcraft_model::ColorScheme) -> craft::drawingml::color::ColorScheme {
    bridge(scheme).unwrap_or_else(|| craft::drawingml::color::ColorScheme {
        name: scheme.name.clone(),
        colors: scheme.colors.map(rgba_for_widgets),
        extra: Vec::new(),
        tints: Default::default(),
        computed_tints: true,
    })
}

/// A model colour as the widgets' colour.
pub(crate) fn rgba_for_widgets(c: deckcraft_model::Rgba) -> craft::drawingml::color::Rgba {
    craft::drawingml::color::Rgba { r: c.r, g: c.g, b: c.b, a: c.a }
}

/// A widget colour as the model's colour.
pub(crate) fn rgba_for_model(c: craft::drawingml::color::Rgba) -> deckcraft_model::Rgba {
    deckcraft_model::Rgba { r: c.r, g: c.g, b: c.b, a: c.a }
}
