import java.util.Properties

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// Depoya girmeyen imza anahtarı. Yoksa hata ayıklama anahtarı kullanılır.
val imza = Properties().apply {
    val dosya = rootProject.file("key.properties")
    if (dosya.exists()) dosya.inputStream().use { load(it) }
}

android {
    namespace = "com.spotirust.spotirust_mobile"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "com.spotirust.mobile"
        val deneme = System.getenv("SPOTIRUST_AUTO_PREVIEW") == "true"
        if (deneme) {
            applicationIdSuffix = ".yunuslar"
            versionNameSuffix = "-auto"
        }
        manifestPlaceholders["uygulamaAdi"] = if (deneme) "Spotirust Yunuslar" else "Spotirust"
        // You can update the following values to match your application needs.
        // For more information, see: https://flutter.dev/to/review-gradle-config.
        minSdk = flutter.minSdkVersion
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    signingConfigs {
        if (!imza.isEmpty) {
            create("yayin") {
                storeFile = file(imza.getProperty("storeFile"))
                storePassword = imza.getProperty("password")
                keyAlias = imza.getProperty("keyAlias")
                keyPassword = imza.getProperty("password")
            }
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.getByName(if (imza.isEmpty) "debug" else "yayin")
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }
}

dependencies {
    // Spotify'ın Apache 2.0 lisanslı App Remote kitaplığı Maven'da yayınlanmıyor.
    implementation(files("libs/spotify-app-remote-release-0.8.0.aar"))
    implementation("com.google.code.gson:gson:2.13.2")
    implementation("androidx.core:core:1.17.0")
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

apply(from = "yunuslar.gradle")

flutter {
    source = "../.."
}
