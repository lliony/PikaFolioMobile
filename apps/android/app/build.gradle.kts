plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "com.pikafolio.mobile"
    compileSdk = 35
    defaultConfig {
        applicationId = "com.pikafolio.mobile"
        minSdk = 29
        targetSdk = 35
        versionCode = 1
        versionName = "1.0.0"
    }
    val signing = listOf("PIKA_KEYSTORE_PATH", "PIKA_KEYSTORE_PASSWORD", "PIKA_KEY_ALIAS", "PIKA_KEY_PASSWORD")
        .map { providers.environmentVariable(it).orNull }
    val releaseKey = if (signing.all { !it.isNullOrBlank() }) {
        signingConfigs.create("release") {
            storeFile = file(requireNotNull(signing[0]))
            storePassword = signing[1]
            keyAlias = signing[2]
            keyPassword = signing[3]
        }
    } else null
    buildTypes {
        release {
            if (releaseKey != null) signingConfig = releaseKey
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }
    buildFeatures { compose = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    sourceSets["main"].apply {
        java.srcDir("../../../target/bindings/kotlin")
        jniLibs.srcDir("../../../target/android-jni")
    }
}
kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.04.01"))
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("io.coil-kt:coil-compose:2.7.0")
    implementation("io.coil-kt:coil-svg:2.7.0")
    implementation("net.java.dev.jna:jna:5.17.0@aar")
}

// 主机生成 Kotlin 源码。设备动态库单独用 tools/bindings/build_android.sh 构建。
val generateBindings by tasks.registering(Exec::class) {
    workingDir(rootProject.file("../.."))
    commandLine("bash", "tools/bindings/generate_bindings.sh", "target/bindings")
    inputs.files(rootProject.fileTree("../../crates") { include("**/*.rs", "**/Cargo.toml") })
    inputs.files(rootProject.file("../../Cargo.lock"), rootProject.file("../../tools/bindings/generate_bindings.sh"))
    outputs.dir(rootProject.file("../../target/bindings/kotlin"))
}
tasks.named("preBuild") { dependsOn(generateBindings) }
