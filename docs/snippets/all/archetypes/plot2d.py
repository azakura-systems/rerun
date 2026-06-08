"""Create and log a static 2D plot."""

import math

import rerun as rr

rr.init("rerun_example_plot2d", spawn=True)

x = [i * 0.05 for i in range(200)]
y = [math.sin(value) for value in x]

rr.log(
    "plots/sine",
    rr.Plot2D(
        x,
        y,
        name="sin(x)",
        color=[80, 220, 160],
        width=2.0,
    ),
)
