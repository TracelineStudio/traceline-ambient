import org.gradle.api.file.FileSystemOperations
import org.gradle.process.ExecOperations
import javax.inject.Inject

plugins {
    id("com.android.application") version "9.2.1"
}

val repository = rootProject.layout.projectDirectory.dir("../..")

android {
    namespace = "org.traceline.player"
    compileSdk = 36
    ndkVersion = "30.0.16248370"

    sourceSets.named("main") {
        java.srcDir(repository.dir("crates/android-bridge/java"))
    }

    defaultConfig {
        applicationId = "org.traceline.player"
        minSdk = 23
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        ndk.abiFilters += "arm64-v8a"
        testInstrumentationRunner = "org.traceline.player.PlayerProbe"
    }
}

abstract class BundleAssets @Inject constructor(
    private val files: FileSystemOperations,
    private val exec: ExecOperations
) : DefaultTask() {
    @get:InputFile @get:PathSensitive(PathSensitivity.NAME_ONLY)
    abstract val packScript: RegularFileProperty

    @get:InputFiles @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val notices: ConfigurableFileCollection

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    @TaskAction
    fun bundle() {
        val catalog = temporaryDir.resolve("catalog")
        exec.exec {
            commandLine("python3", packScript.get().asFile, "--layout", "android", "--output", catalog)
        }
        files.sync {
            into(output)
            from(catalog) { exclude(".score-pack") }
            into("credits") {
                from(notices) {
                    eachFile {
                        if (name == "README.md") name = "${file.parentFile.name}.md"
                    }
                }
            }
        }
    }
}

abstract class BuildNative @Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:Internal abstract val repositoryRoot: DirectoryProperty
    @get:Internal abstract val ndk: DirectoryProperty
    @get:Internal abstract val rustTarget: DirectoryProperty
    @get:InputFile @get:PathSensitive(PathSensitivity.NAME_ONLY)
    abstract val buildScript: RegularFileProperty
    @get:OutputDirectory abstract val output: DirectoryProperty

    @TaskAction
    fun build() {
        exec.exec {
            workingDir(repositoryRoot.get().asFile)
            commandLine("sh", buildScript.get().asFile, ndk.get().asFile,
                rustTarget.get().asFile, output.get().asFile)
        }
    }
}

val bundleAssets by tasks.registering(BundleAssets::class) {
    packScript.set(repository.file("tools/score-pack.py"))
    notices.from(listOf("LICENSE", "NOTICE", "crates/ambient/assets/lofi/README.md",
        "crates/ambient/assets/lofi/LICENSE-jRhodes.txt", "crates/ambient/assets/piano/README.md")
        .map(repository::file))
    output.set(layout.buildDirectory.dir("generated/playerAssets"))
}
val ndkDirectory = androidComponents.sdkComponents.ndkDirectory
val buildNative by tasks.registering(BuildNative::class) {
    repositoryRoot.set(repository)
    ndk.set(ndkDirectory)
    buildScript.set(rootProject.layout.projectDirectory.file("build-native.sh"))
    rustTarget.set(layout.buildDirectory.dir("rust-target"))
    output.set(layout.buildDirectory.dir("generated/playerJniLibs"))
    // Cargo already tracks its source, asset, configuration and compiler inputs.
    outputs.upToDateWhen { false }
}

androidComponents.onVariants { variant ->
    variant.sources.assets?.addGeneratedSourceDirectory(bundleAssets, BundleAssets::output)
    variant.sources.jniLibs?.addGeneratedSourceDirectory(buildNative, BuildNative::output)
}
