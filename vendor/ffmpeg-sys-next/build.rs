//! Build script for the vendored `ffmpeg-sys-next` patch.
//!
//! The upstream crate regenerates its FFI bindings with libclang on every
//! clean build. That makes a double-clickable native distribution depend on a
//! 150 MB clang runtime. The bindings for the vendored FFmpeg 6.1 headers are
//! checked in instead, so this script only wires the system shared libraries.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

// Generate a native MinGW delay-import archive from this exact SDK. No DLL is
// embedded; ld pulls only the requested thunks. Data exports cannot be delay
// imported: only emit entry points in executable sections, fail at link time
// rather than providing a callable thunk for a data address.
fn delay_import(out: &Path, dll: &Path, library: &str) {
    use object::{read::pe::PeFile64, Object, ObjectSection, SectionKind};
    let data = fs::read(dll).expect("read FFmpeg SDK DLL");
    let pe = PeFile64::parse(&*data).expect("FFmpeg DLL must be PE64");
    let code: Vec<_> = pe
        .sections()
        .filter(|s| s.kind() == SectionKind::Text)
        .map(|s| s.address()..s.address() + s.size())
        .collect();
    let mut def = String::from("EXPORTS\n");
    for entry in pe.exports().expect("read FFmpeg exports") {
        if code.iter().any(|r| r.contains(&entry.address())) {
            let name = std::str::from_utf8(entry.name()).expect("C export name");
            // Public FFmpeg C ABI identifiers, not forwarded exports or ordinals.
            if name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                def.push_str(name);
                def.push('\n');
            }
        }
    }
    let definition = format!("{library}.def");
    fs::write(out.join(&definition), def).expect("write FFmpeg definition");
    let name = format!("panda_delay_{library}");
    let tool = env::var_os("DLLTOOL").unwrap_or_else(|| {
        if cfg!(windows) {
            "dlltool".into()
        } else {
            "x86_64-w64-mingw32-dlltool".into()
        }
    });
    let status = Command::new(tool)
        .current_dir(out)
        .args(["-m", "i386:x86-64", "-d", &definition, "-D"])
        .arg(dll.file_name().unwrap())
        .args(["-y", &format!("lib{name}.a")])
        .status()
        .expect("run MinGW dlltool (see docs/WINDOWS.md)");
    assert!(
        status.success(),
        "dlltool could not build the delay imports for {library}"
    );
    println!("cargo:rustc-link-lib=static:-bundle={name}");
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let bindings = manifest.join("bindings.rs");
    fs::copy(&bindings, out.join("bindings.rs")).expect("copy vendored bindings");

    println!("cargo:rerun-if-changed={}", bindings.display());
    println!("cargo:rerun-if-env-changed=FFMPEG_DIR");

    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let windows_gnu = os == "windows" && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu");
    let sdk = env::var_os("FFMPEG_DIR")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from);
    let vendor = manifest.parent().unwrap().join("ffmpeg");
    // Only the Linux linker symlinks are checked in. A Windows GNU SDK must
    // supply the versioned PE DLLs themselves, all from the same bin directory.
    let search = if windows_gnu {
        Some(sdk.unwrap_or(vendor).join("bin"))
    } else {
        sdk.or_else(|| (os == "linux").then_some(vendor))
            .map(|root| root.join("lib"))
    };
    if let Some(dir) = &search {
        println!("cargo:rustc-link-search=native={}", dir.display());
    }

    // The checked-in bindings were generated against FFmpeg 6.1 (libavcodec
    // 60.31). Emit the same version metadata upstream's build script would.
    const VERSIONS: [(&str, bool); 21] = [
        ("ffmpeg_3_0", true),
        ("ffmpeg_3_1", true),
        ("ffmpeg_3_2", true),
        ("ffmpeg_3_3", true),
        ("ffmpeg_3_4", true),
        ("ffmpeg_4_0", true),
        ("ffmpeg_4_1", true),
        ("ffmpeg_4_2", true),
        ("ffmpeg_4_3", true),
        ("ffmpeg_4_4", true),
        ("ffmpeg_5_0", true),
        ("ffmpeg_5_1", true),
        ("ffmpeg_6_0", true),
        ("ffmpeg_6_1", true),
        ("ffmpeg_7_0", false),
        ("ffmpeg_7_1", false),
        ("ffmpeg_8_0", false),
        ("ffmpeg_8_1", false),
        ("ffmpeg_9_0", false),
        ("ffmpeg_9_1", false),
        ("non_exhaustive_enums", false),
    ];
    for &(flag, enabled) in &VERSIONS {
        println!("cargo:rustc-check-cfg=cfg(feature, values(\"{flag}\"))");
        if enabled {
            println!("cargo:rustc-cfg=feature=\"{flag}\"");
            println!("cargo:{flag}=true");
        } else {
            println!("cargo:{flag}=");
        }
    }

    let delay = windows_gnu && env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64");
    if delay {
        println!("cargo:rerun-if-env-changed=DLLTOOL");
        println!("cargo:rustc-link-search=native={}", out.display());
    }
    let mut missing = Vec::new();
    for (library, major, feature) in [
        ("avcodec", 60, "CARGO_FEATURE_AVCODEC"),
        ("avdevice", 60, "CARGO_FEATURE_AVDEVICE"),
        ("avfilter", 9, "CARGO_FEATURE_AVFILTER"),
        ("avformat", 60, "CARGO_FEATURE_AVFORMAT"),
        ("avresample", 4, "CARGO_FEATURE_AVRESAMPLE"),
        ("avutil", 58, ""),
        ("postproc", 57, "CARGO_FEATURE_POSTPROC"),
        ("swresample", 4, "CARGO_FEATURE_SWRESAMPLE"),
        ("swscale", 7, "CARGO_FEATURE_SWSCALE"),
    ] {
        if feature.is_empty() || env::var_os(feature).is_some() {
            if windows_gnu {
                // MinGW ld can import from a PE DLL directly. Bind to the
                // exact ABI our structs describe, not an unversioned .a for a
                // different libavcodec elsewhere on PATH/LIBRARY_PATH.
                let dll = format!("{library}-{major}.dll");
                let path = search.as_ref().unwrap().join(&dll);
                if path.is_file() {
                    println!("cargo:rerun-if-changed={}", path.display());
                    if delay {
                        delay_import(&out, &path, library);
                    } else {
                        println!("cargo:rustc-link-lib=dylib:+verbatim={dll}");
                    }
                } else {
                    missing.push(dll.clone());
                }
            } else {
                println!("cargo:rustc-link-lib=dylib={library}");
            }
        }
    }
    if delay {
        println!("cargo:rustc-link-lib=static:-bundle=delayimp");
    }
    if !missing.is_empty() {
        panic!(
            "Missing FFmpeg 6.1 shared DLLs in {}: {}. From rust/ run .\\tools\\windows-gnu.ps1 in PowerShell, or set FFMPEG_DIR to the SDK root containing bin/ (not to ffmpeg.exe). See docs/WINDOWS.md.",
            search.unwrap().display(), missing.join(", ")
        );
    }
}
