// The small ball in the corner of the main view. It shows which way the scene's
// axes point. Drag it to orbit, or click an axis to look straight along it.

const SVG = "http://www.w3.org/2000/svg";
const SIZE = 92;
const MIDDLE = SIZE / 2;
// How far the ends of the axes are from the middle.
const REACH = 33;
const END_RADIUS = 8;
// The ends without a letter are smaller, until the pointer is on them.
const PLAIN_END_RADIUS = 4.5;
// Moving less than this still counts as a click.
const LONGEST_CLICK = 3;
// An axis this close to pointing at the viewer is already being looked along.
const STRAIGHT_ON = 0.999;

const AXIS_NAMES = ["x", "y", "z"];
// `axis` is 0 for X, 1 for Y and 2 for Z. `view` is what clicking it shows.
const ENDS = [
  { label: "X", axis: 0, direction: 1, view: "right" },
  { label: "Y", axis: 1, direction: 1, view: "back" },
  { label: "Z", axis: 2, direction: 1, view: "top" },
  { label: "-X", axis: 0, direction: -1, view: "left" },
  { label: "-Y", axis: 1, direction: -1, view: "front" },
  { label: "-Z", axis: 2, direction: -1, view: "bottom" },
];

function makeShape(kind, values) {
  const shape = document.createElementNS(SVG, kind);
  for (const [name, value] of Object.entries(values)) {
    shape.setAttribute(name, value);
  }
  return shape;
}

export class NavigationBall {
  // `orbit` is given the pointer's movement. `look` is given a view's name.
  constructor(container, orbit, look) {
    this.orbit = orbit;
    this.look = look;
    this.hovered = null;
    this.drag = null;
    this.places = [];

    this.picture = makeShape("svg", { width: SIZE, height: SIZE, viewBox: `0 0 ${SIZE} ${SIZE}` });
    this.picture.append(makeShape("circle", { class: "ball-back", cx: MIDDLE, cy: MIDDLE, r: MIDDLE - 1 }));
    container.append(this.picture);
    this.shapes = ENDS.map((end) => this.makeEnd(end));
    this.connectPointer();
  }

  makeEnd(end) {
    const isPositive = end.direction === 1;
    // The style sheet has the colours, because they differ between the themes.
    const holder = makeShape("g", { class: `ball-end is-${AXIS_NAMES[end.axis]}` });
    holder.classList.toggle("is-negative", !isPositive);
    const line = makeShape("line", { x1: MIDDLE, y1: MIDDLE });
    if (isPositive) {
      holder.append(line);
    }
    const circle = makeShape("circle", { r: isPositive ? END_RADIUS : PLAIN_END_RADIUS });
    const text = makeShape("text", { class: isPositive ? "ball-letter" : "ball-letter is-negative" });
    text.textContent = end.label;
    holder.append(circle, text);
    this.picture.append(holder);
    return { holder, line, circle, text };
  }

  // `axes` holds how far right, up and toward the viewer each axis points.
  update(axes) {
    this.places = ENDS.map((end, index) => {
      const [right, up, nearness] = axes[end.axis].map((amount) => amount * end.direction);
      return { index: index, x: MIDDLE + right * REACH, y: MIDDLE - up * REACH, nearness: nearness };
    });
    // Far ends first, so that near ones cover them.
    this.places.sort((first, second) => first.nearness - second.nearness);
    for (const place of this.places) {
      const { holder, line, circle, text } = this.shapes[place.index];
      const isHovered = this.hovered === place.index;
      line.setAttribute("x2", place.x);
      line.setAttribute("y2", place.y);
      circle.setAttribute("cx", place.x);
      circle.setAttribute("cy", place.y);
      text.setAttribute("x", place.x);
      text.setAttribute("y", place.y);
      holder.setAttribute("opacity", 0.8 + 0.2 * place.nearness);
      this.markHovered(place.index, isHovered);
      this.picture.append(holder);
    }
  }

  // The nearest end under the pointer, or null.
  findEnd(event) {
    const box = this.picture.getBoundingClientRect();
    const x = event.clientX - box.left;
    const y = event.clientY - box.top;
    for (const place of this.places.slice().reverse()) {
      if (Math.hypot(place.x - x, place.y - y) <= END_RADIUS + 1) {
        return place;
      }
    }
    return null;
  }

  showHovered(place) {
    this.hovered = place === null ? null : place.index;
    for (let index = 0; index < this.shapes.length; index += 1) {
      this.markHovered(index, index === this.hovered);
    }
  }

  markHovered(index, isHovered) {
    const { holder, circle } = this.shapes[index];
    const isBig = isHovered || ENDS[index].direction === 1;
    circle.setAttribute("r", isBig ? END_RADIUS : PLAIN_END_RADIUS);
    holder.classList.toggle("is-hovered", isHovered);
  }

  connectPointer() {
    this.picture.addEventListener("pointerdown", (event) => {
      this.picture.setPointerCapture(event.pointerId);
      this.drag = { x: event.clientX, y: event.clientY, isClick: true, end: this.findEnd(event) };
    });
    this.picture.addEventListener("pointermove", (event) => {
      if (this.drag === null) {
        this.showHovered(this.findEnd(event));
        return;
      }
      const across = event.clientX - this.drag.x;
      const down = event.clientY - this.drag.y;
      if (this.drag.isClick && Math.hypot(across, down) < LONGEST_CLICK) {
        return;
      }
      this.drag.isClick = false;
      this.drag.x = event.clientX;
      this.drag.y = event.clientY;
      this.orbit(across, down);
    });
    this.picture.addEventListener("pointerup", () => {
      const drag = this.drag;
      this.drag = null;
      if (drag === null || !drag.isClick || drag.end === null) {
        return;
      }
      const isAlreadyThere = drag.end.nearness > STRAIGHT_ON;
      this.look(isAlreadyThere ? "opposite" : ENDS[drag.end.index].view);
    });
    this.picture.addEventListener("pointercancel", () => {
      this.drag = null;
    });
    this.picture.addEventListener("pointerleave", () => this.showHovered(null));
  }
}
