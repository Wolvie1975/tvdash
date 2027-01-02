use std::collections::HashMap;
use std::path::PathBuf;

fn main() {
    let ui = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("ui");

    // (Cargo feature, library name used in laptop.slint, real shell, stub)
    let shells = [
        ("UI_METRO", "shell-metro", "metro/shell.slint", "stubs/metro.slint"),
        ("UI_PS5", "shell-ps5", "ps5/shell.slint", "stubs/ps5.slint"),
        ("UI_ORBIT", "shell-orbit", "orbit/shell.slint", "stubs/orbit.slint"),
        ("UI_FLOAT", "shell-float", "float/shell.slint", "stubs/float.slint"),
        ("UI_CINEMATIC", "shell-cinematic", "cinematic/shell.slint", "stubs/cinematic.slint"),
        ("UI_WINDOWS", "shell-windows", "windows/shell.slint", "stubs/windows.slint"),
        ("UI_BEAM", "shell-beam", "beam/shell.slint", "stubs/beam.slint"),
        ("UI_MATERIAL", "shell-material", "material/shell.slint", "stubs/material.slint"),
    ];

    let mut any = false;
    let mut library_paths = HashMap::new();
    for (feature, lib, real, stub) in shells {
        let on = std::env::var_os(format!("CARGO_FEATURE_{feature}")).is_some();
        any |= on;
        library_paths.insert(lib.to_string(), ui.join(if on { real } else { stub }));
    }
    assert!(
        any,
        "tvdash needs at least one dashboard UI feature (ui-metro, ui-ps5, ui-orbit, ui-float, ui-cinematic, ui-windows, ui-beam, ui-material)"
    );

    words(&ui.join("shared/words.slint"));

    let config = slint_build::CompilerConfiguration::new().with_library_paths(library_paths);
    slint_build::compile_with_config("ui/app.slint", config).expect("failed to compile Slint UI");

    // Windows: app icon (Explorer, taskbar, shortcuts) and version info in tvdash.exe.
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon = "../../packaging/windows/tvdash.ico";
        println!("cargo:rerun-if-changed={icon}");
        let mut res = winresource::WindowsResource::new();
        res.set_icon(icon).set("FileDescription", "tvdash").set("ProductName", "tvdash");
        res.compile().expect("failed to embed the Windows icon");
    }
}

/// The shared texts as Rust constants, so each one is written once.
fn words(slint: &std::path::Path) {
    println!("cargo:rerun-if-changed={}", slint.display());
    let source = std::fs::read_to_string(slint).expect("words.slint");
    let (mut out, mut names) = (String::new(), Vec::new());
    for line in source.lines().filter_map(|l| l.trim().strip_prefix("out property <string> ")) {
        let (name, text) = line.split_once(": ").expect("name: \"text\";");
        let name = name.replace('-', "_").to_uppercase();
        out += &format!("#[allow(dead_code)]\npub const {name}: &str = {}\n", text);
        names.push(name);
    }
    assert!(!names.is_empty(), "no texts in words.slint");
    out += &format!("#[cfg(test)]\npub const ALL: &[&str] = &[{}];\n", names.join(", "));
    let dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(dir.join("words.rs"), out).expect("failed to write words.rs");
}
