import java.util.Properties

plugins {
    id("com.android.application")
}

/**
 * Freecode Chat - natív Rust (eframe/egui) Android alkalmazás.
 *
 * A natív kód a Cargo workspace-ből készül (cargo-ndk), és a
 * src/main/jniLibs mappába kerül. Az aláíráskulcs a repón kívül van
 * (keystore.properties + .jks).
 */
val keystorePropsFile = rootProject.file("keystore.properties")
val keystoreProps = Properties().apply {
    if (keystorePropsFile.exists()) {
        keystorePropsFile.inputStream().use { load(it) }
    }
}
val hasKeystore = keystorePropsFile.exists() && keystoreProps.getProperty("storeFile") != null

android {
    namespace = "com.freecode.chatcontrol"
    compileSdk = 34

    defaultConfig {
        applicationId = "com.freecode.chatcontrol"
        minSdk = 26
        targetSdk = 34
        versionCode = 12
        versionName = "2.0.1"
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDir("src/main/jniLibs")
        }
    }

    if (hasKeystore) {
        signingConfigs {
            create("release") {
                storeFile = file(keystoreProps.getProperty("storeFile"))
                storePassword = keystoreProps.getProperty("storePassword")
                keyAlias = keystoreProps.getProperty("keyAlias")
                keyPassword = keystoreProps.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            isShrinkResources = false
            if (hasKeystore) {
                signingConfig = signingConfigs.getByName("release")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }
}
