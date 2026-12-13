// Input files are checked by the same RustV SDK reader as native games.
// Keep the compressed rows. Expanding a hold never duplicates its text,
// wheel delta or button transitions.
function replaySequence(wasm, source, screen) {
    if (typeof source !== "string") throw new Error("Expected replay JSON.");
    const bytes = utf8.encode(source);
    if (bytes.length > 2 * 1024 * 1024) throw new Error("Replay exceeds 2 MiB.");
    const slot = wasm.sdk_request(bytes.length);
    new Uint8Array(wasm.memory.buffer, slot, bytes.length).set(bytes);
    const size = wasm.replay_decode(screen.width, screen.height);
    const result = JSON.parse(decode.decode(new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), size)));
    if (result.Err) throw new Error(result.Err);
    const [{frames}, length] = result.Ok;
    let row = 0, offset = 0;
    return {
        length,
        read() {
            const step = frames[row];
            const pad = step.pad ? {
                ...step.pad, buttons: padNames.map(name => !!step.pad.buttons?.includes(name)),
            } : undefined;
            const event = {...step, pad};
            if (offset > 0) {
                for (const key of ["dx", "dy", "text", "wheel", "clicked", "clickedAt", "pressed", "repeated", "released",
                    "focusLost", "focusGained", "leftPressed", "leftReleased", "rightPressed", "rightReleased"]) delete event[key];
                if (pad) { delete pad.pressed; delete pad.released; }
                if (event.contacts) {
                    event.contacts = event.contacts.filter(s => !s.released).map(s =>
                        ({...s, pressed: false, dx: 0, dy: 0}));
                }
            }
            offset++;
            if (offset === (step.ticks ?? 1)) { offset = 0; row++; }
            return event;
        },
    };
}

function recordedInput(event) {
    const {keys, pad, axes} = event.device;
    const input = {dt: event.fields.get("dt")};
    if (event.fields.get("focused") === false) input.focused = false;
    for (const [key, value] of event.fields) {
        if (!value) continue;
        switch (key) {
            case "mouse_x": input.x = value; break;
            case "mouse_y": input.y = value; break;
            case "mouse_dx": input.dx = value; break;
            case "mouse_dy": input.dy = value; break;
            case "left": case "right": case "wheel": case "clicked": case "text": input[key] = value; break;
            case "focus_lost": case "focus_gained":
            case "left_pressed": case "right_pressed": case "left_released": case "right_released":
                input[key.replace(/_./, pair => pair[1].toUpperCase())] = value;
                break;
        }
    }
    if (keys.down.size) input.keys = [...keys.down];
    if (keys.pressed.size) input.pressed = [...keys.pressed];
    if (keys.repeated.size) input.repeated = [...keys.repeated];
    if (input.clicked) {
        const x = event.fields.get("click_x"), y = event.fields.get("click_y");
        if (x !== (input.x || 0) || y !== (input.y || 0)) input.clickedAt = [x, y];
    }
    if (keys.released.size) input.released = [...keys.released];
    if (event.device.contacts.length) input.contacts = event.device.contacts;
    if (event.fields.get("gamepad")) {
        input.pad = {axes, buttons: [...pad.down], pressed: [...pad.pressed], released: [...pad.released]};
    }
    return input;
}
