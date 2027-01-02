# Builds Ember Model on Windows.
#
#   .\build.ps1          builds the web app and the engine
#   .\build.ps1 web      builds only the web app
#   .\build.ps1 engine   builds only the engine, as a Windows library (DLL)
#   .\build.ps1 test     runs the engine's tests
#   .\build.ps1 serve    builds the web app and starts it on this computer
#
# The Mac app is not built here. It uses SwiftUI, which only exists on Apple
# computers. On Windows, use the web app. It has the same tools.
#
# If Windows refuses to run this file, start it like this:
#   powershell -ExecutionPolicy Bypass -File .\build.ps1
param(
    [ValidateSet("all", "web", "engine", "test", "serve")]
    [string]$Task = "all"
)

$ErrorActionPreference = "Stop"

$ProjectFolder = $PSScriptRoot
$EngineFolder = Join-Path $ProjectFolder "engine"
$EngineSettings = Join-Path $EngineFolder "Cargo.toml"
$OutputFolder = Join-Path $ProjectFolder "build"
$WebOutput = Join-Path $OutputFolder "web"
$WindowsOutput = Join-Path $OutputFolder "windows"
$WebTarget = "wasm32-unknown-unknown"
# The baozi crate asks for Rust 1.97, but it also builds and passes the tests with
# 1.94. This flag can go once everyone has 1.97 or newer.
$AnyRust = "--ignore-rust-version"

function Stop-With([string]$Message) {
    Write-Host "Error: $Message" -ForegroundColor Red
    exit 1
}

# PowerShell carries on after a failed program, so each one must be checked.
function Assert-Worked([string]$Step) {
    if ($LASTEXITCODE -ne 0) {
        Stop-With "$Step failed. The messages above say why."
    }
}

function Assert-Rust {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Stop-With "Rust is not installed. Get it from https://rustup.rs and open a new PowerShell window."
    }
}

function Assert-WebTarget {
    if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
        Stop-With "rustup is missing. Install Rust from https://rustup.rs so it can build for the web."
    }
    $InstalledTargets = rustup target list --installed
    if ($InstalledTargets -notcontains $WebTarget) {
        Stop-With "Rust can't build for the web yet. Run: rustup target add $WebTarget"
    }
}

# Windows programs need Microsoft's C++ tools for the last step of a build.
# The web app doesn't, so this is only checked for the other tasks.
function Assert-CppTools {
    $RustDetails = (rustc -vV) -join " "
    if ($RustDetails -notlike "*windows-msvc*") {
        # This Rust brings its own tools.
        return
    }
    $Finder = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    $ToolsFolder = $null
    if (Test-Path $Finder) {
        $ToolsFolder = & $Finder -latest -products * -property installationPath -requiresAny `
            -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 Microsoft.VisualStudio.Component.VC.Tools.ARM64
    }
    if (-not $ToolsFolder) {
        Stop-With "The Visual Studio C++ Build Tools are missing. The README says how to install them."
    }
}

# Assimp, which reads the less common 3D formats, is built with CMake.
function Assert-CMake {
    if (-not (Get-Command cmake -ErrorAction SilentlyContinue)) {
        Stop-With "CMake is not installed. Run: winget install Kitware.CMake, then open a new PowerShell window."
    }
}

function Build-Web {
    Assert-Rust
    Assert-WebTarget
    Write-Host "Building the web app..."
    cargo build --profile web --lib $AnyRust --target $WebTarget --manifest-path $EngineSettings
    Assert-Worked "Building the engine for the web"

    if (Test-Path $WebOutput) {
        Remove-Item $WebOutput -Recurse -Force
    }
    New-Item $WebOutput -ItemType Directory -Force | Out-Null
    Copy-Item (Join-Path $ProjectFolder "web\*") $WebOutput -Recurse
    Copy-Item (Join-Path $ProjectFolder "sample\drake-head.ember") $WebOutput
    Copy-Item (Join-Path $ProjectFolder "shared\shortcuts.json") $WebOutput
    Copy-Item (Join-Path $EngineFolder "target\$WebTarget\web\ember_engine.wasm") $WebOutput
    Write-Host "Built $WebOutput"
}

function Build-Engine {
    Assert-Rust
    Assert-CppTools
    Assert-CMake
    Write-Host "Building the engine for Windows..."
    cargo build --release --lib $AnyRust --manifest-path $EngineSettings
    Assert-Worked "Building the engine for Windows"

    New-Item $WindowsOutput -ItemType Directory -Force | Out-Null
    Copy-Item (Join-Path $EngineFolder "target\release\ember_engine.dll") $WindowsOutput
    Write-Host "Built $WindowsOutput"
}

function Test-Engine {
    Assert-Rust
    Assert-CppTools
    Assert-CMake
    cargo test --release $AnyRust --manifest-path $EngineSettings
    Assert-Worked "Testing the engine"
}

function Start-WebApp {
    Assert-Rust
    Assert-CppTools
    Assert-CMake
    Build-Web
    cargo run --release --example serve_web $AnyRust --manifest-path $EngineSettings
    Assert-Worked "Starting the web app"
}

switch ($Task) {
    "all" {
        Build-Web
        Build-Engine
    }
    "web" { Build-Web }
    "engine" { Build-Engine }
    "test" { Test-Engine }
    "serve" { Start-WebApp }
}
