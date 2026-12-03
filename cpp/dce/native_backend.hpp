#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace dce {
rust::String cpu_name();
std::uint32_t logical_cpus();
double native_vector_fma(std::uint64_t elements, std::uint32_t rounds);
}
