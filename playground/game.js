// A game owns its interpreter and canvas for one run. Only a snapshot of
// the current frame, console and effects is sent back to the editor.
const padNames = LANTERN_BUTTONS;
const axisNames = ["LeftX", "LeftY", "RightX", "RightY", "LeftTrigger", "RightTrigger"];
const vector2 = (x, y) => new RecordValue("lantern.Vec2", [["x", Math.fround(x)], ["y", Math.fround(y)]]);

function contactList(event) {
    let samples = event.device.contacts;
    const value = key => event.fields.get(key);
    if (!samples.length && (value("left") || value("left_pressed") || value("left_released"))) {
        samples = [{id: 0, kind: "mouse", down: value("left"), pressure: value("left") ? 0.5 : 0,
            x: value("mouse_x"), y: value("mouse_y"), dx: value("mouse_dx"), dy: value("mouse_dy"),
            pressed: value("left_pressed"), released: value("left_released")}];
    }
    const single = n => Number.isFinite(n) ? Math.fround(n) : 0;
    return samples.map(s => new RecordValue("lantern.Contact", Object.entries({
        id: BigInt(s.id), kind: s.kind ?? "touch",
        x: single(s.x), y: single(s.y), dx: single(s.dx), dy: single(s.dy),
        pressure: single(s.pressure), tilt_x: single(s.tiltX), tilt_y: single(s.tiltY),
        eraser: !!s.eraser, barrel: !!s.barrel, down: s.down ?? !s.released,
        pressed: !!s.pressed, released: !!s.released, canceled: !!s.canceled,
    })));
}

