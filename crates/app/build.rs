//! Includes the browser viewer, if it has been built, and gives the Windows program its icon.

use std::{env, fs, path::Path};

fn main() {
    let dist = Path::new("../../target/web-dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    // Without the viewer the application still builds; only the web page is missing.
    for name in ["viewer.js.gz", "viewer_bg.wasm.gz"] {
        let from = dist.join(name);
        println!("cargo:rerun-if-changed={}", from.display());
        fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join(name), fs::read(from).unwrap_or_default()).unwrap();
    }
    println!("cargo:rerun-if-changed=../../windows/animatra.ico");
    #[cfg(windows)]
    if let Err(e) = winresource::WindowsResource::new().set_icon("../../windows/animatra.ico").compile() {
        println!("cargo:warning=icon: {e}");
    }
}
