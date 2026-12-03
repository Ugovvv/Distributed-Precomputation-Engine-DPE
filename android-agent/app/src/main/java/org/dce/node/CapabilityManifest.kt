package org.dce.node

import android.app.ActivityManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build

data class CapabilityManifest(
    val architecture: String, val os: String, val cpu: String, val simd: String,
    val availableMemoryBytes: Long, val vulkanVersion: String?, val vulkanCompute: Boolean,
    val openclVersion: String?, val availableBackends: List<String>, val restrictions: List<String>
) {
    fun wire(): String = listOf(
        "arch=$architecture", "os=$os", "cpu=$cpu", "simd=$simd", "memory=$availableMemoryBytes",
        "vulkan=${vulkanVersion ?: "unavailable"}", "vulkan_compute=$vulkanCompute",
        "opencl=${openclVersion ?: "not-probed"}", "backends=${availableBackends.joinToString(",")}",
        "restrictions=${restrictions.joinToString(",")}" ).joinToString("|")
}

object CapabilityProbe {
    fun collect(context: Context): CapabilityManifest {
        val pm = context.packageManager
        val version = pm.getSystemAvailableFeatures().firstOrNull { it.name == PackageManager.FEATURE_VULKAN_HARDWARE_VERSION }?.version
        val compute = pm.hasSystemFeature(PackageManager.FEATURE_VULKAN_HARDWARE_COMPUTE)
        val mem = ActivityManager.MemoryInfo().also { (context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).getMemoryInfo(it) }.availMem
        // OpenCL has no standard Android framework capability flag; do not advertise it without a native backend probe.
        return CapabilityManifest(Build.SUPPORTED_ABIS.firstOrNull() ?: "unknown", "Android ${Build.VERSION.RELEASE}", Build.HARDWARE,
            if (Build.SUPPORTED_ABIS.any { it == "arm64-v8a" }) "NEON (AArch64 ABI)" else "unknown", mem,
            version?.let { "${it shr 22}.${(it shr 12) and 0x3ff}.${it and 0xfff}" }, compute, null,
            listOf("cpu-cpp20-fma"), listOf("requires foreground-service user consent", "battery and thermal policy applied by service"))
    }
}
