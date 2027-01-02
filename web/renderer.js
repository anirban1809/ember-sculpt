// Draws the model with WebGL 2, the graphics system built into browsers.
// The Mac app has its own version of this file, written for Metal.

import { LISTS, SIDES } from "./engine.js";

const NUMBERS_PER_POINT = 12;
const BYTES_PER_NUMBER = 4;

// The colours around and on the model in each theme. The Mac app has the same
// ones in SceneColors.swift. Colours with a fourth number are see-through.
const SCENE_COLORS = {
  dark: {
    // The main view is brightest behind the model and darkest in its corners.
    backgroundBright: [0.435, 0.455, 0.486],
    backgroundMiddle: [0.282, 0.298, 0.325],
    backgroundDark: [0.184, 0.196, 0.216],
    // The side views sit in the right panel, so they have the panel's colour.
    sideViewBackground: [0.133, 0.141, 0.157],
    uvBackground: [0.086, 0.094, 0.106],
    // The app's blue. A selected part gets a light wash, so its own colours
    // still show.
    selectedPart: [0.30, 0.62, 1.00, 0.25],
    selectedFaces: [0.30, 0.62, 1.00, 0.55],
    selectedIsland: [0.30, 0.62, 1.00, 0.45],
    wireShading: [0.75, 0.80, 0.86, 0.7],
    uvSeams: [0.88, 0.93, 0.98, 0.9],
  },
  light: {
    backgroundBright: [0.965, 0.970, 0.978],
    backgroundMiddle: [0.885, 0.895, 0.910],
    backgroundDark: [0.800, 0.815, 0.838],
    sideViewBackground: [0.925, 0.933, 0.945],
    uvBackground: [0.980, 0.984, 0.990],
    selectedPart: [0.10, 0.42, 0.90, 0.30],
    selectedFaces: [0.10, 0.42, 0.90, 0.55],
    selectedIsland: [0.10, 0.42, 0.90, 0.50],
    wireShading: [0.20, 0.24, 0.30, 0.7],
    uvSeams: [0.12, 0.15, 0.20, 0.9],
  },
};

export const SHADING = { wire: 0, solid: 1, clay: 2, lit: 3 };

const SURFACE_POINT_PROGRAM = `#version 300 es
layout(location = 0) in vec3 position;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec2 uv;
layout(location = 3) in vec3 color;
layout(location = 4) in float shine;
uniform mat4 viewMatrix;
out vec3 scenePosition;
out vec3 sceneNormal;
out vec2 flatPosition;
out vec3 surfaceColor;
out float surfaceShine;
void main() {
  scenePosition = position;
  sceneNormal = normal;
  flatPosition = uv;
  surfaceColor = color;
  surfaceShine = shine;
  gl_Position = viewMatrix * vec4(position, 1.0);
}`;

