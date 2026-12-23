use crate::Pose;

/// Principal plane through the world origin, in millimetres.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Plane {
    XY,
    XZ,
    YZ,
}

/// Passive world anchors with a host-owned label. Only an editable label
/// with an installed callback consumes input. IDs belong to the host.
#[derive(Clone, Debug, PartialEq)]
pub struct Dimension {
    pub id: u32,
    pub anchors: [[f64; 3]; 2],
    pub label: String,
    pub editable: bool,
}

impl Dimension {
    pub fn estimate(id: u32, anchors: [[f64; 3]; 2]) -> Option<Self> {
        let [a, b] = anchors;
        let length = (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
        length.is_finite().then(|| Self {
            id,
            anchors,
            label: format!("≈ {length:.3} mm (mesh)"),
            editable: false,
        })
    }
}

/// Pick a power-of-ten multiple of 1, 2 or 5, at least 40 CSS pixels
/// apart at the camera centre before foreshortening.
pub fn grid_step(height_mm: f64, css_height: f64) -> Option<f64> {
    let min = 40. * height_mm / css_height;
    if !min.is_finite() || min <= 0. || css_height <= 0. {
        return None;
    }
    let decade = 10_f64.powf(min.log10().floor());
    [1., 2., 5., 10.]
        .into_iter()
        .map(|n| n * decade)
        .find(|n| n.is_finite() && *n >= min)
}

pub const DIRECTIONS: [(&str, [i8; 3]); 26] = [
    ("Top", [0, 0, 1]),
    ("Bottom", [0, 0, -1]),
    ("Left", [-1, 0, 0]),
    ("Right", [1, 0, 0]),
    ("Front", [0, -1, 0]),
    ("Back", [0, 1, 0]),
    ("Top front", [0, -1, 1]),
    ("Top back", [0, 1, 1]),
    ("Top left", [-1, 0, 1]),
    ("Top right", [1, 0, 1]),
    ("Bottom front", [0, -1, -1]),
    ("Bottom back", [0, 1, -1]),
    ("Bottom left", [-1, 0, -1]),
    ("Bottom right", [1, 0, -1]),
    ("Front left", [-1, -1, 0]),
    ("Front right", [1, -1, 0]),
    ("Back left", [-1, 1, 0]),
    ("Back right", [1, 1, 0]),
    ("Top front left", [-1, -1, 1]),
    ("Top front right", [1, -1, 1]),
    ("Top back left", [-1, 1, 1]),
    ("Top back right", [1, 1, 1]),
    ("Bottom front left", [-1, -1, -1]),
    ("Bottom front right", [1, -1, -1]),
    ("Bottom back left", [-1, 1, -1]),
    ("Bottom back right", [1, 1, -1]),
];

/// Snap orientation while preserving pan and zoom.
pub fn orient(pose: &mut Pose, direction: [i8; 3]) {
    if let Some(new) = Pose::from_direction(direction) {
        pose.yaw = new.yaw;
        pose.pitch = new.pitch;
    }
}

#[cfg(target_arch = "wasm32")]
mod cube {
    use super::*;
    use dioxus::prelude::*;

    /// Fixed Z-up reference. The selector includes the hidden faces,
    /// edges and corners and works without pointer precision.
    #[component]
    pub fn OrientationCube(mut camera: Signal<Pose>, #[props(default)] disabled: bool) -> Element {
        let pose = camera();
        let selected = DIRECTIONS.iter().position(|(_, dir)| {
            Pose::from_direction(*dir).is_some_and(|p| {
                (pose.pitch - p.pitch).abs() < 1e-5 && (pose.yaw - p.yaw).abs() < 1e-5
            })
        });
        rsx! {
            div{style:"display:grid;max-width:100%;width:10rem;justify-items:center;gap:4px",
                svg{view_box:"0 0 120 116",style:"width:100px;max-width:100%;font:12px system-ui;cursor:pointer","aria-hidden":"true",
                    for (id,points,x,y) in [(0,"60,2 113,27 60,52 7,27",60,31),(4,"7,27 60,52 60,113 7,88",33,72),(3,"60,52 113,27 113,88 60,113",86,72)]{
                        g{onclick:move |_|if !disabled {orient(&mut camera.write(),DIRECTIONS[id].1);},
                            polygon{points,fill:if selected==Some(id){"#ffe29a"}else{"#d9eafa"},stroke:"#102234",stroke_width:"2"}
                            text{x,y,text_anchor:"middle",fill:"#102234",{DIRECTIONS[id].0}}
                        }
                    }
                }
                select{style:"width:100%;color:#102234;background:white",aria_label:"Snap camera to face, edge or corner",disabled,
                    onchange:move |event|if let Ok(i)=event.value().parse::<usize>() && let Some((_,dir))=DIRECTIONS.get(i){
                        orient(&mut camera.write(),*dir);
                    },
                    option{value:"",selected:selected.is_none(),disabled:true,"Custom view"}
                    for (i,(name,_)) in DIRECTIONS.iter().enumerate(){
                        option{value:"{i}",selected:selected==Some(i),"{name}"}
                    }
                }
            }
        }
    }
}
#[cfg(target_arch = "wasm32")]
pub use cube::*;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directions_and_grid() {
        let mut pose = Pose {
            zoom: 3.,
            pan: [0.3, -0.5],
            ..Default::default()
        };
        for (i, (_, dir)) in DIRECTIONS.iter().enumerate() {
            assert!(!DIRECTIONS[..i].iter().any(|(_, v)| v == dir));
            orient(&mut pose, *dir);
            assert_eq!(pose.zoom, 3.);
            assert_eq!(pose.pan, [0.3, -0.5]);
            let cam = pose.frame([[-1.; 3], [1.; 3]], 1., crate::Projection::Orthographic);
            let eye = cam.light_vector([0., 0., 1.]);
            let len = dir
                .iter()
                .map(|&v| f32::from(v).powi(2))
                .sum::<f32>()
                .sqrt();
            for j in 0..3 {
                assert!((eye[j] - f32::from(dir[j]) / len).abs() < 1e-5);
            }
        }
        for i in -12..12 {
            let size = 10_f64.powi(i);
            let step = grid_step(size, 720.).unwrap();
            assert!((39.99..=100.01).contains(&(step * 720. / size)));
        }
        assert_eq!(grid_step(1., 0.), None);
    }
}
