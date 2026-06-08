use re_log_types::EntityPath;
use re_sdk_types::blueprint::archetypes::{
    HorizontalAxis, PlotBackground, TensorScalarMapping, VerticalAxis,
};
use re_sdk_types::blueprint::components::{Enabled, LockRangeDuringZoom};
use re_sdk_types::components::{Color, Colormap, GammaCorrection, MagnificationFilter, Range1D};
use re_sdk_types::{View as _, ViewClassIdentifier};
use re_ui::{Help, IconText, MouseButtonText, UiExt as _, icons, list_item};
use re_view::controls::SELECTION_RECT_ZOOM_BUTTON;
use re_view::view_property_ui;
use re_viewer_context::{
    IdentifiedViewSystem as _, IndicatedEntities, Item, PerVisualizerType, RecommendedVisualizers,
    SystemCommandSender as _, ViewClass, ViewClassExt as _, ViewClassRegistryError, ViewId,
    ViewQuery, ViewState, ViewStateExt as _, ViewSystemExecutionError, ViewSystemIdentifier,
    ViewerContext, VisualizableReason, gpu_bridge, suggest_view_for_each_entity,
};
use re_viewport_blueprint::ViewProperty;

use super::visualizer_system::{Heatmap2DData, Heatmap2DVisualizerSystem};

#[derive(Default)]
pub struct Heatmap2DViewState {
    data_x_range: Option<Range1D>,
    data_y_range: Option<Range1D>,
}

impl re_byte_size::SizeBytes for Heatmap2DViewState {
    fn heap_size_bytes(&self) -> u64 {
        0
    }
}

impl ViewState for Heatmap2DViewState {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[derive(Default)]
pub struct Heatmap2DView;

type ViewType = re_sdk_types::blueprint::views::Heatmap2DView;

impl ViewClass for Heatmap2DView {
    fn identifier() -> ViewClassIdentifier {
        ViewType::identifier()
    }

    fn display_name(&self) -> &'static str {
        "Heatmap 2D"
    }

