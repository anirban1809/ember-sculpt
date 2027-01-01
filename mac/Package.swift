// swift-tools-version: 5.10
import PackageDescription

// The Rust engine must be built first. build.sh does that.
let engineLibrary = "\(Context.packageDirectory)/../engine/target/release/libember_engine.a"

let package = Package(
    name: "EmberModel",
    platforms: [.macOS(.v14)],
    targets: [
        // Tells Swift which functions the Rust engine has.
        .target(name: "EmberEngine"),
        .executableTarget(
            name: "EmberModel",
            dependencies: ["EmberEngine"],
            linkerSettings: [
                .unsafeFlags([engineLibrary]),
                // Assimp, inside the engine, needs these two parts of macOS.
                .linkedLibrary("c++"),
                .linkedLibrary("z"),
            ]
        ),
    ]
)
