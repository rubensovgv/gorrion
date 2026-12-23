import Foundation
// swift-tools-version: 6.2
import PackageDescription

let vendor =
  FileManager.default.homeDirectoryForCurrentUser.path + "/Library/Caches/gorrion-vendor/static"

let package = Package(
  name: "Gorrion", platforms: [.macOS(.v15)],
  products: [
    .library(name: "GorrionCore", targets: ["GorrionCore"]),
    .executable(name: "Gorrion", targets: ["Gorrion"]),
  ],
  dependencies: [
    .package(url: "https://github.com/FluidInference/FluidAudio.git", exact: "0.18.8", traits: [])
  ],
  targets: [
    .systemLibrary(name: "CWhisper", path: "Vendor/CWhisper"),
    .target(name: "GorrionSeguro"),
    .target(
      name: "GorrionCore", dependencies: ["FluidAudio", "CWhisper", "GorrionSeguro"],
      swiftSettings: [.unsafeFlags(["-I", vendor + "/include"])],
      linkerSettings: [
        .unsafeFlags([
          "-L", vendor + "/lib", "-lwhisper", "-lggml", "-lggml-cpu", "-lggml-metal", "-lggml-blas",
          "-lggml-base", "-lc++",
        ]), .linkedFramework("Metal"), .linkedFramework("Accelerate"), .linkedFramework("MetalKit"),
      ]),
    .executableTarget(
      name: "Gorrion", dependencies: ["GorrionCore"], resources: [.copy("Resources")]),
    .testTarget(name: "GorrionCoreTests", dependencies: ["GorrionCore"]),
    .testTarget(name: "GorrionTests", dependencies: ["Gorrion", "GorrionCore"]),
  ], swiftLanguageModes: [.v6])
