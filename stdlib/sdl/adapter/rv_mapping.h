// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

SDL_GamepadType SDL_GetGamepadTypeFromString(const char *str)
{
    int id = RV_PadName(str, 0, map_StringForGamepadType, SDL_GAMEPAD_TYPE_COUNT);
    return id < 0 ? SDL_GAMEPAD_TYPE_UNKNOWN : (SDL_GamepadType)id;
}

SDL_GamepadAxis SDL_GetGamepadAxisFromString(const char *str)
{
    return (SDL_GamepadAxis)RV_PadName(str, 1, map_StringForGamepadAxis, SDL_GAMEPAD_AXIS_COUNT);
}

SDL_GamepadButton SDL_GetGamepadButtonFromString(const char *str)
{
    return (SDL_GamepadButton)RV_PadName(str, 2, map_StringForGamepadButton, SDL_GAMEPAD_BUTTON_COUNT);
}

static bool RV_PadAppend(SDL_Gamepad *gamepad, rv_SdlPadBinding decoded)
{
    SDL_GamepadBinding bind;
    SDL_GamepadBinding *bindings;
    SDL_zero(bind);
    if (!decoded.p_kind) {
        return false;
    }
    bind.input_type = (SDL_GamepadBindingType)decoded.p_kind;
    bind.output_type = (SDL_GamepadBindingType)decoded.p_target;
    if (bind.input_type == SDL_GAMEPAD_BINDTYPE_AXIS) {
        bind.input.axis.axis = (int)decoded.p_index;
        bind.input.axis.axis_min = (int)decoded.p_low;
        bind.input.axis.axis_max = (int)decoded.p_high;
    } else if (bind.input_type == SDL_GAMEPAD_BINDTYPE_HAT) {
        bind.input.hat.hat = (int)decoded.p_index;
        bind.input.hat.hat_mask = (int)decoded.p_low;
    } else {
        bind.input.button = (int)decoded.p_index;
    }
    if (bind.output_type == SDL_GAMEPAD_BINDTYPE_AXIS) {
        bind.output.axis.axis = (SDL_GamepadAxis)decoded.p_control;
        bind.output.axis.axis_min = (int)decoded.p_first;
        bind.output.axis.axis_max = (int)decoded.p_last;
    } else {
        bind.output.button = (SDL_GamepadButton)decoded.p_control;
    }
    for (int i = 0; i < gamepad->num_bindings; ++i) {
        if (SDL_memcmp(&gamepad->bindings[i], &bind, sizeof(bind)) == 0) {
            return true;
        }
    }
    bindings = (SDL_GamepadBinding *)SDL_realloc(gamepad->bindings, (gamepad->num_bindings + 1) * sizeof(bind));
    if (!bindings) {
        SDL_free(gamepad->bindings);
        gamepad->bindings = NULL;
        gamepad->num_bindings = 0;
        return false;
    }
    gamepad->bindings = bindings;
    bindings[gamepad->num_bindings++] = bind;
    return true;
}

static bool SDL_PrivateParseGamepadConfigString(SDL_Gamepad *gamepad, const char *mapping)
{
    Uint8 output[21], source[129];
    RustV_Buffer key = { output, sizeof(output) };
    RustV_Buffer value = { source, sizeof(source) };
    RustV_View data = RV_PadText(mapping);
    Uint64 offset = 0;
    SDL_AssertJoysticksLocked();
    bool axby = SDL_strstr(gamepad->mapping->mapping, ",hint:SDL_GAMECONTROLLER_USE_GAMECUBE_LABELS:=1") != NULL;
    bool bayx = SDL_strstr(gamepad->mapping->mapping, ",hint:SDL_GAMECONTROLLER_USE_BUTTON_LABELS:=1") != NULL;
    while (offset < data.size) {
        rv_SdlPadEntry entry = rv_sdl_pad_entry(data, offset, key, value);
        if (entry.p_issue == 1) {
            return SDL_SetError("Button name too large: %s", (const char *)output);
        }
        if (entry.p_issue == 2) {
            return SDL_SetError("Joystick button name too large: %s", (const char *)source);
        }
        if (entry.p_issue || entry.p_next <= offset) {
            return false;
        }
        offset = entry.p_next;
        const char *name = (const char *)output + (output[0] == '+' || output[0] == '-');
        SDL_GamepadAxis axis = SDL_GetGamepadAxisFromString(name);
        Sint64 button = rv_sdl_pad_remap(SDL_GetGamepadButtonFromString(name), axby, bayx);
        RV_PadAppend(gamepad, rv_sdl_pad_binding(axis, button, output[0], RV_PadText((const char *)source)));
    }
    return true;
}
