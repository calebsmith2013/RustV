# A fat-LTO RustV staticlib contains one program object and a target-specific
# compiler builtins archive. Only take the former. The final C or Rust linker
# supplies its own target builtins.
execute_process(COMMAND "${AR}" t "${ARCHIVE}" OUTPUT_VARIABLE members
                COMMAND_ERROR_IS_FATAL ANY OUTPUT_STRIP_TRAILING_WHITESPACE)
string(REPLACE "\n" ";" members "${members}")
list(FILTER members INCLUDE REGEX "(^|[.])rustv_lib[-.].*\\.o$")
list(LENGTH members count)
if(NOT count EQUAL 1)
    message(FATAL_ERROR "Expected one rustv_lib object in ${ARCHIVE}, found ${count}")
endif()
execute_process(COMMAND "${AR}" p "${ARCHIVE}" "${members}"
                OUTPUT_FILE "${OBJECT}.tmp" COMMAND_ERROR_IS_FATAL ANY)
file(SIZE "${OBJECT}.tmp" size)
if(size LESS 64)
    message(FATAL_ERROR "Empty program object in ${ARCHIVE}")
endif()
file(RENAME "${OBJECT}.tmp" "${OBJECT}")