function gameBindings(vm, def) {
    def("lantern.contacts", "lantern.Input", (event, at) => {
        vm.allocate(at, 256 * (event.device.contacts.length || 1));
        return contactList(event);
    });
    def("lantern.window", "text int int", (title, width, height) =>
        new RecordValue("lantern.Window", Object.entries({
            title, width, height, scale: 1n, fps: 60n, fullscreen: false, text_input: false, preedit: false,
            capture_mouse: false, audio: false, volume: Math.fround(0.7),
            adaptive: false, borderless: false, min_width: 0n, min_height: 0n,
            drag_width: 0n, drag_height: 0n, resize_border: 0n,
        })));
    def("lantern.with_icon", "lantern.Window int int bytes", (settings, width, height, rgba) => {
        if (!width || !height || width > 1024n || height > 1024n || BigInt(rgba.length) !== width * height * 4n) {
            return err("invalid window icon");
        }
        return ok(settings);
    });
    def("lantern.control_kind", "text", name => {
        if (LANTERN_KEYS.includes(name)) return ok("key");
        if (padNames.includes(name)) return ok("pad");
        if (name === "Tap" || name === "MouseRight") return ok("pointer");
        return err("unknown Lantern control '" + name + "'");
    });
    def("lantern.first_pressed", "lantern.Input", event => {
        const name = LANTERN_KEYS.find(k => event.device.keys.pressed.has(k))
            || padNames.find(k => event.device.pad.pressed.has(k))
            || (event.fields.get("left_pressed") && "Tap")
            || (event.fields.get("right_pressed") && "MouseRight");
        return name ? some(name) : none;
    });
    for (const key of ["down", "pressed", "released"]) {
        def("lantern." + key, "lantern.Input text", (event, name) => event.device.keys[key].has(name));
        def("lantern.gamepad_" + key, "lantern.Input text", (event, name) => event.device.pad[key].has(name));
    }
    def("lantern.repeated", "lantern.Input text", (event, name) => event.device.keys.repeated.has(name));
    def("lantern.gamepad_axis", "lantern.Input text", (event, name) => event.device.axes[axisNames.indexOf(name)] || 0);
    const stick = (event, i, radius, at) => {
        const axes = event.device.axes;
        return vm.sdk.get("lantern.dead_zone")([vector2(axes[i], axes[i + 1]), radius], at);
    };
    def("lantern.left_stick", "lantern.Input f32", (event, radius, at) => stick(event, 0, radius, at));
    def("lantern.right_stick", "lantern.Input f32", (event, radius, at) => stick(event, 2, radius, at));
    def("lantern.movement", "lantern.Input", (event, at) => {
        const {keys, pad} = event.device;
        const held = (arrow, letter) => Number(keys.down.has(arrow) || keys.down.has(letter)
            || pad.down.has("Dpad" + arrow));
        const l = held("Left", "A"), r = held("Right", "D"), u = held("Up", "W"), d = held("Down", "S");
        if (l || r || u || d) return vm.sdk.get("lantern.normalize")([vector2(r - l, d - u)], at);
        return stick(event, 0, Math.fround(0.18), at);
    });

    function effect(event, action) {
        const game = vm.game;
        if (!game || event.device !== game.device) return err("Lantern input belongs to a finished frame");
        if (game.effects.length >= 64) return err("Lantern allows at most 64 effects per frame");
        if (action.kind === "play") {
            if (!game.options.audio) return err("Set window.audio = true to enable Lantern sound");
            if (game.voiceCount >= 32) return err("Lantern allows at most 32 simultaneous voices");
            game.voiceCount++;
        }
        if (action.kind === "tone" || action.kind === "noise") {
            if (!(action.seconds >= 0 && action.seconds <= 2 && action.gain >= 0 && action.gain <= 1)) {
                return err("Lantern sound expects 0 to 2 seconds and gain from 0 to 1");
            }
            if (!game.options.audio) return err("Set window.audio = true to enable Lantern sound");
        }
        game.effects.push(action);
        return ok(null);
    }
    def("lantern.tone", "lantern.Input f32 f32 f32", (event, hz, seconds, gain) => {
        if (!(hz >= 20 && hz <= 20000)) return err("Lantern tone expects a frequency from 20 to 20000 Hz");
        return effect(event, {kind: "tone", hz, seconds, gain});
    });
    def("lantern.noise", "lantern.Input f32 f32 int", (event, seconds, gain, seed) =>
        effect(event, {kind: "noise", seconds, gain, seed: Number(seed & 0xffffffffn)}));
    def("lantern.play", "lantern.Input lantern.Sound", (event, sound, at) => {
        const {gain, pan, rate, looping} = Object.fromEntries(sound.fields);
        for (const value of [gain, pan, rate]) requireType(value, "f32", at);
        requireType(looping, "bool", at);
        if (!(gain >= 0 && gain <= 1 && pan >= -1 && pan <= 1 && rate >= 0.25 && rate <= 4)) {
            return err("Lantern sound expects gain 0..1, pan -1..1 and rate 0.25..4");
        }
        const voice = {active: true, clip: sound.device.id, gain, pan, rate, looping, position: [0, 0]};
        const added = effect(event, {kind: "play", voice});
        return added.tag === "err" ? added : ok(new SdkValue("lantern.Voice", voice));
    });
    def("lantern.playing", "lantern.Voice", voice => voice.id.active);
    def("lantern.stop", "lantern.Voice", voice => { voice.id.active = false; return null; });
    def("lantern.set_text_input", "lantern.Input bool", (event, enabled) =>
        effect(event, {kind: "text", enabled}));
    def("lantern.set_text_input_area", "lantern.Input int int int int int", () => ok(false));
    def("lantern.copy_selection", "lantern.Input text", () => ok(false));
}

function transitions(previous, held, presses = [], releases = []) {
    const down = new Set(held), pressed = new Set(presses), released = new Set(releases);
    for (const key of down) if (!previous.has(key)) pressed.add(key);
    for (const key of previous) if (!down.has(key)) released.add(key);
    for (const key of pressed) if (!down.has(key)) released.add(key);
    return {down, pressed, released};
}

