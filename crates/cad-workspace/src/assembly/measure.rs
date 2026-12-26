use super::Editor;
use daisy::components::button::{Button, ButtonSize};
use dioxus::prelude::*;

#[component]
pub fn Anchors(mut editor: Editor) -> Element {
    let doc = editor.doc();
    let index = editor.session.read().index(&doc);
    rsx! {
                if let Ok(poses)=doc.resolve() && !editor.hidden.read().contains(&doc.instances[index].id) {
                    for (name,anchor) in doc.anchors(index) {
                        {let point=poses[index].compose(anchor).translation();
                        rsx!{ Button {size:ButtonSize::Xs,key:"{name}","data-measure":name.clone(),
                            onclick:move |_| editor.measurement.write().push(point,true),{dioxus_parameters::placement::anchor_label(&name)}} }}
                    }
                }
    }
}
