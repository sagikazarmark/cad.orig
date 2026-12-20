use dioxus::prelude::*;
#[cfg(feature = "a")]
mod three;
#[cfg(any(feature = "a", feature = "b"))]
mod view;
fn main() {
    std::panic::set_hook(Box::new(|p| {
        web_sys::console::error_1(&p.to_string().into())
    }));
    dioxus::launch(app);
}
#[cfg(not(any(feature = "a", feature = "b")))]
fn app() -> Element {
    rsx! {h1{"Fit gauge"}}
}

#[cfg(any(feature = "a", feature = "b"))]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    fn mount(fixed: bool);
    fn unmount();
    fn fit();
    fn edit();
    fn restart();
    fn download(ext: &str);
    fn reset_inputs();
    fn fixed_mode() -> bool;
    fn start_cad();
    fn stop_cad();
}
#[cfg(any(feature = "a", feature = "b"))]
#[component]
fn Panel(fixed: bool) -> Element {
    use_drop(unmount);
    rsx! {canvas{id:"scene",onmounted:move |_| mount(fixed)}}
}
#[cfg(any(feature = "a", feature = "b"))]
fn app() -> Element {
    let mut shown = use_signal(|| true);
    let mut fixed = use_signal(fixed_mode);
    // Start after the form is committed, independently of canvas and sidebar events.
    use_effect(move || {
        if !fixed() {
            start_cad();
        }
    });
    use_drop(stop_cad);
    let backend = if cfg!(feature = "a") {
        "A  /  three-d · WebGL2"
    } else {
        "B  /  wgpu · WebGPU"
    };
    rsx! {
    header{strong{"M0   /   FIT LAB"} span{"{backend}"}}
    main{
    section{
    div{class:"stage",
        if shown(){
            if fixed(){Panel{fixed:true}}else{Panel{fixed:false}}
        }
        canvas{id:"axes",width:100,height:100}
        div{id:"gpu"}
    }
    footer{button{id:"fit",onclick:move |_| fit(),"Fit view"} button{id:"toggle",onclick:move |_|shown.toggle(),if shown(){"Unmount"}else{"Mount"}} small{"Drag orbit · Shift drag pan · Scroll zoom"}}
    }
    aside{
    if fixed() {
        h1{"Fixed mesh"}
        p{id:"status",role:"status","Test shape with synthetic faces. CAD is off."}
        button{id:"start-cad",onclick:move |_|fixed.set(false),"Load live gauge"}
    } else {
    h1{"NUC fit gauge"}
    label{"Case" select{id:"model",onchange:move |_| edit(), option{value:"nuc7","NUC7"}option{value:"nuc8","NUC8"}}}
    label{"Side gap · mm" input{id:"gap",r#type:"number",initial_value:"0.30",min:"0",max:"1",step:"any",oninput:move |_|edit()}}
    button{id:"reset",onclick:move |_|reset_inputs(),"Reset"} " " button{id:"retry",onclick:move |_|restart(),"Restart CAD"}
    p{id:"status",role:"status","Starting CAD…"}
    output{id:"details"}
    }
    h3{"Selected face"} output{id:"selection","None"}
    if !fixed() {
    h3{"Download"}
    for ext in ["step","stl","glb"]{button{id:ext,disabled:true,onclick:move |_|download(ext),"{ext.to_uppercase()}"} " "}
    div{small{"STEP / STL · mm  |  GLB · metres"}}
    }
    }
    }
    }
}
