#include <jni.h>
#include <cstdint>
#include <vector>

struct BenchmarkTask { std::uint64_t elements; std::uint32_t rounds; };
extern "C" bool dce_task_is_valid(BenchmarkTask task);

static double vector_fma(std::uint64_t elements, std::uint32_t rounds) {
    std::vector<float> values(elements, 0.0F);
    for (std::uint32_t round = 0; round < rounds; ++round)
        for (std::uint64_t i = 0; i < elements; ++i)
            values[i] = 1.0001F * 0.9999F + values[i];
    double checksum = 0.0;
    for (float value : values) checksum += value;
    return checksum;
}

extern "C" JNIEXPORT jboolean JNICALL
Java_org_dce_node_NativeBridge_nativeTaskIsValid(JNIEnv*, jobject, jlong elements, jint rounds) {
    if (elements <= 0 || rounds <= 0) return JNI_FALSE;
    return dce_task_is_valid({static_cast<std::uint64_t>(elements), static_cast<std::uint32_t>(rounds)}) ? JNI_TRUE : JNI_FALSE;
}

extern "C" JNIEXPORT jdouble JNICALL
Java_org_dce_node_NativeBridge_nativeVectorFma(JNIEnv*, jobject, jlong elements, jint rounds) {
    if (elements <= 0 || rounds <= 0) return 0.0;
    return vector_fma(static_cast<std::uint64_t>(elements), static_cast<std::uint32_t>(rounds));
}
