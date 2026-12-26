//! Shared line icons. Controls own their accessible names.
use dioxus::prelude::*;

pub enum Icon {
    Projects,
    Plus,
    Printer,
    Sliders,
    Layers,
    Export,
    Fit,
    Reset,
    Display,
    Perspective,
    Edges,
    Views,
    Explode,
    Package,
    History,
    Inspector,
    Mouse,
    Ruler,
}

pub fn icon(symbol: Icon) -> Element {
    let path_data = match symbol {
        Icon::Projects => "M3 4h7v7H3zM14 4h7v7h-7zM3 15h7v5H3zM14 15h7v5h-7z",
        Icon::Plus => "M5 12h14M12 5v14",
        Icon::Printer => "M3 20V4h18v16M2 20h20M3 8h6m6 0h6M9 6h6v5l-3 3-3-3zM7 17h10",
        Icon::Sliders => {
            "M3 6h4m4 0h10M3 12h10m4 0h4M3 18h4m4 0h10M7 4h4v4H7zM13 10h4v4h-4zM7 16h4v4H7z"
        }
        Icon::Layers => "m12 2 10 5-10 5L2 7zM2 12l10 5 10-5M2 17l10 5 10-5",
        Icon::Export => {
            "M12 15V2m-5 5 5-5 5 5M6 10H4a1 1 0 0 0-1 1v9a1 1 0 0 0 1 1h16a1 1 0 0 0 1-1v-9a1 1 0 0 0-1-1h-2"
        }
        Icon::Fit => "M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6M8 8h8v8H8z",
        Icon::Reset => "M3 4v6h6M3 10a9 9 0 1 1 2 8",
        Icon::Display => "M3 4h18v13H3zM8 21h8m-4-4v4",
        Icon::Perspective => "M3 6l18-4v20L3 18zM12 4v16M3 12h18",
        Icon::Edges => "m12 2 9 5v10l-9 5-9-5V7zM3 7l9 5 9-5m-9 5v10",
        Icon::Views => "M3 3h18v18H3zM3 12h18m-9 0v9",
        Icon::Explode => "M8 3H3v5m13-5h5v5M3 16v5h5m8 0h5v-5M3 3l6 6m6 6 6 6M3 21l6-6m6-6 6-6",
        Icon::Package => "M4 3h16v18H4zM10 3v3h2v3h-2v3h2v2m-2 0h4v4h-4z",
        Icon::History => "M3 4v6h6M3 10a9 9 0 1 1 2 8m7-11v5l3 2",
        Icon::Inspector => "M3 3h18v18H3zM14 3v18M6 7h5m-5 4h3",
        Icon::Mouse => "M5 9a7 7 0 0 1 14 0v6a7 7 0 0 1-14 0zM12 6v4",
        Icon::Ruler => "m2 16 14-14 6 6L8 22zM6 12l3 3m0-6 2 2m1-5 3 3",
    };
    rsx! {
        svg { class:"tool-icon", "aria-hidden":"true", view_box:"0 0 24 24", fill:"none",
            stroke:"currentColor", stroke_width:"1.8", stroke_linecap:"round", stroke_linejoin:"round",
            path { d:path_data }
        }
    }
}
