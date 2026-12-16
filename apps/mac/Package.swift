// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Elg",
    platforms: [.macOS(.v14)],
    targets: [.executableTarget(name: "Elg", path: "Sources/Elg")]
)
