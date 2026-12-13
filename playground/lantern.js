// Portable teaching surface. No proprietary engine sources or windowing code
// enter the public documentation bundle. Render row-major RGBA in the worker.
function mixChannel(a, b, t) {
    return Math.trunc(Math.fround(a + Math.fround((b - a) * t)));
}

const lowByteFirst = new Uint8Array(new Uint32Array([1]).buffer)[0] === 1;

class CanvasFrame {
    constructor(width, height) {
        this.width = width;
        this.height = height;
        this.data = new Uint8ClampedArray(width * height * 4);
        this.words = new Uint32Array(this.data.buffer);
    }
    position(x, y) { return (y * this.width + x) * 4; }
    export() { return {width: this.width, height: this.height, data: this.data}; }
    paint(x, y, rgb, alpha = 255) {
        if (x < 0 || x >= this.width || y < 0 || y >= this.height || alpha === 0) return;
        const pos = this.position(x, y), pixels = this.data;
        const prior = pixels[pos + 3];
        if (alpha === 255 || !prior) {
            pixels[pos] = rgb >>> 16;
            pixels[pos + 1] = (rgb >>> 8) & 255;
            pixels[pos + 2] = rgb & 255;
            pixels[pos + 3] = alpha;
            return;
        }
        const amount = Math.fround(alpha / 255);
        const weight = prior * (255 - alpha);
        const opacity = alpha * 255 + weight;
        for (let c = 0; c < 3; c++) {
            const channel = (rgb >> (16 - c * 8)) & 255;
            pixels[pos + c] = prior === 255 ? mixChannel(pixels[pos + c], channel, amount)
                : Math.round((channel * alpha * 255 + pixels[pos + c] * weight) / opacity);
        }
        pixels[pos + 3] = Math.round(opacity / 255);
    }
    rect(x, y, w, h, rgb, alpha = 255) {
        const left = Math.max(0, x), top = Math.max(0, y);
        const right = Math.min(this.width, x + w), bottom = Math.min(this.height, y + h);
        if (left >= right || top >= bottom || !alpha) return;
        if (alpha === 255 && right - left >= 8) {
            // Clears, gradients and opaque spans can write RGBA in one pass.
            const word = lowByteFirst
                ? 0xff000000 | ((rgb & 255) << 16) | (rgb & 0xff00) | (rgb >>> 16)
                : (rgb << 8) | 255;
            if (right - left === this.width) {
                this.words.fill(word, top * this.width, bottom * this.width);
            } else {
                for (let j = top; j < bottom; j++) {
                    this.words.fill(word, j * this.width + left, j * this.width + right);
                }
            }
            return;
        }
        for (let j = top; j < bottom; j++) {
            for (let i = left; i < right; i++) this.paint(i, j, rgb, alpha);
        }
    }
}

// Coverage at the four quarter-pixel sample positions. Moving one pixel
// adds a constant to each edge equation. Within this size bound each
// product is exactly representable by the engine's f32 calculation.
function fillSmallTriangle(frame, ink, x0, y0, x1, y1, ax, ay, bx, by, cx, cy, sign) {
    const ux = (ay - by) * sign, uy = (bx - ax) * sign;
    const vx = (by - cy) * sign, vy = (cx - bx) * sign;
    const wx = (cy - ay) * sign, wy = (ax - cx) * sign;
    let rowA = ux * (4 * (x0 - ax) + 1) + uy * (4 * (y0 - ay) + 1);
    let rowB = vx * (4 * (x0 - bx) + 1) + vy * (4 * (y0 - by) + 1);
    let rowC = wx * (4 * (x0 - cx) + 1) + wy * (4 * (y0 - cy) + 1);
    for (let y = y0; y < y1; y++, rowA += 4 * uy, rowB += 4 * vy, rowC += 4 * wy) {
        let a = rowA, b = rowB, c = rowC;
        for (let x = x0; x < x1; x++, a += 4 * ux, b += 4 * vx, c += 4 * wx) {
            // Each signed sum fits in 32 bits. A sample is covered if none
            // of the three edge values has its sign bit set.
            const xA = a + 2 * ux, xB = b + 2 * vx, xC = c + 2 * wx;
            const hits = Number((a | b | c) >= 0) + Number((xA | xB | xC) >= 0)
                + Number(((a + 2 * uy) | (b + 2 * vy) | (c + 2 * wy)) >= 0)
                + Number(((xA + 2 * uy) | (xB + 2 * vy) | (xC + 2 * wy)) >= 0);
            if (hits) frame.paint(x, y, ink, (hits * 255) >> 2);
        }
    }
}

