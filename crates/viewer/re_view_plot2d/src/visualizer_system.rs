use std::collections::BTreeMap;

use re_chunk_store::LatestAtQuery;
use re_sdk_types::{
    Archetype as _,
    archetypes::Plot2D,
    components::{self, StrokeWidth},
    datatypes::{self, TensorBuffer},
};
use re_view::DataResultQuery as _;
use re_viewer_context::{
    IdentifiedViewSystem, ViewContext, ViewContextCollection, ViewQuery, ViewSystemExecutionError,
    VisualizerExecutionOutput, VisualizerQueryInfo, VisualizerSystem, typed_fallback_for,
};

#[derive(Default)]
pub struct Plot2DData {
    pub points: Vec<[f64; 2]>,
    pub color: components::Color,
    pub width: components::StrokeWidth,
    pub name: Option<components::Name>,
}

#[derive(Default)]
pub struct Plot2DVisualizerSystem;

impl IdentifiedViewSystem for Plot2DVisualizerSystem {
    fn identifier() -> re_viewer_context::ViewSystemIdentifier {
        "Plot2D".into()
    }
}

impl VisualizerSystem for Plot2DVisualizerSystem {
    fn visualizer_query_info(
        &self,
        _app_options: &re_viewer_context::AppOptions,
    ) -> VisualizerQueryInfo {
        VisualizerQueryInfo::single_required_component::<components::TensorData>(
            &Plot2D::descriptor_x(),
            &Plot2D::all_components(),
        )
    }

    fn execute(
        &self,
        ctx: &ViewContext<'_>,
        view_query: &ViewQuery<'_>,
        _context_systems: &ViewContextCollection,
    ) -> Result<VisualizerExecutionOutput, ViewSystemExecutionError> {
        let timeline_query = LatestAtQuery::new(view_query.timeline, view_query.latest_at);

        let output = VisualizerExecutionOutput::default();
        let mut plots = BTreeMap::new();

        for (data_result, instruction) in
            view_query.iter_visualizer_instruction_for(Self::identifier())
        {
            let latest_at_results = data_result.latest_at_with_blueprint_resolved_data::<Plot2D>(
                ctx,
                &timeline_query,
                Some(instruction),
            );

            let Some(x) = latest_at_results
                .get_mono::<components::TensorData>(Plot2D::descriptor_x().component)
            else {
                continue;
            };
            let Some(y) = latest_at_results
                .get_mono::<components::TensorData>(Plot2D::descriptor_y().component)
            else {
                continue;
            };

            if !x.is_vector() || !y.is_vector() {
                continue;
            }

            let x = tensor_to_f64_vec(&x.0);
            let y = tensor_to_f64_vec(&y.0);
            if x.len() != y.len() {
                continue;
            }
            let points = x.into_iter().zip(y).map(|(x, y)| [x, y]).collect();

            let color =
                latest_at_results.get_mono_with_fallback(Plot2D::descriptor_color().component);

            let width = latest_at_results
                .get_mono::<StrokeWidth>(Plot2D::descriptor_width().component)
                .unwrap_or_else(|| {
                    typed_fallback_for(
                        &ctx.query_context(
                            data_result,
                            view_query.latest_at_query(),
                            instruction.id,
                        ),
                        Plot2D::descriptor_width().component,
                    )
                });

            let name =
                latest_at_results.get_mono::<components::Name>(Plot2D::descriptor_name().component);

            plots.insert(
                data_result.entity_path.clone(),
                Plot2DData {
                    points,
                    color,
                    width,
                    name,
                },
            );
        }

        Ok(output.with_visualizer_data(plots))
    }
}

fn tensor_to_f64_vec(tensor: &datatypes::TensorData) -> Vec<f64> {
    match &tensor.buffer {
        TensorBuffer::U8(data) => data.iter().map(|v| *v as f64).collect(),
        TensorBuffer::U16(data) => data.iter().map(|v| *v as f64).collect(),
        TensorBuffer::U32(data) => data.iter().map(|v| *v as f64).collect(),
        TensorBuffer::U64(data) => data.iter().map(|v| *v as f64).collect(),
        TensorBuffer::I8(data) => data.iter().map(|v| *v as f64).collect(),
        TensorBuffer::I16(data) => data.iter().map(|v| *v as f64).collect(),
        TensorBuffer::I32(data) => data.iter().map(|v| *v as f64).collect(),
        TensorBuffer::I64(data) => data.iter().map(|v| *v as f64).collect(),
        TensorBuffer::F16(data) => data.iter().map(|v| f64::from(*v)).collect(),
        TensorBuffer::F32(data) => data.iter().map(|v| *v as f64).collect(),
        TensorBuffer::F64(data) => data.iter().copied().collect(),
    }
}
