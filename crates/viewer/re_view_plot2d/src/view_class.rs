use ahash::HashMap;
use egui::Vec2b;
use re_log_types::EntityPath;
use re_sdk_types::blueprint::archetypes::{
    HorizontalAxis, PlotBackground, PlotLegend, VerticalAxis,
};
use re_sdk_types::blueprint::components::{Corner2D, Enabled, LockRangeDuringZoom};
use re_sdk_types::components::{Color, Range1D, Visible};
use re_sdk_types::{View as _, ViewClassIdentifier};
use re_ui::{Help, IconText, MouseButtonText, icons, list_item};
use re_view::controls::SELECTION_RECT_ZOOM_BUTTON;
use re_view::view_property_ui;
use re_viewer_context::{
    DataResultInteractionAddress, IdentifiedViewSystem as _, IndicatedEntities, PerVisualizerType,
    RecommendedVisualizers, ViewClass, ViewClassExt as _, ViewClassRegistryError, ViewId,
    ViewQuery, ViewState, ViewStateExt as _, ViewSystemExecutionError, ViewSystemIdentifier,
    ViewerContext, VisualizableReason, suggest_view_for_each_entity,
};
use re_viewport_blueprint::ViewProperty;

use super::visualizer_system::{Plot2DData, Plot2DVisualizerSystem};

#[derive(Default)]
pub struct Plot2DViewState {
    data_x_range: Option<Range1D>,
    data_y_range: Option<Range1D>,
}

impl re_byte_size::SizeBytes for Plot2DViewState {
    fn heap_size_bytes(&self) -> u64 {
        0
    }
}

impl ViewState for Plot2DViewState {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[derive(Default)]
pub struct Plot2DView;

type ViewType = re_sdk_types::blueprint::views::Plot2DView;

impl ViewClass for Plot2DView {
    fn identifier() -> ViewClassIdentifier {
        ViewType::identifier()
    }

    fn display_name(&self) -> &'static str {
        "2D plot"
    }