    fn icon(&self) -> &'static re_ui::Icon {
        &re_ui::icons::VIEW_TENSOR
    }

    fn new_state(&self) -> Box<dyn ViewState> {
        Box::<Heatmap2DViewState>::default()
    }

    fn help(&self, os: egui::os::OperatingSystem) -> Help {
        let egui::InputOptions {
            zoom_modifier,
            horizontal_scroll_modifier,
            vertical_scroll_modifier,
            ..
        } = egui::InputOptions::default();

        Help::new("Heatmap 2D view")
            .docs_link("https://rerun.io/docs/reference/types/views/heatmap2d_view")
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
        system_registry.register_visualizer::<Heatmap2DVisualizerSystem>()?;

        system_registry.register_fallback_provider::<Enabled>(
            PlotBackground::descriptor_show_grid().component,
            |_| Enabled(false.into()),
        );

        system_registry.register_fallback_provider(
            HorizontalAxis::descriptor_range().component,
            |ctx| {
                ctx.view_state()
                    .as_any()
                    .downcast_ref::<Heatmap2DViewState>()
                    .map(|state| fallback_range(state.data_x_range))
                    .unwrap_or_default()
            },
        );
        system_registry.register_fallback_provider(
            VerticalAxis::descriptor_range().component,
            |ctx| {
                ctx.view_state()
                    .as_any()
                    .downcast_ref::<Heatmap2DViewState>()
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
            .any(|(viz, _)| *viz == Heatmap2DVisualizerSystem::identifier())
        {
            RecommendedVisualizers::default(Heatmap2DVisualizerSystem::identifier())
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
        suggest_view_for_each_entity::<Heatmap2DVisualizerSystem>(ctx, include_entity)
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
        list_item::list_item_scope(ui, "heatmap2d_selection_ui", |ui| {
            let ctx = self.view_context(ctx, view_id, state, space_origin);
            view_property_ui::<HorizontalAxis>(&ctx, ui);
            view_property_ui::<VerticalAxis>(&ctx, ui);
            view_property_ui::<TensorScalarMapping>(&ctx, ui);
            view_property_ui::<PlotBackground>(&ctx, ui);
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
        use egui_plot::Plot;
        use re_viewer_context::ColormapWithRange;

        let state = state.downcast_mut::<Heatmap2DViewState>()?;
        let heatmaps = system_output
            .visualizer_data::<std::collections::BTreeMap<EntityPath, Heatmap2DData>>(
                Heatmap2DVisualizerSystem::identifier(),
            )?;

        if heatmaps.len() > 1 {
            egui::Frame {
                inner_margin: ui.tokens().view_padding().into(),
                ..egui::Frame::default()
            }
            .show(ui, |ui| {
                ui.error_label(format!(
                    "Can only show one heatmap at a time; was given {}. Update the query so that it \
                    returns a single heatmap entity and create additional views for the others.",
                    heatmaps.len()
                ));
            });
            return Ok(());
        }

        update_data_ranges(state, heatmaps);

        let ctx = self.view_context(ctx, query.view_id, state, query.space_origin);
        let blueprint_db = ctx.blueprint_db();
        let axis_x = ViewProperty::from_archetype::<HorizontalAxis>(
            blueprint_db,
            ctx.blueprint_query(),
            query.view_id,
        );
        let axis_y = ViewProperty::from_archetype::<VerticalAxis>(
            blueprint_db,
            ctx.blueprint_query(),
            query.view_id,
        );
        let x_range = make_range_sane(axis_x.component_or_fallback::<Range1D>(
            &ctx,
            HorizontalAxis::descriptor_range().component,
        )?);
        let y_range =
            make_range_sane(axis_y.component_or_fallback::<Range1D>(
                &ctx,
                VerticalAxis::descriptor_range().component,
            )?);

        let background = ViewProperty::from_archetype::<PlotBackground>(
            blueprint_db,
            ctx.blueprint_query(),
            query.view_id,
        );
        let background_color = background
            .component_or_fallback::<Color>(&ctx, PlotBackground::descriptor_color().component)?;
        let show_grid = background.component_or_fallback::<Enabled>(
            &ctx,
            PlotBackground::descriptor_show_grid().component,
        )?;

        let zoom_lock = egui::Vec2b::new(
            **axis_x.component_or_fallback::<LockRangeDuringZoom>(
                &ctx,
                HorizontalAxis::descriptor_zoom_lock().component,
            )?,
            **axis_y.component_or_fallback::<LockRangeDuringZoom>(
                &ctx,
                VerticalAxis::descriptor_zoom_lock().component,
            )?,
        );
        let invert_axis = egui::Vec2b::new(
            **axis_x.component_or_fallback::<Enabled>(
                &ctx,
                HorizontalAxis::descriptor_invert().component,
            )?,
            **axis_y.component_or_fallback::<Enabled>(
                &ctx,
                VerticalAxis::descriptor_invert().component,
            )?,
        );

        let scalar_mapping = ViewProperty::from_archetype::<TensorScalarMapping>(
            blueprint_db,
            ctx.blueprint_query(),
            query.view_id,
        );
        let colormap = scalar_mapping.component_or_fallback::<Colormap>(
            &ctx,
            TensorScalarMapping::descriptor_colormap().component,
        )?;
        let gamma = scalar_mapping.component_or_fallback::<GammaCorrection>(
            &ctx,
            TensorScalarMapping::descriptor_gamma().component,
        )?;
        let magnification_filter = scalar_mapping.component_or_fallback::<MagnificationFilter>(
            &ctx,
            TensorScalarMapping::descriptor_mag_filter().component,
        )?;

        ui.scope(|ui| {
            ui.style_mut().visuals.extreme_bg_color = background_color.into();
            let tokens = re_ui::design_tokens_of_visuals(ui.visuals());
            let plot = Plot::new("heatmap2d_plot")
                .show_grid(**show_grid)
                .grid_color(tokens.plot_grid_color)
                .grid_fade(tokens.plot_grid_fade)
                .clamp_grid(true)
                .auto_bounds(false)
                .invert_x(invert_axis.x)
                .invert_y(invert_axis.y)
                .allow_zoom(!zoom_lock);

            let mut texture_errors = Vec::new();
            let plot_response = plot.show(ui, |plot_ui| {
                plot_ui.set_plot_bounds_x(x_range);
                plot_ui.set_plot_bounds_y(y_range);

                for data in heatmaps.values() {
                    let colormap = ColormapWithRange {
                        colormap,
                        value_range: [
                            data.value_range.start() as f32,
                            data.value_range.end() as f32,
                        ],
                    };

                    match re_view_tensor::colormapped_texture_2d(
                        ctx.render_ctx(),
                        data.tensor_row_id,
                        &data.values.0,
                        &colormap,
                        gamma,
                        invert_axis.x,
                        invert_axis.y,
                    ) {
                        Ok(texture) => {
                            plot_ui.add(HeatmapPlotItem {
                                base: egui_plot::PlotItemBase::new("heatmap2d".to_owned()),
                                render_ctx: ctx.render_ctx(),
                                texture,
                                x_range: data.x_range,
                                y_range: data.y_range,
                                texture_options: texture_options(magnification_filter),
                            });
                        }
                        Err(err) => texture_errors.push(err.to_string()),
                    }
                }
            });

            for err in texture_errors {
                ui.error_label(err);
            }

            if plot_response.response.hovered() {
                ctx.viewer_ctx
                    .selection_state()
                    .set_hovered(Item::View(query.view_id));
            }

            if plot_response.response.clicked() {
                ctx.viewer_ctx.command_sender().send_system(
                    re_viewer_context::SystemCommand::set_selection(Item::View(query.view_id)),
                );
            }

            if plot_response.response.double_clicked() {
                axis_x
                    .reset_blueprint_component(ctx.viewer_ctx, HorizontalAxis::descriptor_range());
                axis_y.reset_blueprint_component(ctx.viewer_ctx, VerticalAxis::descriptor_range());
                ui.request_repaint();
            } else {
                let unchanged_bounds = egui_plot::PlotBounds::from_min_max(
                    [x_range.start(), y_range.start()],
                    [x_range.end(), y_range.end()],
                );
                if unchanged_bounds != *plot_response.transform.bounds() {
                    let new_x_range = transform_axis_range(plot_response.transform, 0);
                    if new_x_range != x_range {
                        axis_x.save_blueprint_component(
                            ctx.viewer_ctx,
                            &HorizontalAxis::descriptor_range(),
                            &new_x_range,
                        );
                        ui.request_repaint();
                    }

                    let new_y_range = transform_axis_range(plot_response.transform, 1);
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
        });

        Ok(())
    }
}

struct HeatmapPlotItem<'a> {
    base: egui_plot::PlotItemBase,
    render_ctx: &'a re_renderer::RenderContext,
    texture: re_renderer::renderer::ColormappedTexture,
    x_range: Range1D,
    y_range: Range1D,
    texture_options: egui::TextureOptions,
}

impl egui_plot::PlotItem for HeatmapPlotItem<'_> {
    fn shapes(
        &self,
        ui: &egui::Ui,
        transform: &egui_plot::PlotTransform,
        _shapes: &mut Vec<egui::Shape>,
    ) {
        let min = transform.position_from_point(&egui_plot::PlotPoint::new(
            self.x_range.start(),
            self.y_range.start(),
        ));
        let max = transform.position_from_point(&egui_plot::PlotPoint::new(
            self.x_range.end(),
            self.y_range.end(),
        ));
        let image_rect = egui::Rect::from_two_pos(min, max);

        let painter = ui.painter().with_clip_rect(ui.clip_rect());
        let _ = gpu_bridge::render_image(
            self.render_ctx,
            &painter,
            image_rect,
            self.texture.clone(),
            self.texture_options,
            re_renderer::Label::from("heatmap2d"),
        );
    }

    fn initialize(&mut self, _x_range: std::ops::RangeInclusive<f64>) {}

    fn color(&self) -> egui::Color32 {
        egui::Color32::TRANSPARENT
    }

    fn geometry(&self) -> egui_plot::PlotGeometry<'_> {
        egui_plot::PlotGeometry::None
    }

    fn bounds(&self) -> egui_plot::PlotBounds {
        egui_plot::PlotBounds::from_min_max(
            [self.x_range.start(), self.y_range.start()],
            [self.x_range.end(), self.y_range.end()],
        )
    }

    fn base(&self) -> &egui_plot::PlotItemBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut egui_plot::PlotItemBase {
        &mut self.base
    }
}

fn texture_options(magnification_filter: MagnificationFilter) -> egui::TextureOptions {
    egui::TextureOptions {
        magnification: match magnification_filter {
            MagnificationFilter::Nearest => egui::TextureFilter::Nearest,
            MagnificationFilter::Linear | MagnificationFilter::Bicubic => {
                egui::TextureFilter::Linear
            }
        },
        minification: egui::TextureFilter::Linear,
        wrap_mode: egui::TextureWrapMode::ClampToEdge,
        mipmap_mode: None,
    }
}

fn update_data_ranges(
    state: &mut Heatmap2DViewState,
    heatmaps: &std::collections::BTreeMap<EntityPath, Heatmap2DData>,
) {
    state.data_x_range = None;
    state.data_y_range = None;

    for data in heatmaps.values() {
        extend_range(&mut state.data_x_range, data.x_range.start());
        extend_range(&mut state.data_x_range, data.x_range.end());
        extend_range(&mut state.data_y_range, data.y_range.start());
        extend_range(&mut state.data_y_range, data.y_range.end());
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
