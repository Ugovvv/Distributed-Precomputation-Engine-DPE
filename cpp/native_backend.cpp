#include "dce/native_backend.hpp"

#include <algorithm>
#include <thread>
#include <vector>

namespace dce {
rust::String cpu_name() {
#if defined(__x86_64__) || defined(_M_X64)
  return rust::String("x86_64 CPU");
#elif defined(__aarch64__)
  return rust::String("AArch64 CPU");
#else
  return rust::String("Native CPU");
#endif
}

std::uint32_t logical_cpus() {
  const auto value = std::thread::hardware_concurrency();
  return value == 0 ? 1 : value;
}

double native_vector_fma(std::uint64_t elements, std::uint32_t rounds) {
  // A real, deterministic CPU backend used by local and remote benchmark requests.
  std::vector<float> a(elements, 1.0001F), b(elements, 0.9999F), out(elements, 0.0F);
  for (std::uint32_t pass = 0; pass < rounds; ++pass) {
    for (std::uint64_t i = 0; i < elements; ++i) out[i] = a[i] * b[i] + out[i];
  }
  double checksum = 0.0;
  for (float value : out) checksum += value;
  return checksum;
}
}
