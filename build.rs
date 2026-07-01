use std::env;

fn main() {
    let lib_dir = env::var("FLOWBRIGADE_LIB_DIR").unwrap_or_else(|_| "/tmp".to_string());
    println!("cargo:rustc-link-search=native={lib_dir}");
    println!("cargo:rustc-link-lib=dylib=flowbrigade");

    if cfg!(target_os = "linux") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,{lib_dir}");
    }

    println!("cargo:rerun-if-env-changed=FLOWBRIGADE_LIB_DIR");
}