function controller(pad, previous) {
    const axes = axisNames.map((_, i) => {
        const value = pad?.axes?.[i];
        return Number.isFinite(value) ? Math.fround(Math.max(i < 4 ? -1 : 0, Math.min(1, value))) : 0;
    });
    const [x, y, , , left, right] = axes;
    const held = padNames.filter((_, i) => pad?.buttons?.[i]);
    if (left >= 0.5) held.push("LeftTrigger");
    if (right >= 0.5) held.push("RightTrigger");
    if (x <= -0.55) held.push("LeftStickLeft");
    if (x >= 0.55) held.push("LeftStickRight");
    if (y <= -0.55) held.push("LeftStickUp");
    if (y >= 0.55) held.push("LeftStickDown");
    return {axes, pad: transitions(previous, held, pad?.pressed, pad?.released)};
}

// A callback gets a fresh allocation budget. Charge its retained state first
// to prevent a list of old canvases or input snapshots growing without bound.
function measureState(vm, state, at) {
    const seen = new Set();
    function visit(item, depth) {
        vm.tick(at);
        if (depth > 96) throw new Diagnostic(at, "game state nesting exceeds 96");
        if (typeof item === "string") return vm.allocate(at, 2 * item.length);
        if (!item || (typeof item !== "object" && typeof item !== "function") || seen.has(item)) return;
        seen.add(item);
        vm.allocate(at, 48);
        if (typeof item === "function") visit(item.captures, depth + 1);
        else if (item instanceof CanvasFrame) vm.allocate(at, item.data.byteLength);
        else if (item instanceof Sprite) vm.allocate(at, item.rgba.byteLength);
        else if (item instanceof Uint8Array) vm.allocate(at, item.byteLength);
        else if (item instanceof PathValue) visit(item.name, depth + 1);
        else if (item instanceof OrderedSet) visit(item.items, depth + 1);
        else if (item instanceof MapView) visit(item.table, depth + 1);
        else if (item instanceof SegmentView) visit(item.args, depth + 1);
        else if (item instanceof RecordValue || item instanceof Variant) {
            if (item.device) vm.allocate(at, 1024 + 256 * (item.device.contacts?.length || 0));
            visit(item.fields, depth + 1);
            if (item.items) visit(item.items, depth + 1);
        } else if (Array.isArray(item)) {
            vm.allocate(at, item.length * 16);
            for (const value of item) visit(value, depth + 1);
        } else if (item instanceof Map || item instanceof OrderedMap) {
            vm.allocate(at, item.size * 32);
            for (const [key, value] of item) {
                visit(key, depth + 1);
                visit(value, depth + 1);
            }
        }
    }
    visit(state, 0);
}