    fn icon(&self) -> &'static re_ui::Icon {
        &re_ui::icons::VIEW_TIMESERIES
    }

    fn new_state(&self) -> Box<dyn ViewState> {
        Box::<Plot2DViewState>::default()
    }

    fn help(&self, os: egui::os::OperatingSystem) -> Help {
        let egui::InputOptions {
            zoom_modifier,
            horizontal_scroll_modifier,
            vertical_scroll_modifier,
            ..
        } = egui::InputOptions::default();

        Help::new("2D plot view")
            .docs_link("https://rerun.io/docs/reference/types/views/plot2d_view")
            .control("Pan", (icons::LEFT_MOUSE_CLICK, "+", "drag"))
            .control(
                "Horizontal pan",
                IconText::from_modifiers_and(os, horizontal_scroll_modifier, icons::SCROLL),
            )
            .control(
                "Zoom",
                IconText::from_modifiers_and(os, zoom_modifier, icons::SCROLL),
            )
            .control(
                "Zoom X-axis",
                IconText::from_modifiers_and(
                    os,
                    zoom_modifier | horizontal_scroll_modifier,
                    icons::SCROLL,
                ),
            )
            .control(
                "Zoom Y-axis",
                IconText::from_modifiers_and(
                    os,
                    zoom_modifier | vertical_scroll_modifier,
                    icons::SCROLL,
                ),
            )
            .control(
                "Zoom to selection",
                (MouseButtonText(SELECTION_RECT_ZOOM_BUTTON), "+", "drag"),
            )
            .control("Reset view", ("double", icons::LEFT_MOUSE_CLICK))
    }

    fn on_register(
        &self,
        system_registry: &mut re_viewer_context::ViewSystemRegistrator<'_>,
    ) -> Result<(), ViewClassRegistryError> {
        system_registry.register_visualizer::<Plot2DVisualizerSystem>()?;

        system_registry.register_fallback_provider::<Corner2D>(
            PlotLegend::descriptor_corner().component,
            |_| Corner2D::LeftBottom,
        );

        system_registry.register_fallback_provider(
            HorizontalAxis::descriptor_range().component,
            |ctx| {
                ctx.view_state()
                    .as_any()
                    .downcast_ref::<Plot2DViewState>()
                    .map(|state| fallback_range(state.data_x_range))
                    .unwrap_or_default()
            },
        );
        system_registry.register_fallback_provider(
            VerticalAxis::descriptor_range().component,
            |ctx| {
                ctx.view_state()
                    .as_any()
                    .downcast_ref::<Plot2DViewState>()
                    .map(|state| fallback_range(state.data_y_range))
                    .unwrap_or_default()
            },
        );

        Ok(())
    }

    fn recommended_visualizers_for_entity(
        &self,
        _entity_path: &EntityPath,
        visualizers_with_reason: &[(ViewSystemIdentifier, &VisualizableReason)],
        _indicated_entities_per_visualizer: &PerVisualizerType<&IndicatedEntities>,
    ) -> RecommendedVisualizers {
        if visualizers_with_reason
            .iter()
            .any(|(viz, _)| *viz == Plot2DVisualizerSystem::identifier())
        {
            RecommendedVisualizers::default(Plot2DVisualizerSystem::identifier())
        } else {
            RecommendedVisualizers::empty()
        }
    }

    fn spawn_heuristics(
        &self,
        ctx: &ViewerContext<'_>,
        include_entity: &dyn Fn(&EntityPath) -> bool,
    ) -> re_viewer_context::ViewSpawnHeuristics {
        re_tracing::profile_function!();
        suggest_view_for_each_entity::<Plot2DVisualizerSystem>(ctx, include_entity)
    }

    fn layout_priority(&self) -> re_viewer_context::ViewClassLayoutPriority {
        re_viewer_context::ViewClassLayoutPriority::Low
    }

    fn selection_ui(
        &self,
        ctx: &ViewerContext<'_>,
        ui: &mut egui::Ui,
        state: &mut dyn ViewState,
        space_origin: &EntityPath,
        view_id: ViewId,
    ) -> Result<(), ViewSystemExecutionError> {
        list_item::list_item_scope(ui, "plot2d_selection_ui", |ui| {
            let ctx = self.view_context(ctx, view_id, state, space_origin);
            view_property_ui::<HorizontalAxis>(&ctx, ui);
            view_property_ui::<VerticalAxis>(&ctx, ui);
            view_property_ui::<PlotBackground>(&ctx, ui);
            view_property_ui::<PlotLegend>(&ctx, ui);
        });

        Ok(())
    }

    fn ui(
        &self,
        ctx: &ViewerContext<'_>,
        _missing_chunk_reporter: &re_viewer_context::MissingChunkReporter,
        ui: &mut egui::Ui,
        state: &mut dyn ViewState,
        query: &ViewQuery<'_>,
        system_output: re_viewer_context::SystemExecutionOutput,
    ) -> Result<(), ViewSystemExecutionError> {
        use egui_plot::{Line, Plot};

        let state = state.downcast_mut::<Plot2DViewState>()?;
        let blueprint_db = ctx.blueprint_db();
        let view_id = query.view_id;

        let plots = system_output
            .visualizer_data::<std::collections::BTreeMap<EntityPath, Plot2DData>>(
                Plot2DVisualizerSystem::identifier(),
            )?;

        update_data_ranges(state, plots);

        let ctx = self.view_context(ctx, view_id, state, query.space_origin);

        let axis_x = ViewProperty::from_archetype::<HorizontalAxis>(
            blueprint_db,
            ctx.blueprint_query(),
            view_id,
        );
        let x_range = axis_x
            .component_or_fallback::<Range1D>(&ctx, HorizontalAxis::descriptor_range().component)?;
        let x_range = make_range_sane(x_range);

        let axis_y = ViewProperty::from_archetype::<VerticalAxis>(
            blueprint_db,
            ctx.blueprint_query(),
            view_id,
        );
        let y_range = axis_y
            .component_or_fallback::<Range1D>(&ctx, VerticalAxis::descriptor_range().component)?;
        let y_range = make_range_sane(y_range);

        let background = ViewProperty::from_archetype::<PlotBackground>(
            blueprint_db,
            ctx.blueprint_query(),
            view_id,
        );
        let background_color = background
            .component_or_fallback::<Color>(&ctx, PlotBackground::descriptor_color().component)?;
        let show_grid = background.component_or_fallback::<Enabled>(
            &ctx,
            PlotBackground::descriptor_show_grid().component,
        )?;

        let plot_legend = ViewProperty::from_archetype::<PlotLegend>(
            blueprint_db,
            ctx.blueprint_query(),
            view_id,
        );
        let legend_visible: Visible =
            plot_legend.component_or_fallback(&ctx, PlotLegend::descriptor_visible().component)?;
        let legend_corner: Corner2D =
            plot_legend.component_or_fallback(&ctx, PlotLegend::descriptor_corner().component)?;

        let zoom_lock = Vec2b::new(
            **axis_x.component_or_fallback::<LockRangeDuringZoom>(
                &ctx,
                HorizontalAxis::descriptor_zoom_lock().component,
            )?,
            **axis_y.component_or_fallback::<LockRangeDuringZoom>(
                &ctx,
                VerticalAxis::descriptor_zoom_lock().component,
            )?,
        );
        let invert_axis = Vec2b::new(
            **axis_x.component_or_fallback::<Enabled>(
                &ctx,
                HorizontalAxis::descriptor_invert().component,
            )?,
            **axis_y.component_or_fallback::<Enabled>(
                &ctx,
                VerticalAxis::descriptor_invert().component,
            )?,
        );

        let legend_id = egui::Id::new(query.view_id).with("plot_legend");
        let legend_hovered = ui
            .ctx()
            .read_response(re_plot::legend::legend_frame_id(legend_id))
            .is_some_and(|r| r.hovered());

        ui.scope(|ui| {
            let background_color = background_color.into();
            ui.style_mut().visuals.extreme_bg_color = background_color;
            let tokens = re_ui::design_tokens_of_visuals(ui.visuals());
            let plot = Plot::new("plot2d_plot")
                .show_grid(**show_grid)
                .grid_color(tokens.plot_grid_color)
                .grid_fade(tokens.plot_grid_fade)
                .clamp_grid(true)
                .auto_bounds(false)
                .invert_x(invert_axis.x)
                .invert_y(invert_axis.y)
                .allow_zoom(!zoom_lock)
                .allow_scroll(!legend_hovered);

            let mut plot_item_id_to_entity_path = HashMap::default();

            let egui_plot::PlotResponse {
                response,
                transform,
                hovered_plot_item,
                ..
            } = plot.show(ui, |plot_ui| {
                for (entity_path, data) in plots {
                    let series_name = data
                        .name
                        .as_ref()
                        .map_or_else(|| entity_path.to_string(), ToString::to_string);
                    let color: egui::Color32 = data.color.0.into();
                    let plot_item_id = egui::Id::new(entity_path.hash());

                    plot_item_id_to_entity_path.insert(plot_item_id, entity_path.clone());

                    plot_ui.line(
                        Line::new(series_name, data.points.clone())
                            .color(color)
                            .width(data.width.0.0)
                            .id(plot_item_id),
                    );
                }

                plot_ui.set_plot_bounds_x(x_range);
                plot_ui.set_plot_bounds_y(y_range);
            });

            let is_resetting = response.double_clicked() && hovered_plot_item.is_none();
            if is_resetting {
                axis_x
                    .reset_blueprint_component(ctx.viewer_ctx, HorizontalAxis::descriptor_range());
                axis_y.reset_blueprint_component(ctx.viewer_ctx, VerticalAxis::descriptor_range());
                ui.request_repaint();
            } else {
                let unchanged_bounds = egui_plot::PlotBounds::from_min_max(
                    [x_range.start(), y_range.start()],
                    [x_range.end(), y_range.end()],
                );

                if unchanged_bounds != *transform.bounds() {
                    let new_x_range = transform_axis_range(transform, 0);
                    if new_x_range != x_range {
                        axis_x.save_blueprint_component(
                            ctx.viewer_ctx,
                            &HorizontalAxis::descriptor_range(),
                            &new_x_range,
                        );
                        ui.request_repaint();
                    }

                    let new_y_range = transform_axis_range(transform, 1);
                    if new_y_range != y_range {
                        axis_y.save_blueprint_component(
                            ctx.viewer_ctx,
                            &VerticalAxis::descriptor_range(),
                            &new_y_range,
                        );
                        ui.request_repaint();
                    }
                }
            }

            if let Some(item) = hovered_plot_item
                && let Some(entity_path) = plot_item_id_to_entity_path.get(&item)
                && !legend_hovered
            {
                ctx.viewer_ctx.handle_select_hover_drag_interactions(
                    &response,
                    re_viewer_context::Item::DataResult(
                        DataResultInteractionAddress::from_entity_path(
                            query.view_id,
                            entity_path.clone(),
                        ),
                    ),
                    false,
                );
            } else if response.hovered() {
                ctx.viewer_ctx.handle_select_hover_drag_interactions(
                    &response,
                    re_viewer_context::Item::View(query.view_id),
                    false,
                );
            }

            if *legend_visible.0 {
                let legend_widget =
                    re_plot::legend::LegendWidget::new(re_plot::legend::LegendConfig {
                        position: legend_corner.into(),
                        id: legend_id,
                    });

                let plot_rect = response.rect;
                let mut legend_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(plot_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Min)),
                );

                let tree = &ctx.query_result.tree;
                let legend_output = legend_widget.show_entries(
                    &mut legend_ui,
                    tree.iter_data_results()
                        .filter(|dr| !dr.tree_prefix_only && plots.contains_key(&dr.entity_path))
                        .map(|dr| {
                            let id = egui::Id::new(dr.entity_path.hash());
                            let color = plots
                                .get(&dr.entity_path)
                                .map(|data| egui::Color32::from(data.color.0))
                                .unwrap_or(egui::Color32::GRAY);
                            re_plot::legend::LegendEntry {
                                id,
                                label: dr.entity_path.to_string(),
                                color,
                                visible: dr.is_visible(),
                                hovered: false,
                            }
                        }),
                );

                for dr in tree.iter_data_results() {
                    if dr.tree_prefix_only || !plots.contains_key(&dr.entity_path) {
                        continue;
                    }
                    let id = egui::Id::new(dr.entity_path.hash());
                    let new_visible = !legend_output.hidden_ids.contains(&id);
                    if dr.is_visible() != new_visible {
                        dr.save_visible(ctx.viewer_ctx, tree, new_visible);
                    }
                }
            }
        });

        Ok(())
    }
}

