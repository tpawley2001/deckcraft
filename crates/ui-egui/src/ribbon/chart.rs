use super::arrange::arrange_group;
use super::insert::chart_menu_types;
use super::{Icon, SlideApp, json};
use craft::menu::ribbon::{RibbonGroup, RibbonRow};
use craft::ui::buttons::{Arrangement, Button};
use craft::ui::contract::{Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::controls::disclosure::DisclosureGlyph;
use craft::ui::display::Divider;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::runtime::commands::CommandRef;

/// Opens the chart's editing and arrangement groups.
pub(crate) fn chart_design(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    row.group(RibbonGroup::new("chart.design", tl!("Chart"), Icon::ChangeChartType.id().into()), |ui| {
        let opener = Button::new(tl!("Change Chart Type"))
            .icon(Icon::ChangeChartType.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .show(ui);
        Menu::new(tl!("Change Chart Type")).opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            let id = app.session.active().and_then(|d| d.selection.shapes.first().copied());
            let current = app.session.active().and_then(|d| {
                d.selected_shapes().into_iter().find_map(|s| match &s.kind {
                    deckcraft_model::ShapeKind::Chart(c) => Some(c.kind),
                    _ => None,
                })
            });
            let params = |kind: deckcraft_model::chart::ChartType| {
                let mut params = json!({"type": format!("{kind:?}")});
                if let Some(id) = id {
                    params["id"] = json!(id.0);
                }
                params
            };
            if let Some(kind) = crate::chartgallery::picker(ui, cx, &deckcraft_model::chart::ChartType::MAIN, current) {
                let _ = app.run("chart.type", params(kind));
            }
            Divider::horizontal().show(ui);
            // The rest by name.
            for kind in chart_menu_types().into_iter().skip_while(Option::is_some).flatten() {
                if MenuItem::command(CommandRef::with_params("chart.type", params(kind))).label(kind.label()).show(ui).ran {
                    cx.request_close();
                }
            }
        });
        Button::command(CommandRef::with_params("app.dialog", json!({"id": "chartData"})))
            .icon(Icon::EditData.id())
            .label(tl!("Edit Data"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });
    arrange_group(app, row);
}
