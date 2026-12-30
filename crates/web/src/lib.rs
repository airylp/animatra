//! The film inside a web page: draws the project on a canvas and nothing else. The page
//! (`crates/app/web`) is ordinary HTML and decides what to show.

#[cfg(target_arch = "wasm32")]
mod viewer;
