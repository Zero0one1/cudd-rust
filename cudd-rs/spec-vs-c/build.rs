//! Links the prebuilt static C CUDD library.
//!
//! The install prefix is taken from the environment variable `CUDD_C_PREFIX`
//! (default `/utils/trans_proj/.temp/cinstall`); `$CUDD_C_PREFIX/lib/libcudd.a` is linked
//! statically, plus the C math library.

fn main() {
    let prefix = std::env::var("CUDD_C_PREFIX").unwrap_or_else(|_| "/utils/trans_proj/.temp/cinstall".to_string());
    let lib = std::path::Path::new(&prefix).join("lib");
    if !lib.join("libcudd.a").exists() {
        panic!("libcudd.a not found under {} (set CUDD_C_PREFIX)", lib.display());
    }
    println!("cargo:rerun-if-env-changed=CUDD_C_PREFIX");
    println!("cargo:rerun-if-changed={}", lib.join("libcudd.a").display());
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=static=cudd");
    println!("cargo:rustc-link-lib=m");
}
