plugins { id("com.android.application"); id("org.jetbrains.kotlin.android") }

val rustOutput = layout.buildDirectory.dir("rust")
val buildRustCore = tasks.register<Exec>("buildRustCore") {
    workingDir = file("../rust-core")
    commandLine("cargo", "ndk", "-t", "arm64-v8a", "-o", rustOutput.get().asFile.absolutePath, "build", "--release")
}

android { namespace = "org.dce.node"; compileSdk = 35
    defaultConfig { applicationId = "org.dce.node"; minSdk = 26; targetSdk = 35; versionCode = 1; versionName = "0.1.0"
        ndk { abiFilters += listOf("arm64-v8a") }
        externalNativeBuild { cmake { cppFlags += listOf("-std=c++20") } }
    }
    externalNativeBuild { cmake { path = file("src/main/cpp/CMakeLists.txt") } }
}

tasks.configureEach {
    if (name.contains("configureCMake") || name.contains("externalNativeBuild")) dependsOn(buildRustCore)
}
