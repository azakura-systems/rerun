//! Create and log a static 2D heatmap.

use ndarray::Array2;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rec = rerun::RecordingStreamBuilder::new("rerun_example_heatmap2d")
        .spawn()?;

    let width = 160;
    let height = 96;
    let values = Array2::from_shape_fn((height, width), |(y, x)| {
        let fx = x as f32 / (width - 1) as f32;
        let fy = y as f32 / (height - 1) as f32;
        ((fx * 18.0).sin() * (fy * 10.0).cos() + gaussian(fx, 0.62, 0.08))
            * 24.0
            - 18.0
    });

    rec.log(
        "heatmap",
        &rerun::Heatmap2D::new(rerun::datatypes::TensorData::try_from(values)?)
            .with_x_range([0.0, 1_000.0])
            .with_y_range([2_000.0, 28_000.0])
            .with_value_range([-42.0, 8.0]),
    )?;

    Ok(())
}

fn gaussian(x: f32, center: f32, sigma: f32) -> f32 {
    let z = (x - center) / sigma;
    (-0.5 * z * z).exp()
}
