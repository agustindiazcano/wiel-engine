//! Builds the C17 physics kernels of `csrc/` when the `c-kernels` feature is enabled on native
//! targets. The hot file is compiled once per instruction set and the best one is chosen at
//! runtime. On `wasm32`, no C compiler is invoked and callers use the pure-Rust fallbacks.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "c-kernels")]
    {
        let target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
        if target_arch != "wasm32" {
            kernels(&target_arch);
        }
    }
}

#[cfg(feature = "c-kernels")]
fn kernels(target_arch: &str) {
    println!("cargo:rerun-if-changed=csrc");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it"));
    let x86 = target_arch == "x86_64";
    let build = |name: &str, file: &str, define: Option<&str>, gnu: &[&str], msvc: &[&str]| {
        let mut c = cc::Build::new();
        // Each variant in its own folder: the same source produces several objects.
        let dir = out.join(name);
        std::fs::create_dir_all(&dir).expect("folder for the kernels");
        c.file(file).std("c17").warnings(true).out_dir(dir);
        // Fast in debug builds too, so physics labs and tests stay interactive.
        c.opt_level(3).debug(false);
        if !x86 {
            c.define("WK_ONLY_SCALAR", None);
        }
        if let Some(d) = define {
            c.define(d, None);
        }
        let msvc_like = c.get_compiler().is_like_msvc();
        for flag in if msvc_like { msvc } else { gnu } {
            c.flag(flag);
        }
        if !msvc_like {
            // `a * b + c` is only fused where the code says so: equal runs in every build.
            c.flag("-ffp-contract=off")
                .flag("-fno-math-errno")
                .flag("-fno-trapping-math");
        }
        c.cargo_metadata(false).compile(name);
    };
    let physics = "csrc/phys/phys_kernel.c";
    std::thread::scope(|s| {
        s.spawn(|| build("wiel_phys_scalar", physics, None, &[], &[]));
        if x86 {
            s.spawn(|| build("wiel_phys_sse2", physics, Some("WK_SSE2"), &["-msse2"], &[]));
            s.spawn(|| {
                build(
                    "wiel_phys_avx2",
                    physics,
                    Some("WK_AVX2"),
                    &["-mavx2", "-mfma"],
                    &["/arch:AVX2"],
                )
            });
        }
        build("wiel_kernels", "csrc/wiel_kernels.c", None, &[], &[]);
    });
    // Caller first, since some linkers only resolve symbols forward.
    for name in ["wiel_kernels", "wiel_phys_scalar", "wiel_phys_sse2", "wiel_phys_avx2"] {
        if x86 || name == "wiel_kernels" || name == "wiel_phys_scalar" {
            println!("cargo:rustc-link-search=native={}", out.join(name).display());
            println!("cargo:rustc-link-lib=static={name}");
        }
    }
}
