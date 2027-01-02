<p align="center">
  <img src="web/app-icon.svg" width="128" alt="The Ember Model icon">
</p>

<h1 align="center">Ember Model</h1>

<p align="center">A 3D modelling tool that puts mesh modelling and sculpting in one place.</p>

![The Model workspace, with the sample drake head and the Move handles](screenshots/model.webp)

This is a basic prototype. It comes as two apps that share one engine:

- **Mac app**: a native app written in SwiftUI, drawing with Metal.
- **Web app**: runs in a browser, with the engine compiled to WebAssembly.

The engine is written in Rust. It holds the model, the tools, undo, the camera
and the file format, so both apps behave the same and open the same files.

## Screenshots

These show the Mac app with the sample model. The web app has the same layout.

| Sculpt | Topology |
|:---:|:---:|
| ![The Sculpt workspace, with brushes on the left and their dials on the right](screenshots/sculpt.webp) | ![The Topology workspace, with the old and the new faces side by side](screenshots/topology.webp) |
| **UV Layout** | **Light theme** |
| ![The UV Layout workspace, with the head laid flat beside the model](screenshots/uv-layout.webp) | ![The Model workspace in the light theme](screenshots/light-theme.webp) |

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
| CMake | Builds Assimp, which reads many file formats | `brew install cmake` |

For the web app alone, Apple's Command Line Tools are enough
(`xcode-select --install`), without the full Xcode or CMake.

### Windows

| What | Why | How to get it |
|---|---|---|
| Windows 10 or 11, 64-bit | | |
| PowerShell 5.1 or newer | Runs the build script | Already part of Windows |
| Visual Studio C++ Build Tools | Rust needs them to make Windows programs | See below |
| Rust | Builds the engine | https://rustup.rs |
| Rust's web target | Builds the web app | `rustup target add wasm32-unknown-unknown` |
| CMake | Builds Assimp, which reads many file formats | See below |

To install them from PowerShell, run these one at a time. Open a new PowerShell
window before the last one, so it can find Rust.

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

```powershell
winget install Kitware.CMake
```

```powershell
winget install Rustlang.Rustup
```

```powershell
rustup target add wasm32-unknown-unknown
```

If you use the Visual Studio installer instead, choose the workload called
**Desktop development with C++**.

`.\build.ps1 web` works without the C++ Build Tools and CMake. The other tasks
need them.

### Both

- A browser with WebGL 2 and WebAssembly: a recent Chrome, Edge, Firefox or Safari.
- An internet connection for installing the tools, and for the first build, which
  downloads the Rust packages. Later builds need none. Node.js is not needed.

The first build takes a few minutes, because it also builds Assimp.

It was built and tested with Rust 1.94.1, Swift 6.3.3 and Xcode 26.6. The package
that reads the common formats, baozi, asks for Rust 1.97 but also works with
1.94.1, so the build scripts tell Cargo not to check the version.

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

- **Parts list**: find parts by name, show only the visible or hidden ones, and
  keep them in named groups. Select several parts to move, hide, duplicate or
  delete them together. The list stays quick with well over a thousand parts.
- **Model**: add shapes, select parts or faces, extrude, inset, delete, subdivide,
  relax, mirror, repeat around a centre, and join, cut or overlap two parts.
  Faces can be selected from the front or the back.
- **Move, rotate and scale handles**: drag an arrow, square, ring or box to change
  the selected parts or faces. They line up with the scene or with the part.
  Scaling a whole part always follows the part.
- **Sculpt**: twelve brushes, with mirroring and masks.
- **Topology**: rebuild a part with even four-sided faces, and colour faces by
  density or quality. In the split view the original faces are on the left and the
  new ones, projected onto the same shape, are on the right. Drag the line between
  them to compare.
- **UV Layout**: unwrap a part, then move, turn and resize its islands.
- **Views**: a ball in the corner turns the view. The front, right and top views
  are in the right panel and can be hidden.
