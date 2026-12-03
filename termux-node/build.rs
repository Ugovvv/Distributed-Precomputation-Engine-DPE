fn main() {
    cc::Build::new()
        .cpp(true)
        .file("cpp/backend.cpp")
        .flag_if_supported("-std=c++20")
        .flag_if_supported("-O3")
        // ARMv8-A remains the compatible baseline.  NEON/ASIMD is baseline in AArch64.
        .flag_if_supported("-march=armv8-a")
        .compile("dce_termux_backend");
    println!("cargo:rerun-if-changed=cpp/backend.cpp");
}
