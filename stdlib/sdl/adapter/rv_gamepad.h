// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

#include "rustv_sdl.h"

// The RustV reader uses native-endian, signed 32-bit fields. Fail the build
// if an SDL revision, packing flag or short-enum ABI changes their layout.
SDL_COMPILE_TIME_ASSERT(rv_binding, sizeof(SDL_GamepadBinding) == 32 && sizeof(int) == 4 &&
                        sizeof(SDL_GamepadBindingType) == 4 && sizeof(SDL_GamepadAxis) == 4 &&
                        sizeof(SDL_GamepadButton) == 4);
#define RV_PAD_FIELD(id, field, pos) SDL_COMPILE_TIME_ASSERT(rv_pad_##id, offsetof(SDL_GamepadBinding, field) == pos)
RV_PAD_FIELD(kind, input_type, 0);
RV_PAD_FIELD(button, input.button, 4);
RV_PAD_FIELD(axis, input.axis.axis, 4);
RV_PAD_FIELD(hat, input.hat.hat, 4);
RV_PAD_FIELD(mask, input.hat.hat_mask, 8);
RV_PAD_FIELD(low, input.axis.axis_min, 8);
RV_PAD_FIELD(high, input.axis.axis_max, 12);
RV_PAD_FIELD(target, output_type, 16);
RV_PAD_FIELD(out_button, output.button, 20);
RV_PAD_FIELD(out_axis, output.axis.axis, 20);
RV_PAD_FIELD(first, output.axis.axis_min, 24);
RV_PAD_FIELD(last, output.axis.axis_max, 28);
#undef RV_PAD_FIELD

static RustV_View RV_PadRows(const SDL_Gamepad *gamepad)
{
    RustV_View data = { (const Uint8 *)gamepad->bindings, (size_t)gamepad->num_bindings * sizeof(*gamepad->bindings) };
    return data;
}

static void RV_PadSend(Uint64 time, SDL_Gamepad *gamepad, const SDL_GamepadBinding *row, int value)
{
    if (row->output_type == SDL_GAMEPAD_BINDTYPE_AXIS) {
        SDL_SendGamepadAxis(time, gamepad, row->output.axis.axis, (Sint16)value);
    } else {
        SDL_SendGamepadButton(time, gamepad, row->output.button, value != 0);
    }
}

static bool RV_PadSame(const SDL_GamepadBinding *a, const SDL_GamepadBinding *b)
{
    if (!b || a->output_type != b->output_type) {
        return false;
    }
    return (a->output_type == SDL_GAMEPAD_BINDTYPE_AXIS) ? a->output.axis.axis == b->output.axis.axis
                                                        : a->output.button == b->output.button;
}

static void HandleJoystickAxis(Uint64 timestamp, SDL_Gamepad *gamepad, int axis, int value)
{
    SDL_AssertJoysticksLocked();
    RustV_View rows = RV_PadRows(gamepad);
    int i = (int)rv_sdl_pad_find(rows, 0, true, SDL_GAMEPAD_BINDTYPE_AXIS, axis, value, 0);
    SDL_GamepadBinding *active = (i < gamepad->num_bindings) ? &gamepad->bindings[i] : NULL;
    SDL_GamepadBinding *previous = gamepad->last_match_axis[axis];
    if (previous && !RV_PadSame(previous, active)) {
        RV_PadSend(timestamp, gamepad, previous, 0);
    }
    if (active) {
        RV_PadSend(timestamp, gamepad, active, (int)rv_sdl_pad_sample(rows, i, value, true));
    }
    gamepad->last_match_axis[axis] = active;
}

static void HandleJoystickButton(Uint64 timestamp, SDL_Gamepad *gamepad, int button, bool down)
{
    SDL_AssertJoysticksLocked();
    RustV_View rows = RV_PadRows(gamepad);
    int i = (int)rv_sdl_pad_find(rows, 0, true, SDL_GAMEPAD_BINDTYPE_BUTTON, button, down, 0);
    if (i < gamepad->num_bindings) {
        RV_PadSend(timestamp, gamepad, &gamepad->bindings[i], (int)rv_sdl_pad_sample(rows, i, down, true));
    }
}

static void HandleJoystickHat(Uint64 timestamp, SDL_Gamepad *gamepad, int hat, Uint8 value)
{
    SDL_AssertJoysticksLocked();
    Uint8 old = gamepad->last_hat_mask[hat];
    int i = 0;
    while (i < gamepad->num_bindings) {
        RustV_View rows = RV_PadRows(gamepad);
        i = (int)rv_sdl_pad_find(rows, i, true, SDL_GAMEPAD_BINDTYPE_HAT, hat, value, old);
        if (i >= gamepad->num_bindings) {
            break;
        }
        RV_PadSend(timestamp, gamepad, &gamepad->bindings[i], (int)rv_sdl_pad_sample(rows, i, value, true));
        ++i;
    }
    gamepad->last_hat_mask[hat] = value;
}

