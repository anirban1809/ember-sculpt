#!/bin/bash
# Builds Ember Model on a Mac.
#
#   ./build.sh          builds the web app and the Mac app
#   ./build.sh web      builds only the web app
#   ./build.sh mac      builds only the Mac app
#   ./build.sh test     runs the engine's tests
#   ./build.sh serve    builds the web app and starts it on this computer
set -euo pipefail

project_folder="$(cd "$(dirname "$0")" && pwd)"
engine_folder="$project_folder/engine"
web_output="$project_folder/build/web"
mac_output="$project_folder/build/Ember Model.app"
web_target="wasm32-unknown-unknown"

stop_with() {
  echo "Error: $1" >&2
  exit 1
}

check_rust() {
  if ! command -v cargo > /dev/null; then
    stop_with "Rust is not installed. Get it from https://rustup.rs and open a new terminal."
  fi
}

build_web() {
  check_rust
  if ! rustup target list --installed | grep -q "$web_target"; then
    stop_with "Rust can't build for the web yet. Run: rustup target add $web_target"
  fi
  echo "Building the web app..."
  cargo build --release --lib --target "$web_target" --manifest-path "$engine_folder/Cargo.toml"

  rm -rf "$web_output"
  mkdir -p "$web_output"
  cp -R "$project_folder/web/" "$web_output/"
  cp "$project_folder/sample/drake-head.ember" "$web_output/"
  cp "$project_folder/shared/shortcuts.json" "$web_output/"
  cp "$engine_folder/target/$web_target/release/ember_engine.wasm" "$web_output/"
  echo "Built $web_output"
}

build_mac() {
  check_rust
  if ! command -v swift > /dev/null; then
    stop_with "Swift is not installed. Install Xcode from the App Store and open it once."
  fi
  echo "Building the Mac app..."
  # Without this, Rust and Swift would build for different macOS versions.
  export MACOSX_DEPLOYMENT_TARGET="14.0"
  cargo build --release --lib --manifest-path "$engine_folder/Cargo.toml"
  local swift_output
  swift_output="$(swift build --configuration release --package-path "$project_folder/mac" --show-bin-path)"
  # Swift doesn't notice when only the Rust engine changed. Removing the old
  # program makes it put the two together again.
  rm -f "$swift_output/EmberModel"
  swift build --configuration release --package-path "$project_folder/mac"

  # A Mac app is a folder with a fixed layout, so put the pieces in place.
  rm -rf "$mac_output"
  mkdir -p "$mac_output/Contents/MacOS" "$mac_output/Contents/Resources/brushes"
  cp "$swift_output/EmberModel" "$mac_output/Contents/MacOS/EmberModel"
  cp "$project_folder/mac/Info.plist" "$mac_output/Contents/Info.plist"
  cp "$project_folder/sample/drake-head.ember" "$mac_output/Contents/Resources/"
  cp "$project_folder/shared/shortcuts.json" "$mac_output/Contents/Resources/"
  cp "$project_folder/web/brushes/"*.webp "$mac_output/Contents/Resources/brushes/"
  # Signed only for this computer, which macOS needs before it will run the app.
  codesign --force --sign - "$mac_output"
  echo "Built $mac_output"
}

case "${1:-all}" in
  all)
    build_web
    build_mac
    ;;
  web) build_web ;;
  mac) build_mac ;;
  test)
    check_rust
    cargo test --release --manifest-path "$engine_folder/Cargo.toml"
    ;;
  serve)
    build_web
    cargo run --release --example serve_web --manifest-path "$engine_folder/Cargo.toml"
    ;;
  *) stop_with "\"$1\" is not an option. Use web, mac, test or serve." ;;
esac
