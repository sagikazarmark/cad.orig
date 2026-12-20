use dioxus::prelude::*;
use dioxus_desktop::{Config, wry::http::Response};

fn main() {
    let root = std::path::Path::new("dist")
        .canonicalize()
        .expect("build web assets first");
    let config = Config::new().with_custom_protocol("fitlab", move |_, req| {
        let path = root.join(req.uri().path().trim_start_matches('/'));
        let mime = match path.extension().and_then(|v| v.to_str()) {
            Some("wasm") => "application/wasm",
            Some("js") => "text/javascript",
            Some("html") => "text/html",
            _ => {
                return Response::builder()
                    .status(404)
                    .body(Default::default())
                    .unwrap();
            }
        };
        match path
            .canonicalize()
            .ok()
            .filter(|p| p.starts_with(&root))
            .and_then(|p| std::fs::read(p).ok())
        {
            Some(data) => Response::builder()
                .header("Content-Type", mime)
                .header("Access-Control-Allow-Origin", "*")
                .body(data.into())
                .unwrap(),
            None => Response::builder()
                .status(404)
                .body(Default::default())
                .unwrap(),
        }
    });
    dioxus_desktop::launch::launch(app, vec![], vec![Box::new(config)]);
}

fn app() -> Element {
    rsx! {
        div { "Dioxus Desktop · local web build A" }
        iframe { src: "fitlab://local/a/index.html", style: "width: 98vw; height: 92vh; border: 0" }
    }
}
