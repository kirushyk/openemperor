//! Compiles the per-OS shim with the system compiler. No `cc` crate on purpose.

use std::env;
use std::fmt::Write;
use std::fs;
use std::path::Path;
use std::process::Command;

fn run(cmd: &mut Command) {
    let status = cmd
        .status()
        .unwrap_or_else(|e| panic!("failed to start {cmd:?}: {e}"));
    assert!(status.success(), "command failed: {cmd:?}");
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=shim");

    let out = env::var("OUT_DIR").unwrap();
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let out = Path::new(&out);
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=oeshim");

    match os.as_str() {
        "macos" => build_macos(out),
        "linux" => build_linux(out),
        "windows" => build_windows(out),
        other => panic!("unsupported target OS: {other}"),
    }
}

fn build_macos(out: &Path) {
    embed_shaders(out);
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        _ => "x86_64",
    };
    let objects = ["macos_metal", "macos_tls"].map(|name| {
        let obj = out.join(format!("{name}.o"));
        run(Command::new("clang")
            .arg("-c")
            .arg(format!("shim/{name}.m"))
            .args(["-fobjc-arc", "-O2", "-Wall", "-Wextra"])
            .args(["-arch", arch, "-mmacosx-version-min=12.0", "-Ishim", "-I"])
            .arg(out)
            .arg("-o")
            .arg(&obj));
        obj
    });
    let movie = out.join("movie_ffmpeg.o");
    let ffmpeg = ffmpeg_flags();
    run(Command::new("clang")
        .args(["-c", "shim/movie_ffmpeg.c", "-O2", "-Wall", "-Wextra"])
        .args(["-arch", arch, "-mmacosx-version-min=12.0", "-Ishim"])
        .args(ffmpeg.iter().filter(|flag| flag.starts_with("-I")))
        .arg("-o")
        .arg(&movie));
    // pkg-config names the version's own folders, which go when Homebrew upgrades FFmpeg: look
    // again then, not link against a folder that is no longer there.
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
    for flag in &ffmpeg {
        if let Some(dir) = flag.strip_prefix("-I") {
            println!("cargo:rerun-if-changed={dir}");
        } else if let Some(dir) = flag.strip_prefix("-L") {
            println!("cargo:rerun-if-changed={dir}");
            println!("cargo:rustc-link-search=native={dir}");
        } else if let Some(lib) = flag.strip_prefix("-l") {
            println!("cargo:rustc-link-lib=dylib={lib}");
        }
    }
    run(Command::new("ar")
        .arg("crs")
        .arg(out.join("liboeshim.a"))
        .args(&objects)
        .arg(&movie));
    for framework in [
        "Cocoa",
        "Metal",
        "QuartzCore",
        "CoreGraphics",
        "CoreText",
        "AudioToolbox",
        "Network",
        "Security",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}

/// Writes the Metal shaders out as a C string the shim compiles at startup, as
/// `kShaderSource` in `macos_shaders.h`.
fn embed_shaders(out: &Path) {
    let source = fs::read_to_string("shim/shaders/macos.metal").unwrap();
    let mut header = String::from("static const char kShaderSource[] =\n");
    for line in source.lines() {
        let escaped = line.replace('\\', "\\\\").replace('"', "\\\"");
        writeln!(header, "    \"{escaped}\\n\"").unwrap();
    }
    header.push_str("    ;\n");
    fs::write(out.join("macos_shaders.h"), header).unwrap();
}

/// Where FFmpeg's headers and libraries are, as compiler and linker flags: as pkg-config says,
/// or else where Homebrew puts them.
fn ffmpeg_flags() -> Vec<String> {
    const LIBRARIES: [&str; 5] = [
        "libavformat",
        "libavcodec",
        "libswscale",
        "libswresample",
        "libavutil",
    ];
    let found = Command::new("pkg-config")
        .args(["--cflags", "--libs"])
        .args(LIBRARIES)
        .output()
        .ok()
        .filter(|out| out.status.success());
    match found {
        Some(out) => String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .map(str::to_owned)
            .collect(),
        None => {
            let prefix = "/opt/homebrew/opt/ffmpeg";
            let mut flags = vec![format!("-I{prefix}/include"), format!("-L{prefix}/lib")];
            flags.extend(LIBRARIES.map(|lib| format!("-l{}", &lib[3..])));
            flags
        }
    }
}

/// PROTOTYPE: not built yet. Requires glslc, the Vulkan loader, and X11 headers.
fn build_linux(out: &Path) {
    let mut header = String::new();
    for (stage, name) in [("vert", "quad_vert_spv"), ("frag", "quad_frag_spv")] {
        let spv = out.join(format!("quad.{stage}.spv"));
        run(Command::new("glslc")
            .arg(format!("shim/shaders/quad.{stage}"))
            .arg("-o")
            .arg(&spv));
        let bytes = fs::read(&spv).unwrap();
        let words: Vec<String> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&word| format!("0x{:08x}", u32::from_le_bytes(word)))
            .collect();
        writeln!(
            header,
            "static const uint32_t {name}[] = {{{}}};",
            words.join(",")
        )
        .unwrap();
    }
    fs::write(out.join("quad_spv.h"), header).unwrap();

    let obj = out.join("linux_vulkan.o");
    run(Command::new("cc")
        .args([
            "-c",
            "shim/linux_vulkan.c",
            "-std=c11",
            "-O2",
            "-Wall",
            "-Wextra",
            "-Ishim",
            "-I",
        ])
        .arg(out)
        .arg("-o")
        .arg(&obj));
    run(Command::new("ar")
        .arg("crs")
        .arg(out.join("liboeshim.a"))
        .arg(&obj));
    println!("cargo:rustc-link-lib=vulkan");
    println!("cargo:rustc-link-lib=X11");
}

/// PROTOTYPE: not built yet. Run from a Visual Studio developer prompt.
fn build_windows(out: &Path) {
    let obj = out.join("windows_d3d11.obj");
    run(Command::new("cl")
        .args([
            "/nologo",
            "/c",
            "/O2",
            "/W4",
            "/Ishim",
            "shim/windows_d3d11.c",
        ])
        .arg(format!("/Fo{}", obj.display())));
    run(Command::new("lib")
        .arg("/nologo")
        .arg(format!("/OUT:{}", out.join("oeshim.lib").display()))
        .arg(&obj));
    for lib in ["user32", "d3d11", "dxgi", "d3dcompiler", "dxguid"] {
        println!("cargo:rustc-link-lib={lib}");
    }
}
