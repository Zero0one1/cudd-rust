//! Links the prebuilt C CUDD library from `$CUDD_C_PREFIX/lib/libcudd.a`
//! (default `/utils/trans_proj/.temp/cinstall`).

fn main() {
    let prefix = std::env::var("CUDD_C_PREFIX").unwrap_or_else(|_| "/utils/trans_proj/.temp/cinstall".to_string());
    println!("cargo:rerun-if-env-changed=CUDD_C_PREFIX");
    println!("cargo:rerun-if-changed={}/lib/libcudd.a", prefix);
    println!("cargo:rustc-link-search=native={}/lib", prefix);
    // G1b: shim exposing the x87 `long double` of Cudd_LdblCountMinterm.
    {
        let out = std::env::var("OUT_DIR").unwrap();
        let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
        println!("cargo:rerun-if-changed=csrc/g1b_shim.c");
        let obj = format!("{}/g1b_shim.o", out);
        let ok = std::process::Command::new(&cc)
            .args(["-O2", "-c", "csrc/g1b_shim.c", "-o", &obj])
            .arg(format!("-I{}/include", prefix))
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok, "compiling csrc/g1b_shim.c failed");
        let lib = format!("{}/libg1bshim.a", out);
        let ok = std::process::Command::new("ar")
            .args(["crs", &lib, &obj])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok, "archiving g1b_shim.o failed");
        println!("cargo:rustc-link-search=native={}", out);
        println!("cargo:rustc-link-lib=static=g1bshim");
    }
    // V-gaps: fault-injection shim; reads the free list through cuddInt.h,
    // so it is compiled against the C sources and the config.h of the C build.
    {
        let out = std::env::var("OUT_DIR").unwrap();
        let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
        let src = std::env::var("CUDD_C_SRC").unwrap_or_else(|_| {
            format!("{}/../../src_c", std::env::var("CARGO_MANIFEST_DIR").unwrap())
        });
        let bld = std::env::var("CUDD_C_BUILD").unwrap_or_else(|_| "/utils/trans_proj/.temp/cbuild".to_string());
        println!("cargo:rerun-if-env-changed=CUDD_C_SRC");
        println!("cargo:rerun-if-env-changed=CUDD_C_BUILD");
        println!("cargo:rerun-if-changed=csrc/fault_shim.c");
        let obj = format!("{}/fault_shim.o", out);
        let mut cmd = std::process::Command::new(&cc);
        cmd.args(["-O2", "-DHAVE_CONFIG_H", "-c", "csrc/fault_shim.c", "-o", &obj]).arg(format!("-I{}", bld));
        for d in ["cudd", "st", "mtr", "epd", "util"] {
            cmd.arg(format!("-I{}/{}", src, d));
        }
        let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
        assert!(ok, "compiling csrc/fault_shim.c failed");
        let lib = format!("{}/libfaultshim.a", out);
        let ok = std::process::Command::new("ar")
            .args(["crs", &lib, &obj])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(ok, "archiving fault_shim.o failed");
        println!("cargo:rustc-link-lib=static=faultshim");
    }
    println!("cargo:rustc-link-lib=static=cudd");
    println!("cargo:rustc-link-lib=dylib=m");
}
