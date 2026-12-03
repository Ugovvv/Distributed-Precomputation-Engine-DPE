#include <cstdint>
#include <vector>

extern "C" double dce_vector_fma(std::uint64_t elements, std::uint32_t rounds) {
  // AArch64 guarantees Advanced SIMD (NEON) in the ABI. The compiler may vectorize this
  // loop; no unverified ISA extension is selected by the build.
  std::vector<float> values(elements, 0.0F);
  for (std::uint32_t pass = 0; pass < rounds; ++pass)
    for (std::uint64_t i = 0; i < elements; ++i)
      values[i] = values[i] + 1.0001F * 0.9999F;
  double checksum = 0.0;
  for (float value : values) checksum += value;
  return checksum;
}
