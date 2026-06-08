use std::collections::BTreeMap;

use re_chunk_store::{LatestAtQuery, RowId};
use re_sdk_types::{
    Archetype as _,
    archetypes::Heatmap2D,
    components::{Range1D, TensorData, ValueRange},
};
use re_view::{BlueprintResolvedResults, DataResultQuery as _, VisualizerInstructionQueryResults};
use re_viewer_context::{
    IdentifiedViewSystem, ViewContext, ViewContextCollection, ViewQuery, ViewSystemExecutionError,
    VisualizerExecutionOutput, VisualizerQueryInfo, VisualizerSystem, typed_fallback_for,
};

#[derive(Clone)]
pub struct Heatmap2DData {
    pub tensor_row_id: RowId,
    pub values: TensorData,
    pub x_range: Range1D,
    pub y_range: Range1D,
    pub value_range: ValueRange,
}

impl re_byte_size::SizeBytes for Heatmap2DData {
    fn heap_size_bytes(&self) -> u64 {
        let Self {
            tensor_row_id: _,
            values: _, // Tensor is already counted as part of the store.
            x_range: _,
            y_range: _,
            value_range: _,
        } = self;
        0
    }
}

#[derive(Default)]
pub struct Heatmap2DVisualizerSystem;

impl IdentifiedViewSystem for Heatmap2DVisualizerSystem {
    fn identifier() -> re_viewer_context::ViewSystemIdentifier {
        "Heatmap2D".into()
    }
}

impl VisualizerSystem for Heatmap2DVisualizerSystem {
    fn visualizer_query_info(
        &self,
        _app_options: &re_viewer_context::AppOptions,
    ) -> VisualizerQueryInfo {
        VisualizerQueryInfo::single_required_component::<TensorData>(
            &Heatmap2D::descriptor_values(),
            &Heatmap2D::all_components(),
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
        let mut heatmaps = BTreeMap::new();

        for (data_result, instruction) in
            view_query.iter_visualizer_instruction_for(Self::identifier())
        {
            let latest_at_results = data_result
                .latest_at_with_blueprint_resolved_data::<Heatmap2D>(
                    ctx,
                    &timeline_query,
                    Some(instruction),
                );

            let x_range_override =
                latest_at_results.get_mono::<Range1D>(Heatmap2D::descriptor_x_range().component);
            let y_range_override =
                latest_at_results.get_mono::<Range1D>(Heatmap2D::descriptor_y_range().component);
            let value_range_override = latest_at_results
                .get_mono::<ValueRange>(Heatmap2D::descriptor_value_range().component);

            let results =
                BlueprintResolvedResults::LatestAt(timeline_query.clone(), latest_at_results);
            let results = VisualizerInstructionQueryResults::new(instruction, &results, &output);

            let all_value_chunks = results.iter_required(Heatmap2D::descriptor_values().component);
            if all_value_chunks.is_empty() {
                continue;
            }

            let all_values_indexed = all_value_chunks.chunks().iter().flat_map(move |chunk| {
                chunk
                    .iter_component_indices(view_query.timeline)
                    .zip(chunk.iter_component::<TensorData>())
            });

            for ((_, tensor_row_id), values) in all_values_indexed {
                let Some(values) = values.first() else {
                    continue;
                };

                if values.shape().len() != 2 {
                    continue;
                }

                let x_range = x_range_override
                    .unwrap_or_else(|| Range1D::new(0.0, values.shape()[1].saturating_sub(1) as _));

                let y_range = y_range_override
                    .unwrap_or_else(|| Range1D::new(0.0, values.shape()[0].saturating_sub(1) as _));

                let value_range = value_range_override.unwrap_or_else(|| {
                    typed_fallback_for(
                        &ctx.query_context(
                            data_result,
                            view_query.latest_at_query(),
                            instruction.id,
                        ),
                        Heatmap2D::descriptor_value_range().component,
                    )
                });

                heatmaps.insert(
                    data_result.entity_path.clone(),
                    Heatmap2DData {
                        tensor_row_id,
                        values: values.clone(),
                        x_range,
                        y_range,
                        value_range,
                    },
                );
            }
        }

        Ok(output.with_visualizer_data(heatmaps))
    }
}
