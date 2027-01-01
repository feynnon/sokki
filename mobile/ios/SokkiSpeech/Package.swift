// swift-tools-version: 6.2
import PackageDescription

// Parakeet through Core ML, for the app and the keyboard. A package of its
// own because FluidAudio is taken without its extras: `traits: []` leaves out
// its text normaliser, a Rust library that clashes with Sokki's own Rust.
let package = Package(
    name: "SokkiSpeech",
    platforms: [.iOS(.v17)],
    products: [.library(name: "SokkiSpeech", targets: ["SokkiSpeech"])],
    dependencies: [
        .package(url: "https://github.com/FluidInference/FluidAudio", exact: "0.18.8", traits: []),
    ],
    targets: [
        .target(name: "SokkiSpeech", dependencies: [.product(name: "FluidAudio", package: "FluidAudio")]),
    ],
    swiftLanguageModes: [.v5]
)