const SURFACE_COLOR_PROGRAM = `#version 300 es
precision highp float;
in vec3 scenePosition;
in vec3 sceneNormal;
in vec2 flatPosition;
in vec3 surfaceColor;
in float surfaceShine;
uniform vec3 eye;
uniform int shading;
uniform bool showsChecker;
uniform bool isFlat;
out vec4 finalColor;

// A pretend studio: bright softbox above, dim floor below.
vec3 studioLight(vec3 direction) {
  float sky = smoothstep(-0.15, 0.95, direction.z);
  float softbox = smoothstep(0.55, 0.80, dot(direction, normalize(vec3(-0.55, -0.55, 0.65))));
  float strip = smoothstep(0.86, 0.95, dot(direction, normalize(vec3(0.85, -0.35, 0.25))));
  return vec3(0.05 + 0.40 * sky + 1.5 * softbox + 0.8 * strip);
}

void main() {
  vec3 color = pow(surfaceColor, vec3(2.2));
  if (showsChecker) {
    vec2 squares = floor(flatPosition * 48.0);
    float isLight = mod(squares.x + squares.y, 2.0);
    color *= mix(0.55, 1.35, isLight);
  }
  if (isFlat) {
    finalColor = vec4(pow(color, vec3(1.0 / 2.2)), 1.0);
    return;
  }

  vec3 toEye = normalize(eye - scenePosition);
  vec3 normal = normalize(sceneNormal);
  if (dot(normal, toEye) < 0.0 && !gl_FrontFacing) {
    normal = -normal;
  }
  float key = max(dot(normal, normalize(vec3(-0.45, -0.65, 0.75))), 0.0);
  float side = max(dot(normal, normalize(vec3(0.9, -0.1, 0.25))), 0.0);
  float front = max(dot(normal, toEye), 0.0);
  float sky = 0.5 + 0.5 * normal.z;
  vec3 light = vec3(0.05 + 0.13 * sky + 0.95 * key + 0.22 * side + 0.13 * front);
  vec3 result = color * light;

  if (shading == 1) {
    result = color * (0.35 + 0.65 * front);
  }
  if (shading == 3) {
    vec3 reflected = studioLight(reflect(-toEye, normal));
    float edge = pow(1.0 - front, 4.0);
    float metal = smoothstep(0.90, 0.95, surfaceShine);
    vec3 polished = color * light * (1.0 - metal * 0.75);
    polished += reflected * mix(vec3(surfaceShine * 0.10 + edge * 0.18), color * 1.7 + edge * 0.35, metal);
    result = polished;
  }
  // A little brighter and cooler, to stand out from the grey background.
  result *= vec3(1.10, 1.12, 1.15);
  // Keeps very bright places from turning into flat white.
  result = result / (1.0 + result * 0.35);
  finalColor = vec4(pow(result, vec3(1.0 / 2.2)), 1.0);
}`;

// One triangle big enough to cover the whole view, for the background.
const BACKGROUND_POINT_PROGRAM = `#version 300 es
out vec2 place;
void main() {
  vec2 corners[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
  vec2 corner = corners[gl_VertexID];
  place = corner * 0.5 + 0.5;
  gl_Position = vec4(corner, 0.0, 1.0);
}`;

// Brightest behind the model, and darker toward the edges of the view.
const BACKGROUND_COLOR_PROGRAM = `#version 300 es
precision highp float;
in vec2 place;
uniform vec3 bright;
uniform vec3 middle;
uniform vec3 dark;
out vec4 finalColor;
void main() {
  const float MIDDLE_DISTANCE = 0.52;
  float fromCenter = length((place - vec2(0.48, 0.58)) / vec2(0.70, 0.75));
  vec3 color = mix(bright, middle, clamp(fromCenter / MIDDLE_DISTANCE, 0.0, 1.0));
  color = mix(color, dark, clamp((fromCenter - MIDDLE_DISTANCE) / (1.0 - MIDDLE_DISTANCE), 0.0, 1.0));
  finalColor = vec4(color, 1.0);
}`;

const LINE_POINT_PROGRAM = `#version 300 es
layout(location = 0) in vec3 position;
layout(location = 3) in vec3 color;
// Lines and handles use this place for how see-through they are.
layout(location = 4) in float clearness;
uniform mat4 viewMatrix;
out vec3 scenePosition;
out vec3 lineColor;
out float lineClearness;
void main() {
  scenePosition = position;
  lineColor = color;
  lineClearness = clearness;
  gl_Position = viewMatrix * vec4(position, 1.0);
}`;

const LINE_COLOR_PROGRAM = `#version 300 es
precision highp float;
in vec3 scenePosition;
in vec3 lineColor;
in float lineClearness;
uniform vec4 fixedColor;
uniform bool usesFixedColor;
uniform float fadeDistance;
out vec4 finalColor;
void main() {
  if (usesFixedColor) {
    finalColor = fixedColor;
    return;
  }
  // The floor fades out with distance from the middle of the scene.
  float fade = fadeDistance > 0.0 ? 1.0 - smoothstep(0.3, 1.0, length(scenePosition.xy) / fadeDistance) : 1.0;
  finalColor = vec4(lineColor, fade * (1.0 - lineClearness));
}`;

