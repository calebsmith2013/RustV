// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.


        const rv_SdlPoint2 residual = { mouse->residual_scroll_x, mouse->residual_scroll_y };
        const rv_SdlPoint2 increment = { x, y };
        const rv_SdlWheel wheel = rv_sdl_wheel(residual, increment, (mouse->integer_mode_flags & 2) != 0);
        mouse->residual_scroll_x = wheel.p_residual.p_x;
        mouse->residual_scroll_y = wheel.p_residual.p_y;
        event.wheel.integer_x = (Sint32)wheel.p_steps.p_x;
        event.wheel.integer_y = (Sint32)wheel.p_steps.p_y;
        event.wheel.x = wheel.p_amount.p_x;
        event.wheel.y = wheel.p_amount.p_y;
