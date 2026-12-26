use cad_workspace::{files, projects::Desk};
use dioxus::prelude::*;

#[component]
pub(super) fn ConfigurationSave(desk: Desk, mount: usize, ready: bool, project: bool) -> Element {
    let design = desk.design.read();
    let local = project && desk.library.local();
    let layout = cad_documents::supports_materialize(&design.model);
    let downloadable = ready && !desk.library.deleting();
    let waiting = !downloadable || desk.library.saving();
    let mut message = desk.message;
    let mut feedback = desk.feedback;
    rsx! {
        details { id:"configuration-save", class:"mb-3 text-xs",
            summary {class:"cursor-pointer font-semibold text-sm", "Save configuration"}
            div {class:"grid gap-2 min-w-0",
                p { id:"configuration-requires",
                    "To reopen, use Customizer with "
                    strong {"{design.model} v{design.model_version}"}
                    "."
                }
                p {"JSON saves settings only. It contains no printable parts or reusable template. Use Export or Prepare for geometry."}
                if layout {
                    p {id:"configuration-privacy", "Keep this file private. It includes the source layout and any notes."}
                }
                button {id:"configuration-download", class:"btn btn-sm", disabled:!downloadable,
                    aria_describedby:if layout {"configuration-requires configuration-privacy"} else {"configuration-requires"},
                    onclick:move |_| {
                        if mount != *desk.revision_key.peek() || desk.pending() || desk.prepare.active()
                            || desk.library.deleting() || desk.engine.accepted_job(&desk.design.peek()).is_none() {
                            return;
                        }
                        if files::save(&desk.design.peek()).is_err() {
                            message.set("Could not save this configuration".into());
                        } else {
                            feedback.set("Configuration JSON download started".into());
                        }
                    }, "Download configuration JSON"
                }
                if !local {
                    p { "Local projects stay in this browser profile. Keep a private backup in case storage is cleared." }
                    button {id:"configuration-local", class:"btn btn-sm", disabled:waiting,
                        onclick:move |_|desk.save_configuration(mount,false),
                        if project {"Save a local project copy"} else {"Save in a local project"}
                    }
                }
                if project {
                    p {"A variant starts with these settings. Edit it independently and compare it in Projects."}
                    button {id:"save-variant", class:"btn btn-sm btn-primary", disabled:waiting,
                        onclick:move |_|desk.save_configuration(mount,true), "Create named variant"
                    }
                    if !local {
                        p {"Session only. Download a project backup to keep all variants."}
                    }
                } else {
                    p {"Create a project to name and compare variants."}
                }
            }
        }
    }
}