- **Dark and light themes**: switch with the sun or moon button beside Export, or
  choose **View, Theme**. Match System follows the computer's own setting.
- **Bigger or smaller text and controls**: on the Mac, press Command with = or -,
  from 80% to 150%. Command with 0 goes back to normal. The 3D view stays the
  same. In the web app, the browser's own zoom does this.
- **Preferences**: choose how zooming, orbiting, shading, the grid and the handles
  work, and change any keyboard shortcut. See [Preferences](#preferences).
- **Files**: open, save and append, and [import or export](#file-formats) the files
  of other 3D tools. Undo works everywhere.

## What doesn't work yet

- Link, Project and Defaults are in the File menu, but greyed out.
- Join, cut and overlap rebuild the result on a grid. Sharp edges come out
  slightly rounded, and the result has many faces. The **Detail** dial sets how fine
  the grid is.
- The new cage is even, but its edges don't follow the shape's features.
- There are no textures, bones, animation or final rendering.
- Files are plain text and grow large with very detailed models.

## File formats

Use **File, Import** to add a model to the document, or drag its file onto the 3D
view. Its parts show up in the Parts list. You can drop several files at once.

**File, Export**, or the Export button, opens a window where you choose the format
and its options:

| Option | Formats |
|---|---|
| All, visible or active parts, and scale | All |
| Unit | OBJ, STL, PLY, 3D Studio, DirectX |
| Up axis | OBJ, STL, PLY, USD |
| Binary or text | STL, PLY, FBX |
| Shapes in the file or in a `.bin` file | glTF (`.gltf`) |
| Turn faces into triangles | OBJ, PLY, FBX, USD, Collada, X3D, DirectX |
| Normals | OBJ, FBX, glTF, USD, Collada, X3D, DirectX |
| UV layouts | All except STL, 3MF and STEP |
| Colours and shine | All except STL, PLY, DirectX and STEP |

An option is only offered where it changes the file. The window says what each
format always does, such as its unit. Both apps read the options from
`engine/src/exchange/export_options.rs`, so an option added there shows up in both.

These formats are supported:

| Format | Mac app | Web app |
|---|---|---|
| OBJ, glTF (`.glb`, `.gltf`), STL, PLY, 3MF, USD (`.usdz`, `.usdc`, `.usda`) | Import and export | Import and export |
| FBX, Collada (`.dae`) | Import and export | Import |
| 3D Studio (`.3ds`), X3D, DirectX (`.x`) | Import and export | |
| STEP (`.stp`) | Export | |
| Blender, LightWave, Modo, AutoCAD DXF, IFC, AMF, OFF, 3ds Max Text and about 20 more | Import | |

The full list is at the top of `engine/src/exchange.rs`. The web app has fewer,
because Assimp is written in C++ and can't be part of it.

Good to know:

- Shapes, part names, colours, shine and UV layouts are kept, as far as the format
  can store them. Textures, bones and animation are left out.
- glTF, STL, 3MF and STEP only hold triangles, so four-sided faces are split.
- OBJ colours are in an `.mtl` file, which must stay beside the `.obj` file. A
  `.bin` file must stay beside its `.gltf` file. The web app downloads both files.
- DirectX files come out white.
- In the web app, choose or drop an OBJ file together with its `.mtl` file, or a `.gltf`
  file together with its `.bin` file. The Mac app finds them by itself.
- Only older Blender files can be read. Files from Blender 2.6 work. Files from
  3.0 and newer were refused when tested. Export those from Blender as glTF, FBX
  or USD instead.

## Controls

| Action | How |
|---|---|
| Orbit | Drag empty space, right drag, or drag the ball in the corner |
| Look along an axis | Click it on the ball. Click again for the opposite side |
| Pan | Shift and right drag |
| Zoom | Scroll, or pinch on a trackpad. The view moves toward the pointer |
| Select, Move, Rotate, Scale | Q, W, E, R in Model, then drag a handle |
| Move in even steps | Hold Control while dragging a handle |
| Switch between parts and faces | C in Model |
| Add to the selection | Shift and click a face or a part in the view |
| Select several parts in the list | Shift and click for a range. Command (Mac) or Ctrl and click for one more |
| Group the selected parts | Command and G, or Ctrl and G |
| Rename a part or a group | Double-click it in the list |
| More actions for parts | Right-click the list |
| Make the parts list taller | Drag the handle below it. Double-click it to reset |
| Import a 3D file | Drag it from your computer onto the view |
| Turn a dial | Drag up or right for more, or click its number and type |
| Carve instead of add | Hold Control while sculpting |
| Smooth | Hold Shift while sculpting |
| Brush size | `[` and `]` |
| Show everything | F |
| Hide or show the side views | V |
| Choose a workspace | 1, 2, 3, 4 |
| Next workspace | Tab, after clicking in the view |

### Menus

File, Edit, View and the other menus are in the top row of the window. In a small
window, or with large text, they are behind one Menu button. Both apps draw their
menus and drop-down lists themselves, so they look the same.

With a menu open, the arrow keys move through it, Enter chooses, Escape closes it,
and typing a letter goes to the next row that starts with it.

On a Mac, the bar at the top of the screen has the same menus. macOS draws that bar,
and an app can't remove it or change its look.

### Preferences

Press Command (Mac) or Ctrl with the comma key, or choose **Preferences** in the
Edit menu.

| Page | What you can choose |
|---|---|
| General | Theme, text size (Mac only), what opens at the start, side views |
| Navigation | Zoom toward the pointer or the middle, scroll direction, zoom and orbit speed, smooth turns |
| 3D view | Shading in each workspace, wires in Topology, and the grid |
| Editing | The size of the even steps when you hold Control while dragging a handle |
| Keyboard | Every shortcut |

Changes count at once. **Reset this page** brings back the normal choices of the
page you are on. Each app remembers its own choices. The grid is remembered too,
also when you change it in the right panel.

**Export** saves all choices and shortcuts in one file, and **Import** brings them
back. The file also works in the other app. Choices that can't be used there are
left out, such as a shortcut that the browser keeps for itself.

### Changing shortcuts

Choose **Edit, Keyboard Shortcuts**, which opens the Keyboard page of Preferences.
Click a shortcut and press the new keys. If another action already uses them, you
can move them over or cancel.

The list of actions and their normal keys is in `shared/shortcuts.json`. A few
keys can't be used, because macOS or the browser keeps them for itself.

### Files in the web app

The web app saves inside the browser. Use **File, Save Copy** to download a file
that the Mac app can open.

## Project layout

```text
engine/         The Rust engine. src/interface.rs lists what the apps can call.
                src/exchange/ reads and writes the files of other 3D tools.
mac/            The SwiftUI Mac app
web/            The web app: plain HTML, CSS and JavaScript
shared/         The keyboard shortcuts, used by both apps
sample/         The drake head that opens at the start
draft-screens/  The design pictures this prototype follows
screenshots/    The pictures in this README
build.sh        Build script for the Mac
build.ps1       Build script for Windows
```

`web/renderer.js` and `mac/Sources/EmberModel/DrawingPrograms.swift` calculate
the same light. Change them together, so the two apps keep looking alike.

The menus are listed in `web/app.js` and `mac/Sources/EmberModel/MenuRows.swift`, and
drawn by `web/menus.js` and `mac/Sources/EmberModel/Menus.swift`.

Each theme's colours are in three places:

- The panels: `web/style.css` and `Theme` in `mac/Sources/EmberModel/Controls.swift`.
- The background and highlights of the 3D view: `web/renderer.js` and
  `mac/Sources/EmberModel/SceneColors.swift`.
- The grid, handles and brush circle: `engine/src/scene_colors.rs`, used by both apps.

In the Mac app, write every text and control size as `scaled(12)`, not `12`, so
that it follows the zoom. `mac/Sources/EmberModel/Zoom.swift` has the zoom sizes.
