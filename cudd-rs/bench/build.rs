//! Links the prebuilt C CUDD library from `$CUDD_C_PREFIX/lib/libcudd.a`
//! (default `/utils/trans_proj/.temp/cinstall`), like `difftest/build.rs`.

fn main() {
    let prefix = std::env::var("CUDD_C_PREFIX").unwrap_or_else(|_| "/utils/trans_proj/.temp/cinstall".to_string());
    println!("cargo:rerun-if-env-changed=CUDD_C_PREFIX");
    println!("cargo:rerun-if-changed={}/lib/libcudd.a", prefix);
    println!("cargo:rustc-link-search=native={}/lib", prefix);
    println!("cargo:rustc-link-lib=static=cudd");
    println!("cargo:rustc-link-lib=dylib=m");
}
