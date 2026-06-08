"""Create and log a static 2D heatmap."""

import numpy as np
import rerun as rr

rr.init("rerun_example_heatmap2d", spawn=True)

width = 160
height = 96
x = np.linspace(0.0, 1.0, width)
y = np.linspace(0.0, 1.0, height)
xx, yy = np.meshgrid(x, y)
values = ((np.sin(xx * 18.0) * np.cos(yy * 10.0)) + np.exp(-0.5 * ((xx - 0.62) / 0.08) ** 2)) * 24.0 - 18.0

rr.log(
    "heatmap",
    rr.Heatmap2D(
        values,
        x_range=[0.0, 1000.0],
        y_range=[2000.0, 28000.0],
        value_range=[-42.0, 8.0],
    ),
)