function lanternBindings(vm, def) {
    const round = n => Math.sign(n) * Math.round(Math.abs(n));
    const coord = (...values) => values.every(n => Math.abs(n) <= 16384);
    const component = value => value > 255n ? 255n : value;
    const vector = (x, y) => new RecordValue("lantern.Vec2", [["x", Math.fround(x)], ["y", Math.fround(y)]]);
    const x = v => v.fields.get("x"), y = v => v.fields.get("y");
    const dot = (a, b) => Math.fround(Math.fround(x(a) * x(b)) + Math.fround(y(a) * y(b)));
    def("lantern.Vec2", "f32 f32", vector, ["x", "y"]);
    def("lantern.add", "lantern.Vec2 lantern.Vec2", (a, b) => vector(x(a) + x(b), y(a) + y(b)));
    def("lantern.sub", "lantern.Vec2 lantern.Vec2", (a, b) => vector(x(a) - x(b), y(a) - y(b)));
    def("lantern.scale", "lantern.Vec2 f32", (a, n) => vector(x(a) * n, y(a) * n));
    def("lantern.dot", "lantern.Vec2 lantern.Vec2", dot);
    def("lantern.length", "lantern.Vec2", a => Math.fround(Math.sqrt(dot(a, a))));
    const f = Math.fround;
    const length2 = a => f(Math.sqrt(dot(a, a)));
    const difference = (a, b) => vector(x(a) - x(b), y(a) - y(b));
    const scaled = (a, factor) => vector(x(a) * factor, y(a) * factor);
    const lerp = (a, b, t) => {
        const delta = scaled(difference(b, a), t);
        return vector(x(a) + x(delta), y(a) + y(delta));
    };
    def("lantern.normalize", "lantern.Vec2", v => length2(v) <= f(0.000001)
        ? vector(0, 0) : scaled(v, f(1 / length2(v))));
    def("lantern.distance", "lantern.Vec2 lantern.Vec2", (a, b) => length2(difference(a, b)));
    def("lantern.lerp", "lantern.Vec2 lantern.Vec2 f32", lerp);
    def("lantern.move_toward", "lantern.Vec2 lantern.Vec2 f32", (a, b, step) => {
        if (step <= 0) return a;
        const remaining = length2(difference(a, b));
        return remaining <= step ? b : lerp(a, b, f(step / remaining));
    });
    def("lantern.limit_length", "lantern.Vec2 f32", (v, maximum) => {
        if (maximum <= 0) return vector(0, 0);
        const n = length2(v);
        return n <= maximum ? v : scaled(v, f(maximum / n));
    });
    def("lantern.dead_zone", "lantern.Vec2 f32", (v, radius) => {
        const inner = Number.isNaN(radius) ? f(0.18) : Math.max(0, Math.min(radius, f(0.95)));
        const limited = vector(Math.max(-1, Math.min(1, x(v))), Math.max(-1, Math.min(1, y(v))));
        const n = length2(limited);
        if (n <= inner || n <= f(0.00000011920929)) return vector(0, 0);
        const strength = f(f(Math.min(n, 1) - inner) / f(1 - inner));
        return vector(f(x(limited) / n) * strength, f(y(limited) / n) * strength);
    });
    def("lantern.circles_touch", "lantern.Vec2 f32 lantern.Vec2 f32", (a, ra, b, rb) => {
        const delta = difference(a, b), radii = f(ra + rb);
        return ra >= 0 && rb >= 0 && dot(delta, delta) <= f(radii * radii);
    });
    const z = v => v.fields.get("z");
    const point = (a, b, c) => new RecordValue("lantern.Vec3", [["x", f(a)], ["y", f(b)], ["z", f(c)]]);
    const add = (a, b) => point(x(a) + x(b), y(a) + y(b), z(a) + z(b));
    const sub = (a, b) => point(x(a) - x(b), y(a) - y(b), z(a) - z(b));
    const scale = (a, b) => point(x(a) * b, y(a) * b, z(a) * b);
    const dot3 = (a, b) => f(dot(a, b) + f(z(a) * z(b)));
    const length = a => f(Math.sqrt(dot3(a, a)));
    def("lantern.vec2_dot", "f32 f32 f32 f32", (a, b, c, d) => f(f(a * c) + f(b * d)));
    def("lantern.Vec3", "f32 f32 f32", point, ["x", "y", "z"]);
    def("lantern.add3", "lantern.Vec3 lantern.Vec3", add);
    def("lantern.sub3", "lantern.Vec3 lantern.Vec3", sub);
    def("lantern.scale3", "lantern.Vec3 f32", scale);
    def("lantern.dot3", "lantern.Vec3 lantern.Vec3", dot3);
    def("lantern.cross", "lantern.Vec3 lantern.Vec3", (a, b) => point(
        f(y(a) * z(b)) - f(z(a) * y(b)), f(z(a) * x(b)) - f(x(a) * z(b)), f(x(a) * y(b)) - f(y(a) * x(b))));
    def("lantern.length3", "lantern.Vec3", length);
    def("lantern.normalize3", "lantern.Vec3", a => length(a) <= f(0.000001)
        ? point(0, 0, 0) : scale(a, f(1 / length(a))));
    def("lantern.distance3", "lantern.Vec3 lantern.Vec3", (a, b) => length(sub(a, b)));
    def("lantern.lerp3", "lantern.Vec3 lantern.Vec3 f32", (a, b, t) => add(a, scale(sub(b, a), t)));
    const plane = (normal, d) => new RecordValue("lantern.Plane", [["normal", normal], ["d", f(d)]]);
    def("lantern.Plane", "lantern.Vec3 f32", plane, ["normal", "d"]);
    def("lantern.plane_new", "f32 f32 f32 f32", (a, b, c, d) => {
        const normal = point(a, b, c), n = length(normal);
        return n > f(0.0001) ? plane(point(a / n, b / n, c / n), d / n) : plane(normal, d);
    });
    def("lantern.plane_distance", "lantern.Plane lantern.Vec3",
        (p, v) => f(dot3(p.fields.get("normal"), v) + p.fields.get("d")));
    def("lantern.rgb", "int int int", (r, g, b) => component(r) * 65536n + component(g) * 256n + component(b));
    const rgb = n => Number(n & 0xffffffn);
    def("lantern.frame", "int int", (w, h, at) => {
        if (!w || !h || w > 1024n || h > 1024n || w * h > 524288n) return err("playground canvas limit is 1024 per side and 524288 pixels");
        vm.allocate(at, Number(w * h) * 4);
        const frame = new CanvasFrame(Number(w), Number(h));
        vm.frame ??= frame;
        return ok(frame);
    });
    def("lantern.width", "lantern.Frame", f => BigInt(f.width));
    def("lantern.height", "lantern.Frame", f => BigInt(f.height));
    def("lantern.clear", "lantern.Frame int", (f, color, at) => {
        vm.tick(at, Math.ceil(f.width * f.height / 32));
        f.rect(0, 0, f.width, f.height, rgb(color));
        return null;
    });
    def("lantern.transparent", "lantern.Frame", (f, at) => {
        vm.tick(at, Math.ceil(f.width * f.height / 32));
        f.data.fill(0);
        return null;
    });
    def("lantern.fade", "lantern.Frame int f32", (f, color, amount, at) => {
        if (!(amount >= 0 && amount <= 1)) return err("invalid fade amount");
        vm.tick(at, Math.ceil(f.width * f.height / 8));
        const ink = rgb(color), pixels = f.data;
        for (let i = 0; i < pixels.length; i += 4) {
            pixels[i] = mixChannel(pixels[i], ink >>> 16, amount);
            pixels[i + 1] = mixChannel(pixels[i + 1], (ink >> 8) & 255, amount);
            pixels[i + 2] = mixChannel(pixels[i + 2], ink & 255, amount);
            pixels[i + 3] = 255;
        }
        return ok(null);
    });
    def("lantern.pixel", "lantern.Frame int int", (f, col, row) => {
        if (col >= f.width || row >= f.height) return none;
        const offset = f.position(Number(col), Number(row));
        return some(BigInt(new DataView(f.data.buffer).getUint32(offset)));
    });
    def("lantern.set", "lantern.Frame f32 f32 int", (f, col, row, color) => {
        if (!coord(col, row)) return err("invalid pixel coordinate");
        f.paint(round(col), round(row), rgb(color));
        return ok(null);
    });
    function box(left, top, w, h, at, draw) {
        if (!coord(left, top) || !w || !h || w > 8192n || h > 8192n || w * h > 16777216n) {
            return err("invalid rectangle");
        }
        vm.tick(at, Math.ceil(Number(w * h) / 32));
        draw(round(left), round(top), Number(w), Number(h));
        return ok(null);
    }
    function rectangle(frame, left, top, w, h, color, alpha, at) {
        if (alpha > 255n) return err("Lantern alpha exceeds 255");
        return box(left, top, w, h, at, (a, b, width, height) =>
            frame.rect(a, b, width, height, rgb(color), Number(alpha)));
    }
    def("lantern.outline", "lantern.Frame f32 f32 int int int", (frame, l, t, w, h, color, at) =>
        box(l, t, w, h, at, (a, b, width, height) => {
            const ink = rgb(color);
            frame.rect(a, b, width, 1, ink);
            frame.rect(a, b + height - 1, width, 1, ink);
            frame.rect(a, b, 1, height, ink);
            frame.rect(a + width - 1, b, 1, height, ink);
        }));
    def("lantern.gradient", "lantern.Frame f32 f32 int int int int", (frame, l, t, w, h, top, bottom, at) =>
        box(l, t, w, h, at, (a, b, width, height) => {
            const start = rgb(top), end = rgb(bottom);
            vm.tick(at, height);
            for (let row = Math.max(0, -b); row < Math.min(frame.height - b, height); row++) {
                const amount = f(row / Math.max(1, height - 1));
                const channel = shift => mixChannel((start >> shift) & 255, (end >> shift) & 255, amount);
                frame.rect(a, b + row, width, 1, (channel(16) << 16) | (channel(8) << 8) | channel(0));
            }
        }));
    // Horizontal spans use the intersection of the corner disk with the
    // scanline through each pixel center.
    function inset(radius, height, row) {
        const depth = Math.min(row, height - 1 - row);
        if (depth >= radius) return 0;
        const y = radius - depth - 0.5;
        return Math.ceil(f(radius - f(Math.sqrt(f(radius * radius - f(y * y))))));
    }
    function panel(frame, l, t, w, h, radius, color, alpha, at) {
        if (alpha > 255n) return err("Lantern alpha exceeds 255");
        return box(l, t, w, h, at, (a, b, width, height) => {
            const ink = rgb(color), r = Math.min(Number(radius), Math.floor(Math.min(width, height) / 2));
            vm.tick(at, r * 2);
            frame.rect(a, b + r, width, height - 2 * r, ink, Number(alpha));
            for (let row = 0; row < r; row++) {
                const offset = inset(r, height, row);
                const span = width - offset * 2;
                frame.rect(a + offset, b + row, span, 1, ink, Number(alpha));
                frame.rect(a + offset, b + height - row - 1, span, 1, ink, Number(alpha));
            }
        });
    }
    def("lantern.rounded_rect", "lantern.Frame f32 f32 int int int int", (frame, l, t, w, h, radius, color, at) =>
        panel(frame, l, t, w, h, radius, color, 255n, at));
    def("lantern.blend_rounded_rect", "lantern.Frame f32 f32 int int int int int", panel);
    def("lantern.rounded_outline", "lantern.Frame f32 f32 int int int int", (frame, l, t, w, h, radius, color, at) =>
        box(l, t, w, h, at, (a, b, width, height) => {
            const r = Math.min(Number(radius), Math.floor(Math.min(width, height) / 2));
            const ink = rgb(color), x = a + width - 1, y = b + height - 1;
            vm.tick(at, 8 * r);
            for (const row of [b, y]) frame.rect(a + r, row, width - 2 * r, 1, ink);
            for (const col of [a, x]) frame.rect(col, b + r, 1, height - 2 * r, ink);
            for (let step = 0; step <= r; step++) {
                const side = Math.round(f(Math.sqrt(f(r * r - step * step))));
                for (const [u, v] of [[r - step, r - side], [r - side, r - step]]) {
                    frame.paint(a + u, b + v, ink); frame.paint(x - u, b + v, ink);
                    frame.paint(a + u, y - v, ink); frame.paint(x - u, y - v, ink);
                }
            }
        }));
    def("lantern.rounded_shadow", "lantern.Frame f32 f32 int int int int int int",
        (frame, l, t, w, h, radius, spread, color, alpha, at) => {
            if (spread > 16n || alpha > 255n) return err("invalid shadow spread or opacity");
            return box(l, t, w, h, at, (x, y, width, height) => {
                const r = Math.min(Number(radius), Math.floor(Math.min(width, height) / 2));
                const size = Number(spread), ink = rgb(color);
                for (let s = size; s > 0; s--) {
                    const strength = f(1 - (s - 1) / size);
                    const opacity = Math.round(f(f(Number(alpha) * strength) * strength));
                    const bh = height + s * 2, top = y - s + 1;
                    vm.tick(at, Math.min(frame.height, bh) * Math.ceil(s / 4));
                    for (let j = Math.max(top, 0); j < Math.min(top + bh, frame.height); j++) {
                        const outer = inset(r + s, bh, j - top) - s;
                        const left = x + outer, right = x + width - outer;
                        if (j < y || j >= y + height) {
                            frame.rect(left, j, right - left, 1, ink, opacity);
                        } else {
                            const inner = inset(r, height, j - y);
                            const end = Math.max(left, x + width - inner);
                            frame.rect(left, j, Math.min(right, x + inner) - left, 1, ink, opacity);
                            frame.rect(end, j, right - end, 1, ink, opacity);
                        }
                    }
                }
            });
        });
    def("lantern.triangle", "lantern.Frame lantern.Vec2 lantern.Vec2 lantern.Vec2 int", (frame, a, b, c, color, at) => {
        const points = [a, b, c].map(v => [round(x(v)), round(y(v))]);
        if (![a, b, c].every(v => coord(x(v), y(v)))) return err("invalid triangle coordinate");
        const [ax, ay] = points[0], [bx, by] = points[1], [cx, cy] = points[2];
        const orientation = Math.sign(f((bx - ax) * (cy - ay)) - f((by - ay) * (cx - ax)));
        const minX = Math.min(ax, bx, cx), maxX = Math.max(ax, bx, cx);
        const minY = Math.min(ay, by, cy), maxY = Math.max(ay, by, cy);
        if ((maxX - minX) * (maxY - minY) > 16777216) return err("Lantern triangle bounds exceed 16 megapixels");
        if (!orientation) return ok(null);
        const x0 = Math.max(0, minX), x1 = Math.min(frame.width, maxX);
        const y0 = Math.max(0, minY), y1 = Math.min(frame.height, maxY);
        if (x0 >= x1 || y0 >= y1) return ok(null);
        vm.tick(at, Math.ceil((x1 - x0) * (y1 - y0) / 2));
        const ink = rgb(color);
        if ((maxX - minX) * (maxY - minY) <= 4194304) {
            fillSmallTriangle(frame, ink, x0, y0, x1, y1, ax, ay, bx, by, cx, cy, orientation);
            return ok(null);
        }
        const edge = (u, v, p, q, x, y) => (f((p - u) * (y - v)) - f((q - v) * (x - u))) * orientation >= 0;
        const inside = (x, y) => Number(edge(ax, ay, bx, by, x, y) && edge(bx, by, cx, cy, x, y)
            && edge(cx, cy, ax, ay, x, y));
        for (let j = y0; j < y1; j++) {
            for (let i = x0; i < x1; i++) {
                const hits = inside(i + 0.25, j + 0.25) + inside(i + 0.75, j + 0.25)
                    + inside(i + 0.25, j + 0.75) + inside(i + 0.75, j + 0.75);
                if (hits) frame.paint(i, j, ink, Math.floor(hits * 255 / 4));
            }
        }
        return ok(null);
    });
    def("lantern.rect", "lantern.Frame f32 f32 int int int",
        (f, left, top, w, h, color, at) => rectangle(f, left, top, w, h, color, 255n, at));
    def("lantern.blend_rect", "lantern.Frame f32 f32 int int int int", rectangle);
    def("lantern.line", "lantern.Frame f32 f32 f32 f32 int", (f, a, b, c, d, color, at) => {
        if (!coord(a, b, c, d)) return err("invalid line coordinate");
        const x0 = round(a), y0 = round(b), dx = round(c) - x0, dy = round(d) - y0;
        const steps = Math.max(Math.abs(dx), Math.abs(dy), 1), ink = rgb(color);
        vm.tick(at, steps);
        for (let i = 0; i <= steps; i++) f.paint(x0 + round(i * dx / steps), y0 + round(i * dy / steps), ink);
        return ok(null);
    });
    def("lantern.line_thick", "lantern.Frame f32 f32 f32 f32 f32 int", (frame, a, b, c, d, width, color, at) => {
        if (!coord(a, b, c, d) || !(width >= 0 && width <= 4096)) return err("invalid stroke");
        if (!width) return ok(null);
        const fx = Math.fround, x = round(a), y = round(b), endX = round(c), endY = round(d);
        const dx = endX - x, dy = endY - y, norm = fx(fx(dx * dx) + fx(dy * dy));
        const ink = rgb(color), half = fx(width / 2), extent = Math.ceil(half) + 1;
        const left = Math.max(0, Math.min(x, endX) - extent), top = Math.max(0, Math.min(y, endY) - extent);
        const right = Math.min(frame.width, Math.max(x, endX) + extent + 1);
        const bottom = Math.min(frame.height, Math.max(y, endY) + extent + 1);
        if (left >= right || top >= bottom || half === 0) return ok(null);
        vm.tick(at, Math.ceil((right - left) * (bottom - top) / 4));
        for (let j = top; j < bottom; j++) {
            for (let i = left; i < right; i++) {
                const dot = fx(fx((i + 0.5 - x) * dx) + fx((j + 0.5 - y) * dy));
                const t = norm ? Math.min(1, Math.max(0, fx(dot / norm))) : 0;
                const sx = fx(i + 0.5 - fx(x + fx(dx * t)));
                const sy = fx(j + 0.5 - fx(y + fx(dy * t)));
                const distance = fx(Math.sqrt(fx(fx(sx * sx) + fx(sy * sy))));
                const coverage = Math.min(1, Math.max(0, fx(fx(half + 0.5) - distance)));
                frame.paint(i, j, ink, Math.round(fx(255 * coverage)));
            }
        }
        return ok(null);
    });
    def("lantern.circle", "lantern.Frame f32 f32 f32 int", (f, cx, cy, r, color, at) => {
        if (!coord(cx, cy) || !(r >= 0 && r <= 4096)) return err("invalid circle");
        if (r === 0) return ok(null);
        const ink = rgb(color), single = Math.fround;
        const radius = Math.ceil(r) + 1, centerX = round(cx), centerY = round(cy);
        vm.tick(at, Math.ceil(radius * radius / 4));
        for (let j = Math.max(0, centerY - radius); j < Math.min(f.height, centerY + radius); j++) {
            for (let i = Math.max(0, centerX - radius); i < Math.min(f.width, centerX + radius); i++) {
                const dx = i + 0.5 - centerX, dy = j + 0.5 - centerY;
                const distance = single(Math.sqrt(single(single(dx * dx) + single(dy * dy))));
                const coverage = Math.min(1, Math.max(0, single(single(r + 0.5) - distance)));
                f.paint(i, j, ink, Math.round(single(255 * coverage)));
            }
        }
        return ok(null);
    });
}
