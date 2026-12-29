//! Windows only: the program's icon (the approved one, from the command line's assets), its version and a manifest (sharp on
//! every screen, long paths, UTF-8).

fn main() {
    println!("cargo:rerun-if-changed=../wavefront/assets/wavefront.ico");
    println!("cargo:rerun-if-changed=assets/wavefront.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("../wavefront/assets/wavefront.ico")
        .set("ProductName", "Wave")
        .set("FileDescription", "Wave")
        .set("CompanyName", "Quarter");
    // Microsoft's linker takes one manifest and gpui brings one, so a build of that kind has gpui's: sharp on every screen, but
    // without long paths and UTF-8. tools/release/windows.sh builds the other kind.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        r.set_manifest_file("assets/wavefront.manifest");
    }
    if std::env::consts::OS != "windows" {
        r.set_windres_path("x86_64-w64-mingw32-windres").set_ar_path("x86_64-w64-mingw32-ar");
    }
    r.compile().expect("the Windows resources compile");
}