export class Renderer {
  constructor(canvas, engine) {
    this.canvas = canvas;
    this.engine = engine;
    this.gl = canvas.getContext("webgl2", { antialias: true });
    if (this.gl === null) {
      throw new Error("This browser can't draw 3D graphics (WebGL 2). Try a recent Chrome, Edge, Firefox or Safari.");
    }
    this.surfaceProgram = this.makeProgram(SURFACE_POINT_PROGRAM, SURFACE_COLOR_PROGRAM);
    this.lineProgram = this.makeProgram(LINE_POINT_PROGRAM, LINE_COLOR_PROGRAM);
    this.backgroundProgram = this.makeProgram(BACKGROUND_POINT_PROGRAM, BACKGROUND_COLOR_PROGRAM);
    this.emptyLayout = this.gl.createVertexArray();
    // Describes what the side views showed last time.
    this.sideViewContents = "";
    this.storedItems = new Map();
    this.uvItem = this.makeStoredItem();
    this.floorItem = this.makeStoredItem();
    this.circleItem = this.makeStoredItem();
    this.gizmoItem = this.makeStoredItem();
    this.uvFrameItem = this.makeStoredItem();
  }

  makeProgram(pointSource, colorSource) {
    const gl = this.gl;
    const program = gl.createProgram();
    const stages = [[gl.VERTEX_SHADER, pointSource], [gl.FRAGMENT_SHADER, colorSource]];
    for (const [kind, source] of stages) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
        throw new Error("A drawing program is broken: " + gl.getShaderInfoLog(shader));
      }
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      throw new Error("The drawing programs don't fit together: " + gl.getProgramInfoLog(program));
    }

    const uniforms = {};
    const count = gl.getProgramParameter(program, gl.ACTIVE_UNIFORMS);
    for (let index = 0; index < count; index += 1) {
      const name = gl.getActiveUniform(program, index).name;
      uniforms[name] = gl.getUniformLocation(program, name);
    }
    return { program: program, uniforms: uniforms };
  }

  // Makes the graphics card's storage for one item.
  makeStoredItem() {
    const gl = this.gl;
    const item = {
      version: -1,
      // The engine never uses 0, so it means nothing is stored yet.
      layoutVersion: 0,
      layout: gl.createVertexArray(),
      points: gl.createBuffer(),
      pointCount: 0,
      indexBuffers: {},
      indexCounts: {},
    };
    gl.bindVertexArray(item.layout);
    gl.bindBuffer(gl.ARRAY_BUFFER, item.points);
    // Where each value sits inside the 12 numbers of a point.
    const sizes = [3, 3, 2, 3, 1];
    let start = 0;
    for (let place = 0; place < sizes.length; place += 1) {
      const bytesPerPoint = NUMBERS_PER_POINT * BYTES_PER_NUMBER;
      gl.enableVertexAttribArray(place);
      gl.vertexAttribPointer(place, sizes[place], gl.FLOAT, false, bytesPerPoint, start * BYTES_PER_NUMBER);
      start += sizes[place];
    }
    gl.bindVertexArray(null);
    for (const name of ["triangles", "lines", "highlight", "seams"]) {
      item.indexBuffers[name] = gl.createBuffer();
      item.indexCounts[name] = 0;
    }
    return item;
  }

  storePoints(item, list) {
    const gl = this.gl;
    const points = this.engine.readList(list);
    gl.bindBuffer(gl.ARRAY_BUFFER, item.points);
    gl.bufferData(gl.ARRAY_BUFFER, points, gl.DYNAMIC_DRAW);
    item.pointCount = points.length / NUMBERS_PER_POINT;
  }

  storeIndexes(item, names) {
    const gl = this.gl;
    gl.bindVertexArray(null);
    for (const name of names) {
      const indexes = this.engine.readList(LISTS[name]);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, item.indexBuffers[name]);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, indexes, gl.DYNAMIC_DRAW);
      item.indexCounts[name] = indexes.length;
    }
  }

  // Sends every changed item to the graphics card, and drops deleted ones.
  updateItems(items) {
    const idsInUse = new Set();
    for (const item of items) {
      idsInUse.add(item.id);
      let stored = this.storedItems.get(item.id);
      if (stored === undefined) {
        stored = this.makeStoredItem();
        this.storedItems.set(item.id, stored);
      }
      if (item.side === SIDES.hidden || stored.version === item.version) {
        continue;
      }
      const layoutVersion = this.engine.buildItem(item.index, stored.layoutVersion);
      this.storePoints(stored, LISTS.points);
      this.storeIndexes(stored, ["highlight"]);
      if (stored.layoutVersion !== layoutVersion) {
        this.storeIndexes(stored, ["triangles", "lines", "seams"]);
      }
      stored.version = item.version;
      stored.layoutVersion = layoutVersion;
    }

    for (const [id, stored] of this.storedItems) {
      if (!idsInUse.has(id)) {
        this.deleteStoredItem(stored);
        this.storedItems.delete(id);
      }
    }
  }

  deleteStoredItem(stored) {
    this.gl.deleteVertexArray(stored.layout);
    this.gl.deleteBuffer(stored.points);
    for (const buffer of Object.values(stored.indexBuffers)) {
      this.gl.deleteBuffer(buffer);
    }
  }

  // Draws every region. Region places are in CSS pixels from the top left.
  // `sideViews` are { view, canvas } pairs that are drawn into their own canvas.
  draw(regions, sideViews, options) {
    const gl = this.gl;
    const pixelsPerPoint = window.devicePixelRatio;
    const width = Math.round(this.canvas.clientWidth * pixelsPerPoint);
    const height = Math.round(this.canvas.clientHeight * pixelsPerPoint);
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = width;
      this.canvas.height = height;
    }

    const items = this.engine.readItems();
    this.updateItems(items);
    this.engine.buildFloor();
    this.storePoints(this.floorItem, LISTS.linePoints);
    this.engine.buildBrushCircle();
    this.storePoints(this.circleItem, LISTS.linePoints);
    this.engine.buildGizmo();
    this.storePoints(this.gizmoItem, LISTS.linePoints);

    gl.enable(gl.SCISSOR_TEST);
    gl.enable(gl.BLEND);
    // The last two keep the picture itself solid where see-through things are
    // drawn. Otherwise the page behind the canvas would shine through.
    gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    this.drawSideViews(sideViews, items, options);
    for (const region of regions) {
      const box = {
        x: Math.round(region.x * pixelsPerPoint),
        // WebGL measures from the bottom, but the page measures from the top.
        y: height - Math.round((region.y + region.height) * pixelsPerPoint),
        width: Math.round(region.width * pixelsPerPoint),
        height: Math.round(region.height * pixelsPerPoint),
      };
      if (region.kind === "uv") {
        this.drawUvRegion(box, options);
      } else {
        this.drawSceneRegion(box, region.view, items, options);
      }
    }
    gl.disable(gl.SCISSOR_TEST);
  }

  // The side views are drawn into a corner of the main canvas first, and copied
  // from there. That way they can use what is already on the graphics card.
  drawSideViews(sideViews, items, options) {
    // Turning the main view doesn't change them, so most of the time there is
    // nothing to do.
    const contents = this.describeSideViews(sideViews, items, options);
    if (contents === this.sideViewContents) {
      return;
    }
    this.sideViewContents = contents;
    for (const { view, canvas } of sideViews) {
      const width = Math.min(Math.round(canvas.clientWidth * window.devicePixelRatio), this.canvas.width);
      const height = Math.min(Math.round(canvas.clientHeight * window.devicePixelRatio), this.canvas.height);
      if (width === 0 || height === 0) {
        continue;
      }
      this.drawSceneRegion({ x: 0, y: 0, width: width, height: height }, view, items, options);
      // Changing the size also clears the old picture.
      canvas.width = width;
      canvas.height = height;
      const top = this.canvas.height - height;
      canvas.getContext("2d").drawImage(this.canvas, 0, top, width, height, 0, 0, width, height);
    }
  }

  // Text that changes whenever the side views would look different.
  describeSideViews(sideViews, items, options) {
    const sizes = sideViews.map(({ canvas }) => `${canvas.clientWidth}x${canvas.clientHeight}`);
    const versions = items.map((item) => `${item.id}:${item.version}:${item.side}:${item.isActive}`);
    return JSON.stringify([window.devicePixelRatio, sizes, versions, options]);
  }

  // Call this when the side views get new canvases, which start out empty.
  forgetSideViews() {
    this.sideViewContents = "";
  }

  drawBackground(colors) {
    const gl = this.gl;
    const uniforms = this.backgroundProgram.uniforms;
    gl.disable(gl.DEPTH_TEST);
    gl.useProgram(this.backgroundProgram.program);
    gl.uniform3fv(uniforms.bright, colors.backgroundBright);
    gl.uniform3fv(uniforms.middle, colors.backgroundMiddle);
    gl.uniform3fv(uniforms.dark, colors.backgroundDark);
    gl.bindVertexArray(this.emptyLayout);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindVertexArray(null);
  }

  startRegion(box, background) {
    const gl = this.gl;
    gl.viewport(box.x, box.y, box.width, box.height);
    gl.scissor(box.x, box.y, box.width, box.height);
    gl.clearColor(background[0], background[1], background[2], 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  }

  drawSceneRegion(box, view, items, options) {
    const gl = this.gl;
    const isMainView = view === 0;
    const colors = SCENE_COLORS[options.theme];
    this.startRegion(box, colors.sideViewBackground);
    if (isMainView) {
      this.drawBackground(colors);
    }
    const matrix = this.engine.readViewMatrix(view, box.width / box.height);
    const eye = this.engine.readViewEye(view);
    gl.enable(gl.DEPTH_TEST);

    if (isMainView) {
      // The engine fades the floor out toward its edge, point by point.
      this.drawLines(this.floorItem, matrix, {});
    }
    for (const item of items) {
      if (item.side === SIDES.hidden) {
        continue;
      }
      const stored = this.storedItems.get(item.id);
      this.limitToSide(box, isMainView ? item.side : SIDES.both, options.splitShare);
      const isOldCageInSideView = !isMainView && item.side === SIDES.left;
      if (isOldCageInSideView) {
        // Side views have no split, so they only show the new cage.
        continue;
      }
      this.drawSurface(stored, matrix, eye, {
        shading: options.shading,
        showsChecker: options.showsChecker && item.isActive,
        isDepthOnly: options.shading === SHADING.wire,
      });
      const showsWires = options.shading === SHADING.wire || (options.showsWires && item.isActive);
      if (showsWires) {
        const strength = isMainView ? 0.55 : 0.28;
        const color = options.shading === SHADING.wire ? colors.wireShading : [0.03, 0.03, 0.04, strength];
        this.drawIndexed(stored, "lines", matrix, color);
      }
      if (options.showsSeams && item.isActive) {
        this.drawIndexed(stored, "seams", matrix, [0.95, 0.36, 0.32, 1]);
      }
      if (stored.indexCounts.highlight > 0) {
        this.drawIndexed(stored, "highlight", matrix, colors.selectedFaces);
      } else if (options.selectedParts.includes(item.index)) {
        // Selected faces already show which part they belong to.
        this.drawIndexed(stored, "triangles", matrix, colors.selectedPart);
      }
    }
    this.limitToSide(box, SIDES.both, options.splitShare);
    if (isMainView) {
      this.drawLines(this.circleItem, matrix, {});
      // The gizmo stays visible, even when its middle is inside the model.
      gl.disable(gl.DEPTH_TEST);
      this.drawLines(this.gizmoItem, matrix, { isTriangles: true });
      gl.enable(gl.DEPTH_TEST);
    }
  }

  // Limits drawing to one side of the split line, for comparing old and new
  // cages. `splitShare` is how far across the line is, from 0 to 1.
  limitToSide(box, side, splitShare) {
    const leftWidth = Math.round(box.width * splitShare);
    if (side === SIDES.left) {
      this.gl.scissor(box.x, box.y, leftWidth, box.height);
    } else if (side === SIDES.right) {
      this.gl.scissor(box.x + leftWidth, box.y, box.width - leftWidth, box.height);
    } else {
      this.gl.scissor(box.x, box.y, box.width, box.height);
    }
  }

  drawUvRegion(box, options) {
    const gl = this.gl;
    const colors = SCENE_COLORS[options.theme];
    this.startRegion(box, colors.uvBackground);
    gl.disable(gl.DEPTH_TEST);
    if (this.uvItem.version !== options.changeCount) {
      this.engine.buildUv();
      this.storePoints(this.uvItem, LISTS.points);
      this.storeIndexes(this.uvItem, ["triangles", "lines", "highlight", "seams"]);
      this.uvItem.version = options.changeCount;
    }
    this.engine.buildUvFrame();
    this.storePoints(this.uvFrameItem, LISTS.linePoints);
    const matrix = this.engine.readUvMatrix();
    this.drawLines(this.uvFrameItem, matrix, {});
    this.drawSurface(this.uvItem, matrix, [0, 0, 1], {
      shading: SHADING.solid,
      showsChecker: options.showsUvChecker,
      isFlat: true,
    });
    this.drawIndexed(this.uvItem, "highlight", matrix, colors.selectedIsland);
    this.drawIndexed(this.uvItem, "lines", matrix, [0.05, 0.07, 0.10, 0.45]);
    this.drawIndexed(this.uvItem, "seams", matrix, colors.uvSeams);
  }

  drawSurface(stored, matrix, eye, options) {
    const gl = this.gl;
    const uniforms = this.surfaceProgram.uniforms;
    gl.useProgram(this.surfaceProgram.program);
    gl.uniformMatrix4fv(uniforms.viewMatrix, false, matrix);
    gl.uniform3fv(uniforms.eye, eye);
    gl.uniform1i(uniforms.shading, options.shading);
    gl.uniform1i(uniforms.showsChecker, options.showsChecker ? 1 : 0);
    gl.uniform1i(uniforms.isFlat, options.isFlat ? 1 : 0);
    // Pushes surfaces back slightly, so the lines on them stay visible.
    gl.enable(gl.POLYGON_OFFSET_FILL);
    gl.polygonOffset(1, 1);
    if (options.isDepthOnly) {
      gl.colorMask(false, false, false, false);
    }
    this.drawElements(stored, "triangles", gl.TRIANGLES);
    gl.colorMask(true, true, true, true);
    gl.disable(gl.POLYGON_OFFSET_FILL);
  }

  // Draws one of an item's index lists in a single colour.
  drawIndexed(stored, name, matrix, color) {
    const gl = this.gl;
    const uniforms = this.lineProgram.uniforms;
    gl.useProgram(this.lineProgram.program);
    gl.uniformMatrix4fv(uniforms.viewMatrix, false, matrix);
    gl.uniform1i(uniforms.usesFixedColor, 1);
    gl.uniform4fv(uniforms.fixedColor, color);
    const drawsTriangles = name === "highlight" || name === "triangles";
    // Highlights lie exactly on the surface, so equal depth must pass.
    gl.depthFunc(gl.LEQUAL);
    this.drawElements(stored, name, drawsTriangles ? gl.TRIANGLES : gl.LINES);
    gl.depthFunc(gl.LESS);
  }

  drawElements(stored, name, kind) {
    const gl = this.gl;
    if (stored.indexCounts[name] === 0) {
      return;
    }
    gl.bindVertexArray(stored.layout);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, stored.indexBuffers[name]);
    gl.drawElements(kind, stored.indexCounts[name], gl.UNSIGNED_INT, 0);
    gl.bindVertexArray(null);
  }

  // Draws lines or triangles that carry their own colours, such as the floor.
  drawLines(stored, matrix, options) {
    const gl = this.gl;
    if (stored.pointCount === 0) {
      return;
    }
    const uniforms = this.lineProgram.uniforms;
    gl.useProgram(this.lineProgram.program);
    gl.uniformMatrix4fv(uniforms.viewMatrix, false, matrix);
    gl.uniform1i(uniforms.usesFixedColor, 0);
    gl.uniform1f(uniforms.fadeDistance, options.fadeDistance === undefined ? 0 : options.fadeDistance);
    gl.bindVertexArray(stored.layout);
    gl.drawArrays(options.isTriangles ? gl.TRIANGLES : gl.LINES, 0, stored.pointCount);
    gl.bindVertexArray(null);
  }
}