fn update_data_ranges(
    state: &mut Plot2DViewState,
    plots: &std::collections::BTreeMap<EntityPath, Plot2DData>,
) {
    state.data_x_range = None;
    state.data_y_range = None;

    for data in plots.values() {
        for [x, y] in data.points.iter().copied() {
            if x.is_finite() {
                extend_range(&mut state.data_x_range, x);
            }
            if y.is_finite() {
                extend_range(&mut state.data_y_range, y);
            }
        }
    }
}

fn extend_range(range: &mut Option<Range1D>, value: f64) {
    if let Some(range) = range.as_mut() {
        if value < range.start() {
            *range.start_mut() = value;
        }
        if range.end() < value {
            *range.end_mut() = value;
        }
    } else {
        *range = Some(Range1D::new(value, value));
    }
}

fn fallback_range(range: Option<Range1D>) -> Range1D {
    add_margin_to_range(make_range_sane(range.unwrap_or(Range1D::EMPTY)), 0.05)
}

fn add_margin_to_range(range: Range1D, fraction: f64) -> Range1D {
    let span = range.end() - range.start();
    let margin = span * fraction;
    Range1D::new(range.start() - margin, range.end() + margin)
}

fn make_range_sane(range: Range1D) -> Range1D {
    let (mut start, mut end) = (range.start(), range.end());

    if !start.is_finite() {
        start = -1.0;
    }
    if !end.is_finite() {
        end = 1.0;
    }

    if end < start {
        (start, end) = (end, start);
    }

    if end <= start {
        let center = f64::midpoint(start, end);
        let margin = f64::max(1.0, center.abs() * 0.01);
        Range1D::new(center - margin, center + margin)
    } else {
        Range1D::new(start, end)
    }
}

fn transform_axis_range(transform: egui_plot::PlotTransform, axis: usize) -> Range1D {
    Range1D::new(
        transform.bounds().min()[axis],
        transform.bounds().max()[axis],
    )
}
