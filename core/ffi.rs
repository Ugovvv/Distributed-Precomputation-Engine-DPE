#[cxx::bridge(namespace = "dce")]
pub mod ffi {
    unsafe extern "C++" {
        include!("dce/native_backend.hpp");
        fn cpu_name() -> String;
        fn logical_cpus() -> u32;
        fn native_vector_fma(elements: u64, rounds: u32) -> f64;
    }
}
