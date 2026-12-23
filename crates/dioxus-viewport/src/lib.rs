//! A Dioxus Web host. Scene identity controls uploads; each mount owns its surface.
pub use preview::{Hit, Orientation, Pose, Projection, Scene};
pub use view_wgpu::{Counters, Metrics, Writes};
mod controls;
mod pacing;
pub use controls::*;
pub use pacing::{Pacing, Sample};
pub use view_wgpu::Appearance;

#[cfg(any(target_arch = "wasm32", test))]
mod gizmo;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::*;

/// Origin in world mm and three right-handed unit directions in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gizmo {
    pub origin: [f64; 3],
    pub axes: [[f64; 3]; 3],
    /// Round displacement from the starting pose to 1 mm or 15 degrees.
    pub snap: bool,
}

/// A passive, labelled frame. Same coordinates as [`Gizmo`].
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub origin: [f64; 3],
    pub axes: [[f64; 3]; 3],
    pub label: String,
}

/// Apply each move to the pose captured on `Begin`. Discard it on `Cancel`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Manipulation {
    Begin,
    Move {
        /// Index into the starting gizmo's axes.
        axis: usize,
        rotation: bool,
        /// Signed right-handed degrees for rotations, otherwise signed mm.
        delta: f64,
    },
    End,
    Cancel,
}
