#![forbid(unsafe_code)]

pub mod geometry;
pub mod policy;
pub mod print;

#[cfg(target_arch = "wasm32")]
mod app;
#[cfg(target_arch = "wasm32")]
mod browser;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn start() {
    let root = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("root"))
        .expect("Collage Studio requires a root element");
    yew::Renderer::<app::App>::with_root(root).render();
}