static int RV_PadRead(SDL_Joystick *joy, const SDL_GamepadBinding *row)
{
    switch (row->input_type) {
    case SDL_GAMEPAD_BINDTYPE_AXIS:
        return SDL_GetJoystickAxis(joy, row->input.axis.axis);
    case SDL_GAMEPAD_BINDTYPE_BUTTON:
        return SDL_GetJoystickButton(joy, row->input.button);
    case SDL_GAMEPAD_BINDTYPE_HAT:
        return SDL_GetJoystickHat(joy, row->input.hat.hat);
    default:
        return 0;
    }
}

static int RV_PadPoll(SDL_Gamepad *gamepad, SDL_GamepadBindingType kind, int control, bool query)
{
    int result = 0;
    int i = 0;
    SDL_LockJoysticks();
    CHECK_GAMEPAD_MAGIC(gamepad, 0);
    RustV_View rows = RV_PadRows(gamepad);
    while (i < gamepad->num_bindings) {
        int raw, sample;
        i = (int)rv_sdl_pad_find(rows, i, false, kind, control, 0, 0);
        if (i >= gamepad->num_bindings) {
            break;
        }
        if (query) {
            result = 1;
            break;
        }
        raw = RV_PadRead(gamepad->joystick, &gamepad->bindings[i]);
        sample = (int)rv_sdl_pad_sample(rows, i, raw, false);
        if (kind == SDL_GAMEPAD_BINDTYPE_AXIS) {
            if (sample) {
                result = sample;
                break;
            }
        } else {
            result |= sample;
        }
        ++i;
    }
    SDL_UnlockJoysticks();
    return result;
}

bool SDL_GamepadHasAxis(SDL_Gamepad *gamepad, SDL_GamepadAxis axis)
{
    return RV_PadPoll(gamepad, SDL_GAMEPAD_BINDTYPE_AXIS, axis, true) != 0;
}

bool SDL_GamepadHasButton(SDL_Gamepad *gamepad, SDL_GamepadButton button)
{
    return RV_PadPoll(gamepad, SDL_GAMEPAD_BINDTYPE_BUTTON, button, true) != 0;
}

Sint16 SDL_GetGamepadAxis(SDL_Gamepad *gamepad, SDL_GamepadAxis axis)
{
    return (Sint16)RV_PadPoll(gamepad, SDL_GAMEPAD_BINDTYPE_AXIS, axis, false);
}

bool SDL_GetGamepadButton(SDL_Gamepad *gamepad, SDL_GamepadButton button)
{
    return RV_PadPoll(gamepad, SDL_GAMEPAD_BINDTYPE_BUTTON, button, false) != 0;
}

static RustV_View RV_PadText(const char *str)
{
    RustV_View name = { (const Uint8 *)str, str ? SDL_strlen(str) : 0 };
    return name;
}

// Preserve SDL_strcasecmp for non-ASCII aliases such as the Kelvin sign.
static int RV_PadName(const char *str, int group, const char *const *lookup, int count)
{
    RustV_View name = RV_PadText(str);
    int id = (int)rv_sdl_pad_name(name, group);
    if (id < 0 && str) {
        for (size_t i = 0; i < name.size; ++i) {
            if (name.data[i] >= 128) {
                if (group != 2 && (*str == '+' || *str == '-')) {
                    ++str;
                }
                for (int j = 0; j < count; ++j) {
                    if (SDL_strcasecmp(str, lookup[j]) == 0) {
                        return j;
                    }
                }
                break;
            }
        }
    }
    return id;
}

static SDL_GamepadFaceStyle SDL_GetGamepadFaceStyleFromString(const char *name)
{
    return (SDL_GamepadFaceStyle)rv_sdl_pad_face(RV_PadText(name));
}

static SDL_GamepadFaceStyle SDL_GetGamepadFaceStyleForGamepadType(SDL_GamepadType type)
{
    return (SDL_GamepadFaceStyle)rv_sdl_pad_style(type);
}

static SDL_GamepadButtonLabel SDL_GetGamepadButtonLabelForFaceStyle(SDL_GamepadFaceStyle style, SDL_GamepadButton button)
{
    return (SDL_GamepadButtonLabel)rv_sdl_pad_label(style, button);
}
