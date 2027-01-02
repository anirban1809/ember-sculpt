//! The colours of the lines around the model: the floor grid, the handles,
//! the brush circle and the outline of the UV square. They must stand out from the background, which
//! is dark or light depending on the theme the app shows.

type Color = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneColors {
    pub grid: Color,
    pub grid_x_axis: Color,
    pub grid_y_axis: Color,
    /// The round handle in the middle of the gizmo, and its outer ring.
    pub gizmo_middle: Color,
    /// The handle that is being dragged or has the pointer on it.
    pub gizmo_in_use: Color,
    pub brush_circle: Color,
    /// The second circle, shown when the brush is mirrored.
    pub mirrored_circle: Color,
    pub uv_outline: Color,
    /// The lines that divide the UV square into quarters.
    pub uv_quarters: Color,
}

pub const DARK: SceneColors = SceneColors {
    grid: [0.50, 0.52, 0.55],
    grid_x_axis: [0.62, 0.24, 0.22],
    grid_y_axis: [0.30, 0.52, 0.26],
    gizmo_middle: [0.88, 0.89, 0.91],
    gizmo_in_use: [1.0, 0.82, 0.36],
    brush_circle: [0.92, 0.95, 1.0],
    mirrored_circle: [0.45, 0.62, 0.80],
    uv_outline: [0.55, 0.57, 0.61],
    uv_quarters: [0.21, 0.215, 0.23],
};

pub const LIGHT: SceneColors = SceneColors {
    grid: [0.58, 0.60, 0.64],
    grid_x_axis: [0.80, 0.30, 0.28],
    grid_y_axis: [0.30, 0.58, 0.26],
    gizmo_middle: [0.24, 0.27, 0.32],
    gizmo_in_use: [0.88, 0.66, 0.05],
    brush_circle: [0.06, 0.12, 0.22],
    mirrored_circle: [0.16, 0.36, 0.66],
    uv_outline: [0.48, 0.51, 0.56],
    uv_quarters: [0.83, 0.845, 0.865],
};
