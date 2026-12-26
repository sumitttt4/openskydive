import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// The release key lives outside the repository: in CI secrets, or in signing.properties here.
// Without it the build uses the debug key, which can't update an app signed with the real one.
val signing = Properties().apply {
    rootProject.file("signing.properties").takeIf { it.exists() }?.inputStream()?.use(::load)
}
fun signingValue(name: String): String? = System.getenv("ANDROID_$name")?.takeIf { it.isNotBlank() } ?: signing.getProperty(name)

android {
    signingConfigs {
        create("release") {
            signingValue("KEYSTORE_FILE")?.let {
                storeFile = file(it)
                storePassword = signingValue("KEYSTORE_PASSWORD")
                keyAlias = "openskydive"
                keyPassword = signingValue("KEYSTORE_PASSWORD")
            }
        }
    }
    namespace = "live.openskydive"
    compileSdk = 36
    defaultConfig {
        applicationId = "live.openskydive.app"
        // AccessibilityService.takeScreenshot needs Android 11.
        minSdk = 30
        targetSdk = 36
        versionCode = 3
        versionName = "0.3.0"
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.getByName(if (signingValue("KEYSTORE_FILE") != null) "release" else "debug")
        }
        debug { applicationIdSuffix = ".debug" }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    testOptions { unitTests.isReturnDefaultValues = true }
}

dependencies {
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20250517")
}
