//! Create and log a static 2D plot.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rec =
        rerun::RecordingStreamBuilder::new("rerun_example_plot2d").spawn()?;

    let x: Vec<f32> = (0..200).map(|i| i as f32 * 0.05).collect();
    let y: Vec<f32> = x.iter().map(|x| x.sin()).collect();

    rec.log(
        "plots/sine",
        &rerun::Plot2D::new(x, y)
            .with_name("sin(x)")
            .with_color(rerun::Color::from_rgb(80, 220, 160))
            .with_width(2.0),
    )?;

    Ok(())
}
