fn main() {
    slint_build::compile("ui/dce.slint").expect("compile DCE desktop interface");
    cxx_build::bridge("core/ffi.rs")
        .file("cpp/native_backend.cpp")
        .include("cpp")
        .flag_if_supported("-std=c++20")
        .compile("dce_native");
    println!("cargo:rerun-if-changed=core/ffi.rs");
    println!("cargo:rerun-if-changed=cpp/native_backend.cpp");
    println!("cargo:rerun-if-changed=cpp/dce/native_backend.hpp");
    println!("cargo:rerun-if-changed=ui/dce.slint");
}
