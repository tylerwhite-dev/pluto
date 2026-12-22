fn main() {
    println!("cargo:rerun-if-changed=assets/icons/pluto.rc");
    println!("cargo:rerun-if-changed=assets/icons/pluto.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            // Rune's DirectComposition startup exceeds the default stack in debug builds.
            println!("cargo:rustc-link-arg-bin=pluto-gui=/STACK:8388608");
        }
        embed_resource::compile("assets/icons/pluto.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Cannot embed the Pluto application icon");
    }
}
