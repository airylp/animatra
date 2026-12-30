//! Gives the Windows program its icon.

fn main() {
    println!("cargo:rerun-if-changed=../../windows/animatra.ico");
    #[cfg(windows)]
    if let Err(e) = winresource::WindowsResource::new().set_icon("../../windows/animatra.ico").compile() {
        println!("cargo:warning=icon: {e}");
    }
}
