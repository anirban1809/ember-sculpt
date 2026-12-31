# Ember Model

A 3D modelling tool that puts mesh modelling and sculpting in one place.

This is a basic prototype. It comes as two apps that share one engine:

- **Mac app**: a native app written in SwiftUI, drawing with Metal.
- **Web app**: runs in a browser, with the engine compiled to WebAssembly.

The engine is written in Rust. It holds the model, the tools, undo, the camera
and the file format, so both apps behave the same and open the same files.

## Quick start

On a Mac, once the [prerequisites](#prerequisites) are installed:

```bash
./build.sh
open "build/Ember Model.app"
```

On Windows, in PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File .\build.ps1 serve
```

Then open http://127.0.0.1:8321 in a browser.

## Which app runs where

| | Mac | Windows |
|---|---|---|
| Web app | Yes | Yes |
| Native app | Yes | No |

SwiftUI only exists on Apple computers, so the Mac app can't be built for
Windows. The Windows script builds the web app, and the engine as a Windows
library (`ember_engine.dll`). A native Windows app would need its own interface
on top of that library.

## Prerequisites

### Mac

| What | Why | How to get it |
|---|---|---|
| macOS 14 or newer | The Mac app needs it | System Settings, Software Update |
| Xcode 15.3 or newer | Builds the Mac app | App Store. Open it once after installing |
| Rust | Builds the engine | https://rustup.rs |
| Rust's web target | Builds the web app | `rustup target add wasm32-unknown-unknown` |

For the web app alone, Apple's Command Line Tools are enough
(`xcode-select --install`), without the full Xcode.

### Windows

| What | Why | How to get it |
|---|---|---|
| Windows 10 or 11, 64-bit | | |
| PowerShell 5.1 or newer | Runs the build script | Already part of Windows |
| Visual Studio C++ Build Tools | Rust needs them to make Windows programs | See below |
| Rust | Builds the engine | https://rustup.rs |
| Rust's web target | Builds the web app | `rustup target add wasm32-unknown-unknown` |

To install them from PowerShell, run these one at a time. Open a new PowerShell
window before the last one, so it can find Rust.

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

```powershell
winget install Rustlang.Rustup
```

```powershell
rustup target add wasm32-unknown-unknown
```

If you use the Visual Studio installer instead, choose the workload called
**Desktop development with C++**.

`.\build.ps1 web` works without the C++ Build Tools. The other tasks need them.

### Both

- A browser with WebGL 2 and WebAssembly: a recent Chrome, Edge, Firefox or Safari.
- An internet connection for installing the tools. Building needs none, because
  the project uses no outside packages. Node.js is not needed.

It was built and tested with Rust 1.94.1, Swift 6.3.3 and Xcode 26.6.

## Build scripts

| Mac | Windows | What it does |
|---|---|---|
| `./build.sh` | `.\build.ps1` | Builds everything for that system |
| `./build.sh web` | `.\build.ps1 web` | Builds the web app into `build/web` |
| `./build.sh mac` | | Builds `build/Ember Model.app` |
| | `.\build.ps1 engine` | Builds `build\windows\ember_engine.dll` |
| `./build.sh test` | `.\build.ps1 test` | Runs the engine's tests |
| `./build.sh serve` | `.\build.ps1 serve` | Builds and starts the web app |

If Windows refuses to run the script, start it with
`powershell -ExecutionPolicy Bypass -File .\build.ps1`, followed by the task.

The Mac app is signed only for the computer that built it. To give it to someone
else, it needs an Apple developer signature.

To put the web app online, copy `build/web` to any web server that sends
`.wasm` files as `application/wasm`.

## What works

- **Model**: add shapes, select parts or faces, extrude, inset, delete, subdivide,
  relax, mirror, repeat around a centre, and join, cut or overlap two parts.
  Faces can be selected from the front or the back.
- **Move, rotate and scale handles**: drag an arrow, square, ring or box to change
  the part or the selected faces. They line up with the scene (Global) or with
  the part (Local). Scaling a whole part always follows the part.
- **Sculpt**: twelve brushes, with mirroring and masks.
- **Topology**: rebuild a part with even four-sided faces, and colour faces by
  density or quality. In the split view the original faces are on the left and the
  new ones, projected onto the same shape, are on the right. Drag the line between
  them to compare.
- **UV Layout**: unwrap a part, then move, turn and resize its islands.
- **Views**: a ball in the corner turns the view, and the front, right and top
  views can be hidden.
- **Keyboard shortcuts**: every one can be changed.
- **Files**: open, save, append, and import or export OBJ. Undo works everywhere.

## What doesn't work yet

- Link, Project and Defaults are in the File menu, but greyed out.
- Join, cut and overlap rebuild the result on a grid. Sharp edges come out
  slightly rounded, and the result has many faces. **Combine detail** sets how fine
  the grid is.
- The new cage is even, but its edges don't follow the shape's features.
- There are no textures, bones, animation or final rendering.
- Files are plain text and grow large with very detailed models.

## Controls

| Action | How |
|---|---|
| Orbit | Drag empty space, right drag, or drag the ball in the corner |
| Look along an axis | Click it on the ball. Click again for the opposite side |
| Pan | Shift and right drag |
| Zoom | Scroll, or pinch on a trackpad |
| Select, Move, Rotate, Scale | Q, W, E, R in Model, then drag a handle |
| Move in even steps | Hold Control while dragging a handle |
| Switch between parts and faces | C in Model |
| Add to a face selection | Shift and click |
| Carve instead of add | Hold Control while sculpting |
| Smooth | Hold Shift while sculpting |
| Brush size | `[` and `]` |
| Show everything | F |
| Hide or show the side views | V |
| Choose a workspace | 1, 2, 3, 4 |
| Next workspace | Tab, after clicking in the view |

### Changing shortcuts

Choose **Edit, Keyboard Shortcuts**. Click a shortcut and press the new keys. If
another action already uses them, you can move them over or cancel. Each app
remembers its own changes, and **Reset all** brings back the normal keys.

The list of actions and their normal keys is in `shared/shortcuts.json`. A few
keys can't be used, because macOS or the browser keeps them for itself.

### Files in the web app

The web app saves inside the browser. Use **File, Save Copy** to download a file
that the Mac app can open.

## Project layout

```text
engine/         The Rust engine. src/interface.rs lists what the apps can call.
mac/            The SwiftUI Mac app
web/            The web app: plain HTML, CSS and JavaScript
shared/         The keyboard shortcuts, used by both apps
sample/         The drake head that opens at the start
draft-screens/  The design pictures this prototype follows
build.sh        Build script for the Mac
build.ps1       Build script for Windows
```

`web/renderer.js` and `mac/Sources/EmberModel/DrawingPrograms.swift` calculate
the same light. Change them together, so the two apps keep looking alike.
