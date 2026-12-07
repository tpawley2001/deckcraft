//! The DeckCraft renderer: draws slides, layouts and masters with `vello_cpu`.
//!
//! One code path serves the editor canvas, thumbnails, image/PDF-raster export and the slide show:
//! [`render_slide`] draws the background, the master and layout graphics, then the slide's shapes
//! (fills with theme shading, gradients, pictures, outlines with dashes and arrowheads, shadows,
//! glow and soft edges, text, tables, charts, groups), optionally with per-shape animation state.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod bevel;
mod camera;
pub mod canvas;
mod chart;
mod chart3d;
mod chart_date;
mod chart_levels;
mod chartex;
mod colr;
mod extrude;
mod legacy3d;
mod light;
mod pie3d;

mod compound;
mod extent;
mod images;
mod metafile;
mod morph_path;
mod morph_text;
mod notes_page;
mod paint;
mod pattern;

mod pathgrad;
mod placed;
mod radar;
mod ramp;
mod rectgrad;
mod surface;
mod table;
mod transition;
mod warp;

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_fonts::FontDb;
use deckcraft_geom::preset::{self, FillMode, Geometry, SubPath};
use deckcraft_model::resolve::{self, Ctx};
use deckcraft_model::style::{Effects, Fill, Line};
use deckcraft_model::text::TextBody;
use deckcraft_model::{Geom, PhType, Presentation, Shape, ShapeId, ShapeKind, Slide};
use deckcraft_text::datetime::{self, DateTime};
use deckcraft_text::{Fields, Opts};
use kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape as _, Vec2};
use vello_common::filter_effects::{EdgeMode, Filter, FilterPrimitive};
use vello_cpu::{RenderContext, Resources, peniko};

pub use canvas::{Canvas, CanvasImage, Fallback, Mark, Paint, missing_picture};
pub use deckcraft_anim::{transition_frame, transition_layers, uses_slide_parts};
pub use extent::{Region, TILE, layout_extent, pasteboard_region, slide_extent};
pub use images::{decode as decode_image, gif_frame, png_is_whole};
pub use morph_path::PathMorph;
pub use morph_text::TextMorph;
pub use notes_page::render_notes_page_text;
pub use pattern::{is_fg as pattern_is_fg, presets as pattern_presets, tile as pattern_tile};
pub use placed::{
    Placed, PlacedHover, PlacedLink, PlacedShape, PlacedText, notes_page_text_shapes, place_master_texts, place_notes_page_texts, place_slide,
    place_slide_with, text_outline,
};
pub use table::cell_body as table_cell_body;
pub use table::cell_rects as table_cell_rects;
pub use table::row_heights as table_row_heights;
pub use table::{CellLook as TableCellLook, look as table_cell_look};
pub use transition::{SlideParts, composite_transition, render_transition};

mod geometry;
mod opts;
mod raster;
mod renderer;
mod slide;
mod stroke;
mod text_draw;
mod text_line;

use geometry::shade;
pub use geometry::{camera_turn, crop_dest, crop_pixels, parse_path, shape_geometry};
pub(crate) use geometry::{color, scale_of};
use opts::SlideFields;
pub use opts::{ParaState, RenderOpts, ShapeState, TextStates};
pub use raster::{Image, MAX_SIDE, dpi_for_scale, image_dpi};
#[cfg(test)]
use renderer::RENDERER;
pub use renderer::Renderer;
pub use slide::{
    SlidePart, draw_slide, needs_filters, panics_caught, render_blend, render_layout, render_shape, render_shape_tight, render_shapes,
    render_shapes_scaled, render_slide, render_slide_drawn, render_slide_part,
};
pub(crate) use stroke::stroke;
#[cfg(test)]
use stroke::{MAX_DASHES, dash_with_caps, head_size, limit_dash_count, trim_ends};
use text_draw::preview_empty_bullets;
pub(crate) use text_draw::{draw_glyph, fill_deco, glyph, glyph_place};
pub use text_draw::{draw_layout, draw_layout_states, draw_layout_with, draw_text, text_transform, text_warp};
pub use text_line::render_text_line;

#[cfg(test)]
mod tests;

// Protected acceptance test, kept as written.
#[cfg(test)]
#[rustfmt::skip]
mod tests_empty_field_text;

#[cfg(test)]
mod tests_hairline_floor;
#[cfg(test)]
mod tests_legacy_oblique;
#[cfg(test)]
mod tests_legacy_oblique_face;
#[cfg(test)]
mod tests_legacy_oblique_sides;
#[cfg(test)]
mod tests_lightrig_rev;
#[cfg(test)]
mod tests_metafile_cosmetic_dot;
#[cfg(test)]
mod tests_metafile_crop_clip;
#[cfg(test)]
mod tests_metafile_dot_floor;
#[cfg(test)]
mod tests_metafile_hairline;
#[cfg(test)]
mod tests_metafile_window_unit;
#[cfg(test)]
mod tests_metafile_xor_mask;
#[cfg(test)]
mod tests_text_camera_pivot;
#[cfg(test)]
mod tests_text_oblique_extrusion;
#[cfg(test)]
mod tests_text_picture_fill;
#[cfg(test)]
mod tests_wild;
#[cfg(test)]
mod tests_wmf_masknot_mask;
#[cfg(test)]
mod tests_wmf_mergepaint;

#[cfg(test)]
mod tests_effect_holes;

#[cfg(test)]
mod tests_units;

#[cfg(test)]
mod tests_gradient_alpha_ramp;

#[cfg(test)]
mod tests_vector;

#[cfg(test)]
mod tests_legacy_perspective;

#[cfg(test)]
mod tests_legacy_viewpoint;