function startGame(vm, node, read, scope) {
    const {args, at} = node;
    if (vm.depth !== 1 || vm.game) throw new Diagnostic(at, "start the window directly from main");
    const sketch = node.name === "lantern.sketch";
    if (args.length !== (sketch ? 4 : 3) || !["variable", "callback"].includes(args.at(-1).kind)) {
        throw new Diagnostic(at, sketch ? "lantern.sketch expects a title, width, height and a draw callback" :
            "lantern.run expects window settings, initial state and an update callback");
    }
    const settings = sketch ? vm.invoke("lantern.window", args.slice(0, 3).map(read), at) :
        requireType(read(args[0]), "lantern.Window", at);
    const state = sketch ? null : read(args[1]), callback = args.at(-1);
    const inline = callback.kind === "callback";
    const fn = vm.program.functions.get(callback.name);
    const tag = t => [t.name, t.args.map(tag)];
    const output = fn?.result.args[0];
    if (!inline && (!fn || fn.params.length !== (sketch ? 2 : 3) || fn.params[0].type.name !== "lantern.Frame"
        || fn.params[1].type.name !== "lantern.Input" || fn.result.name !== "result"
        || (fn.result.args[1] && fn.result.args[1].name !== "text")
        || (sketch ? output?.name !== "unit" : output?.name !== "option" || !output.args[0]
            || JSON.stringify(tag(fn.params[2].type)) !== JSON.stringify(tag(output.args[0]))))) {
        throw new Diagnostic(callback.at, "expected fn " + callback.name + (sketch ?
            "(lantern.Frame frame, lantern.Input event) -> result<unit>" :
            "(lantern.Frame frame, lantern.Input event, State state) -> result<option<State>>"));
    }
    if (!sketch && !inline) {
        const stateType = new Scope(undefined, fn.generics).resolve(fn.params[2].type);
        typeCheck(vm, state, stateType, at);
    }
    const w = Object.fromEntries(settings.fields);
    if (w.title.includes("\0")) return err("Lantern window title contains a NUL");
    if (w.scale < 1n || w.scale > 16n || w.fps < 1n || w.fps > 1000n) {
        return err("Lantern requires scale 1..=16, scaled sides up to 16384 and fps 1..=1000");
    }
    if (!(w.volume >= 0 && w.volume <= 1)) return err("Lantern volume must be between 0 and 1");
    for (const [width, height] of [[w.min_width, w.min_height], [w.drag_width, w.drag_height]]) {
        if ((!width !== !height) || width > 8192n || height > 8192n) return err("invalid window region");
    }
    if (w.resize_border > 64n || (w.resize_border && !w.drag_width)) return err("invalid window resize border");
    if (w.fullscreen || w.capture_mouse) return err("For fullscreen or captured mouse input, use the native Lantern SDK");
    const canvas = vm.invoke("lantern.frame", [w.width, w.height], at);
    if (canvas.tag === "err") return canvas;
    const apply = vm.callback(callback, sketch ? 2 : 3, scope);
    vm.game = new LanternLoop(vm, canvas.items[0], w, state, apply, at, sketch);
    if (inline) {
        // Keep the bindings. A callback may replace a captured list or record
        // between frames, so charging only its initial value misses growth.
        for (let env = scope; env; env = env.parent) {
            for (const binding of env.locals.values()) vm.game.captures.push(binding);
        }
    }
    return ok(null);
}

class LanternLoop {
    constructor(vm, screen, settings, state, callback, at, sketch) {
        this.vm = vm;
        this.screen = screen;
        this.state = state;
        this.callback = callback;
        this.captures = [];
        this.at = at;
        this.number = 0;
        this.seconds = 0;
        this.sketch = sketch;
        this.text = settings.text_input;
        this.keys = new Set();
        this.buttons = new Set();
        this.voices = [];
        this.left = false;
        this.right = false;
        this.options = {
            title: settings.title.slice(0, 100), fps: Math.min(Number(settings.fps), 60),
            audio: settings.audio, volume: settings.volume,
        };
        this.dt = 1 / Number(settings.fps);
        if (vm.replay !== undefined) {
            this.replay = replaySequence(vm.wasm, vm.replay, screen);
            this.options.replay = this.replay.length;
        }
        this.options.record = vm.record && !this.replay;
    }
    input(raw) {
        const keys = transitions(this.keys, raw.keys, raw.pressed, raw.released);
        keys.repeated = new Set(raw.repeated);
        const {pad, axes} = controller(raw.pad, this.buttons);
        this.keys = keys.down;
        this.buttons = pad.down;
        const contacts = Array.isArray(raw.contacts) ? raw.contacts.slice(0, 16) : [];
        this.device = {keys, pad, axes, contacts};
        // Use the same elapsed time in live play, recordings and compiled
        // web games. The mixer caps device catch-up separately.
        const dt = Number.isFinite(raw.dt) ? Math.max(0, Math.min(60, raw.dt)) : this.dt;
        const single = value => Number.isFinite(value) ? Math.fround(value) : 0;
        const focused = raw.focused !== false;
        const fields = {
            focused, focus_lost: !!raw.focusLost || (!focused && this.focused !== false),
            focus_gained: !!raw.focusGained || (focused && this.focused === false),
            frame: BigInt(this.number++), dt: Math.fround(dt), elapsed: Math.fround(this.seconds),
            mouse_x: single(raw.x), mouse_y: single(raw.y), mouse_dx: single(raw.dx), mouse_dy: single(raw.dy),
            wheel: single(raw.wheel), left: !!raw.left, right: !!raw.right, clicked: !!raw.clicked,
            click_x: single(raw.clickedAt?.[0] ?? raw.x), click_y: single(raw.clickedAt?.[1] ?? raw.y),
            left_pressed: !!raw.leftPressed || (!!raw.left && !this.left),
            left_released: !!raw.leftReleased || (!raw.left && this.left),
            right_pressed: !!raw.rightPressed || (!!raw.right && !this.right),
            right_released: !!raw.rightReleased || (!raw.right && this.right),
            gamepad: !!raw.pad, audio: this.options.audio, fullscreen: false, captured: false,
            maximized: false, minimized: false, resized: this.number === 1,
            preedit_enabled: false, preedit: "", preedit_anchor: 0n, preedit_caret: 0n, preedit_changed: false,
            text: this.replay ? raw.text || "" :
                this.text && typeof raw.text === "string" ?
                    (raw.text.length <= 1024 ? raw.text : [...raw.text.slice(0, 2048)].slice(0, 1024).join("")) : "",
        };
        this.seconds += fields.dt;
        this.focused = focused;
        this.left = fields.left;
        this.right = fields.right;
        return new RecordValue("lantern.Input", Object.entries(fields), this.device);
    }

