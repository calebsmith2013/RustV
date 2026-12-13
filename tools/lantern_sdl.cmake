# The SDL CMake build runs inside sdl3-sys's Cargo build script. Emit an
# explicit input dependency so only that package and its dependants rebuild
# on a port change. The Cargo profile and unrelated libraries stay reusable.
if(NOT DEFINED RUSTV_PORT_INCLUDE)
    message(FATAL_ERROR "RustV-SDL needs its pinned overlay")
endif()
include("${RUSTV_PORT_INCLUDE}")
set(rv_key "$ENV{RUSTV_SDL_INPUT}")
string(LENGTH "${rv_key}" rv_length)
if(NOT rv_key MATCHES "^[0-9a-f]+$" OR NOT rv_length EQUAL 64)
    message(FATAL_ERROR "Missing RustV-SDL build fingerprint")
endif()
execute_process(COMMAND "${CMAKE_COMMAND}" -E echo "cargo:rerun-if-env-changed=RUSTV_SDL_INPUT"
                COMMAND_ERROR_IS_FATAL ANY)

# Record the complete input digest in the actual static archive. This
# identifies adapter-only edits even if the RustV machine code is unchanged.
set(rv_stamp "${rustv_gen}/RustV_stamp.c")
set(rv_text "const char rustv_sdl_input[] = \"RustV-SDL-${rv_key}\";\n")
if(EXISTS "${rv_stamp}")
    file(READ "${rv_stamp}" rv_previous)
endif()
if(NOT rv_text STREQUAL rv_previous)
    file(WRITE "${rv_stamp}" "${rv_text}")
endif()
list(APPEND rustv_overlays "${rv_stamp}")
