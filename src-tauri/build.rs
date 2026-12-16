fn main() {
    // driver USB per i LED su macOS (richieste di controllo IOKit, funziona accanto ad altri programmi)
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new().file("native/hxusb.c").compile("hxusb");
        // servizio "tasti Mac sempre attivi" (eventi di launchd)
        cc::Build::new().file("native/agent.c").compile("ekagent");
        // feature report HID per il mouse
        cc::Build::new().file("native/usbctl.c").compile("ekusbctl");
        println!("cargo:rerun-if-changed=native/usbctl.c");
        println!("cargo:rerun-if-changed=native/agent.c");
        println!("cargo:rustc-link-lib=framework=IOKit");
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
        println!("cargo:rerun-if-changed=native/hxusb.c");
    }
    // controllo della compilazione per Windows da un Mac (manca il compilatore di risorse)
    if std::env::var("EMBERKEYS_CROSS_CHECK").is_ok() {
        return;
    }
    tauri_build::build()
}
