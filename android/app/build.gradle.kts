import java.io.File

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "net.prigma.simpsonswall"
    compileSdk = 35

    defaultConfig {
        applicationId = "net.prigma.simpsonswall"
        minSdk = 26
        targetSdk = 35
        versionCode = 5
        versionName = "0.4.0"
        val defaultApi = System.getenv("DEFAULT_API_URL") ?: ""
        buildConfigField("String", "DEFAULT_API_URL", "\"$defaultApi\"")
    }

    buildFeatures {
        buildConfig = true
    }

    val ksPath = System.getenv("KEYSTORE_PATH")
    signingConfigs {
        if (!ksPath.isNullOrBlank() && File(ksPath).exists()) {
            create("release") {
                storeFile = File(ksPath)
                storePassword = System.getenv("KEYSTORE_PASSWORD")
                keyAlias = System.getenv("KEY_ALIAS")
                keyPassword = System.getenv("KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = if (!ksPath.isNullOrBlank() && File(ksPath).exists()) {
                signingConfigs.getByName("release")
            } else {
                signingConfigs.getByName("debug")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.appcompat:appcompat:1.7.0")
}
