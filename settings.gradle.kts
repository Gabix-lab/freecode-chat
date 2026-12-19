pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "Freecode Chat"

// A natív Rust (eframe/egui) Android alkalmazás. A korábbi Kotlin app
// az app/ mappában referenciaként megmarad, de nem része a buildnek.
include(":android")
project(":android").projectDir = file("rust/android")
