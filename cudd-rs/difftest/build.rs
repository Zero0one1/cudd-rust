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
    println!("cargo:rustc-link-lib=static=cudd");
    println!("cargo:rustc-link-lib=dylib=m");
}
