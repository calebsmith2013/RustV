// RustV-SDL, an independent port based on SDL 3.4.14.
// Original SDL copyright (C) 1997-2026 Sam Lantinga <slouken@libsdl.org>.
// SPDX-License-Identifier: Zlib
// See ../LICENSE.txt.

SDL_BlendMode SDL_ComposeCustomBlendMode(SDL_BlendFactor src, SDL_BlendFactor dst,
                                         SDL_BlendOperation op,
                                         SDL_BlendFactor src_a, SDL_BlendFactor dst_a,
                                         SDL_BlendOperation op_a)
{
    return (SDL_BlendMode)rv_sdl_compose_blend(src, dst, op, src_a, dst_a, op_a);
}

#define RUSTV_BLEND_FIELD(name, type, shift) \
    type SDL_GetBlendMode##name(SDL_BlendMode blend) \
    { \
        return (type)rv_sdl_blend_field(blend, shift); \
    }

RUSTV_BLEND_FIELD(ColorOperation, SDL_BlendOperation, 0)
RUSTV_BLEND_FIELD(SrcColorFactor, SDL_BlendFactor, 4)
RUSTV_BLEND_FIELD(DstColorFactor, SDL_BlendFactor, 8)
RUSTV_BLEND_FIELD(AlphaOperation, SDL_BlendOperation, 16)
RUSTV_BLEND_FIELD(SrcAlphaFactor, SDL_BlendFactor, 20)
RUSTV_BLEND_FIELD(DstAlphaFactor, SDL_BlendFactor, 24)
#undef RUSTV_BLEND_FIELD