#[cfg(test)]
mod tests_placed_group;

#[cfg(test)]
mod mt_tests {
    use super::*;

    /// Regression: multithreaded rendering of a slide with shadows panicked inside vello_cpu.
    #[test]
    fn effects_render_with_threads_requested() {
        let mut s = deckcraft_model::Presentation::default();
        let sl = std::sync::Arc::make_mut(&mut s.slides[0]);
        let mut sh = deckcraft_model::Shape {
            id: ShapeId(900),
            xfrm: Some(deckcraft_geom::Xfrm::new(10.0, 10.0, 100.0, 100.0)),
            style: Some(deckcraft_model::ShapeStyle::accent(deckcraft_color::SchemeSlot::Accent1)),
            ..Default::default()
        };
        sh.effects = Some(deckcraft_model::Effects { soft_edge: Some(5.0), ..Default::default() });
        sl.shapes.push(sh);
        assert!(needs_filters(&s, &s.slides[0]));
        let img = RENDERER.with(|r| r.borrow_mut().slide(&s, &s.slides[0], 0, &RenderOpts { scale: 0.5, threads: 4, ..Default::default() }));
        assert_eq!(img.width, 480);
        // The shape itself is drawn (not a blank fallback).
        assert_ne!(img.pixel(30, 30), [255, 255, 255, 255]);
    }
}

#[cfg(test)]
mod tests_chart_3d_column_layout;
#[cfg(test)]
mod tests_chart_3d_legend;
#[cfg(test)]
mod tests_chart_3d_value_unit;
#[cfg(test)]
mod tests_chart_area;
#[cfg(test)]
mod tests_chart_auto_slant;
#[cfg(test)]
mod tests_chart_axis_label_rot;
#[cfg(test)]
mod tests_chart_axis_text_size;
#[cfg(test)]
mod tests_chart_bar_cat_gutter;
#[cfg(test)]
mod tests_chart_bar_label_gap;
#[cfg(test)]
mod tests_chart_bar_value_overhang;
#[cfg(test)]
mod tests_chart_bar_value_unit;
#[cfg(test)]
mod tests_chart_box_axis;
#[cfg(test)]
mod tests_chart_bubble_auto_pad;
#[cfg(test)]
mod tests_chart_bubble_axis;
#[cfg(test)]
mod tests_chart_bubble_axis_fit;
#[cfg(test)]
mod tests_chart_cat_label_ellipsis;
#[cfg(test)]
mod tests_chart_dash;
#[cfg(test)]
mod tests_chart_label_order;
#[cfg(test)]
mod tests_chart_mid_crossing_plot;
#[cfg(test)]
mod tests_chart_midcat;
#[cfg(test)]
mod tests_chart_pie_auto_layout;
#[cfg(test)]
mod tests_chart_pie_border;
#[cfg(test)]
mod tests_chart_pie_bottom_legend;
#[cfg(test)]
mod tests_chart_pie_labels_layout;
#[cfg(test)]
mod tests_chart_radar_auto_pad;
#[cfg(test)]
mod tests_chart_style;
#[cfg(test)]
mod tests_chart_style_fill;
#[cfg(test)]
mod tests_chart_style_fill_area;
#[cfg(test)]
mod tests_chart_style_legend;
#[cfg(test)]
mod tests_chart_surface;
#[cfg(test)]
mod tests_chart_xy_inside_crossing;
#[cfg(test)]
mod tests_metafile_lfwidth_avg;
#[cfg(test)]
mod tests_metafile_mt_extra;
#[cfg(test)]
mod tests_metafile_text_aspect;
#[cfg(test)]
mod tests_metafile_webdings_disc;
#[cfg(test)]
mod tests_metafile_wingdings_disc;

#[cfg(test)]
mod tests_chart_bubble_legend;
#[cfg(test)]
mod tests_chart_ex_auto_pad;
#[cfg(test)]
mod tests_chart_hidden_axis_plot;
#[cfg(test)]
mod tests_chart_legend_delete;
#[cfg(test)]
mod tests_chart_no_series;
#[cfg(test)]
mod tests_chart_placed_text;
#[cfg(test)]
mod tests_chart_style_legend_marker;
#[cfg(test)]
mod tests_chart_style_legend_pie;
#[cfg(test)]
mod tests_chart_style_markers;
#[cfg(test)]
mod tests_chart_style_shadow;
#[cfg(test)]
mod tests_chart_style_shadow_pie;
#[cfg(test)]
mod tests_chart_sunburst_order;
#[cfg(test)]
mod tests_chart_title_color;
#[cfg(test)]
mod tests_chart_title_runs;
#[cfg(test)]
mod tests_chart_under_plot_labels;
#[cfg(test)]
mod tests_chart_user_shapes;
#[cfg(test)]
mod tests_chart_vary_by_point;
#[cfg(test)]
mod tests_hit;
#[cfg(test)]
mod tests_object_preview_adjust;
#[cfg(test)]
mod tests_object_preview_crop;
#[cfg(test)]
mod tests_object_preview_shadow;
#[cfg(test)]
mod tests_picture_bullet;
#[cfg(test)]
mod tests_radar_ppt_geometry;
#[cfg(test)]
mod tests_stealth_notch;
#[cfg(test)]
mod tests_table_bg_shadow;
#[cfg(test)]
mod tests_text_hover_placed;
#[cfg(test)]
mod tests_wingdings3_pentagon_bullet;
#[cfg(test)]
mod tests_wingdings_arrowhead_bullet;
#[cfg(test)]
mod tests_wingdings_lozenge_bullet;
#[cfg(test)]
mod tests_wrapped_link;
