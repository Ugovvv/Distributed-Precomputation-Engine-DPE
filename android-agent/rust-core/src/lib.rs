//! Typed DCE task validation invoked from Kotlin through JNI and the C++ backend.
#[repr(C)]
pub struct BenchmarkTask { pub elements: u64, pub rounds: u32 }
#[unsafe(no_mangle)]
pub extern "C" fn dce_task_is_valid(task: BenchmarkTask) -> bool { task.elements > 0 && task.elements <= 250_000_000 && task.rounds > 0 && task.rounds <= 10_000 }
