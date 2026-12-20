//! Dioxus Native 0.7.10 doesn't implement element_coordinates or wheel.
//! Keep normal Blitz handling for the UI, route canvas gestures before it.
use crate::{Shared, app};
use anyrender::WindowRenderer;
use blitz_shell::{
    BlitzApplication, BlitzShellEvent, View, WindowConfig, create_default_event_loop,
};
use dioxus::prelude::{ScopeId, VirtualDom};
use dioxus_native::{DioxusDocument, DioxusNativeWindowRenderer as Renderer};
use std::time::Instant;
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition},
    event::{MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

pub fn run(lab: Shared) -> Result<(), String> {
    let event_loop = create_default_event_loop();
    let mut shell = BlitzApplication::new(event_loop.create_proxy());
    let renderer = Renderer::new();
    let dom = VirtualDom::new(app)
        .with_root_context(renderer.clone())
        .with_root_context(lab.clone());
    let mut doc = DioxusDocument::new(dom, Default::default());
    doc.initial_build();
    let attributes = Window::default_attributes()
        .with_title("Fit Lab Native")
        .with_inner_size(LogicalSize::new(960, 660))
        .with_min_inner_size(LogicalSize::new(760, 500));
    shell.add_window(WindowConfig::with_attributes(
        Box::new(doc),
        renderer,
        attributes,
    ));
    let mut host = Host {
        shell,
        lab,
        drag: None,
        cursor: None,
        start: Instant::now(),
    };
    event_loop.run_app(&mut host).map_err(|e| e.to_string())
}

struct Host {
    shell: BlitzApplication<Renderer>,
    lab: Shared,
    cursor: Option<PhysicalPosition<f64>>,
    drag: Option<Drag>,
    start: Instant,
}

struct Drag {
    view: usize,
    pan: bool,
    last: PhysicalPosition<f64>,
    moved: bool,
    height: f32,
    aspect: f32,
}

struct Target {
    view: usize,
    uv: [f32; 2],
    height: f32,
    aspect: f32,
}

fn target(window: &View<Renderer>, pos: PhysicalPosition<f64>) -> Option<Target> {
    let doc = &window.doc;
    let scale = doc.viewport().scale();
    let scroll = doc.viewport_scroll();
    let hit = doc.hit(
        pos.x as f32 / scale + scroll.x as f32,
        pos.y as f32 / scale + scroll.y as f32,
    )?;
    let node = doc.get_node(hit.node_id)?;
    let view = node.attr("data-view".into())?.parse().ok()?;
    let size = node.final_layout.size;
    let height = size.height * scale;
    let width = size.width * scale;
    (width >= 1. && height >= 1.).then_some(Target {
        view,
        uv: [hit.x / size.width, hit.y / size.height],
        height,
        aspect: width.floor() / height.floor(),
    })
}

impl ApplicationHandler<BlitzShellEvent> for Host {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        self.shell.resumed(el);
    }

    fn suspended(&mut self, el: &ActiveEventLoop) {
        self.drag = None;
        self.shell.suspended(el);
    }

    fn user_event(&mut self, el: &ActiveEventLoop, event: BlitzShellEvent) {
        self.shell.user_event(el, event);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.shell.windows.get_mut(&id) else {
            return;
        };
        match event {
            WindowEvent::RedrawRequested => {
                // Blitz's default View::redraw schedules another frame for every
                // sourced canvas. This document has no animations; paint once.
                let viewport = window.doc.viewport();
                let (w, h) = viewport.window_size;
                let scale = viewport.scale_f64();
                if w > 0 && h > 0 {
                    let time = window.current_animation_time();
                    window.doc.resolve(time);
                    window
                        .renderer
                        .render(|scene| blitz_paint::paint_scene(scene, &window.doc, scale, w, h));
                }
                return;
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some(position);
                if let Some(drag) = &mut self.drag {
                    let dx = (position.x - drag.last.x) as f32;
                    let dy = (position.y - drag.last.y) as f32;
                    if drag.moved || dx.hypot(dy) > 3. * window.doc.viewport().scale() {
                        drag.moved = true;
                        drag.last = position;
                        self.lab.borrow_mut().pose[drag.view].drag(
                            dx / drag.height,
                            dy / drag.height,
                            drag.aspect,
                            drag.pan,
                        );
                        window.request_redraw();
                    }
                }
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => {
                let current = self.cursor.and_then(|p| target(window, p));
                if state.is_pressed() {
                    if let (Some(t), Some(last)) = (current, self.cursor) {
                        self.drag = Some(Drag {
                            view: t.view,
                            last,
                            moved: false,
                            pan: window.keyboard_modifiers.state().shift_key(),
                            height: t.height,
                            aspect: t.aspect,
                        });
                        return;
                    }
                } else if let Some(drag) = self.drag.take() {
                    if drag.moved {
                        eprintln!("drag view={} pan={}", drag.view, drag.pan);
                    } else if let Some(t) = current.filter(|t| t.view == drag.view) {
                        self.lab
                            .borrow_mut()
                            .pick(t.view, t.aspect, t.uv[0], t.uv[1]);
                        window
                            .downcast_doc_mut::<DioxusDocument>()
                            .vdom
                            .mark_dirty(ScopeId::APP);
                        window.poll();
                        window.request_redraw();
                    }
                    return;
                } else if window.buttons.is_empty() {
                    // The matching press was consumed and its drag cancelled.
                    // Blitz toggles its button bit on mouse-up.
                    return;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some(t) = self.cursor.and_then(|p| target(window, p)) {
                    let dy = match delta {
                        MouseScrollDelta::LineDelta(_, y) => -100. * y,
                        MouseScrollDelta::PixelDelta(p) => {
                            -p.y as f32 / window.doc.viewport().scale()
                        }
                    };
                    self.lab.borrow_mut().pose[t.view].wheel(dy);
                    eprintln!("wheel view={} dy={dy}", t.view);
                    window.request_redraw();
                    return;
                }
            }
            WindowEvent::Focused(false)
            | WindowEvent::CursorLeft { .. }
            | WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. } => {
                self.cursor = None;
                if self.drag.take().is_some() {
                    eprintln!("drag cancelled");
                }
            }
            WindowEvent::KeyboardInput { ref event, .. }
                if event.physical_key == PhysicalKey::Code(KeyCode::F2) =>
            {
                if event.state.is_pressed() {
                    let lab = self.lab.borrow();
                    eprintln!(
                        "stats ms={} paints={} draws={}",
                        self.start.elapsed().as_millis(),
                        lab.paints,
                        lab.draws
                    );
                }
                return;
            }
            _ => {}
        }
        self.shell.window_event(el, id, event);
    }
}