    step(input = {}) {
        const vm = this.vm, at = this.at;
        vm.budget = WORK_LIMIT;
        vm.space = SPACE_LIMIT;
        measureState(vm, [this.state, this.screen, ...this.captures.map(binding => binding.value)], at);
        this.effects = [];
        this.voiceCount = this.voices.length;
        const event = this.input(this.replay ? this.replay.read() : input);
        const recorded = this.options.record ? recordedInput(event) : undefined;
        const escape = this.sketch && this.device.keys.pressed.has("Escape");
        const result = escape ? ok(null) : this.sketch ? this.callback(this.screen, event) :
            this.callback(this.screen, event, this.state);
        requireType(result, "result", at);
        const failure = result.tag === "err";
        if (failure) requireType(result.items[0], "text", at);
        else if (this.sketch) requireType(result.items[0], "unit", at);
        else {
            const next = requireType(result.items[0], "option", at);
            if (next.tag === "some") requireType(next.items[0], kind(this.state), at);
        }
        const done = failure || escape || (!this.sketch && result.items[0].tag === "none")
            || this.number === this.replay?.length;
        if (failure) {
            vm.write("Error: " + result.items[0] + "\n", at, true);
            this.effects = [];
        }
        if (!done && !this.sketch) this.state = result.items[0].items[0];
        const hadVoices = this.voices.length > 0;
        const bursts = [];
        for (const action of this.effects) {
            if (action.kind === "text") this.text = action.enabled;
            if (action.kind === "play") this.voices.push(action.voice);
            if (action.kind === "tone" || action.kind === "noise") {
                bursts.push([action.hz || 0, action.seconds, action.gain, action.seed || 0]);
            }
        }
        if (!failure && this.options.audio) {
            this.effects = this.effects.filter(action => action.kind === "text");
            const stereo = vm.mixAudio(this.voices, bursts, hadVoices,
                                       event.fields.get("dt"), this.options.volume, at);
            if (stereo) this.effects.push(stereo);
            this.voices = this.voices.filter(voice => voice.active);
        }
        this.device = null;
        const frame = this.screen.export();
        return {
            game: done ? undefined : {...this.options, number: this.number - 1, text: this.text},
            recorded, effects: this.effects, status: failure ? 1 : 0, stdout: vm.stdout, stderr: vm.stderr,
            frame: {...frame, data: frame.data.slice()},
        };
    }
}
