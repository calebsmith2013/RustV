// SPDX-License-Identifier: GPL-3.0-only
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint64_t advance(uint64_t state) {
    const uint64_t a = state ^ ((state << 13) & UINT32_MAX);
    const uint64_t b = a ^ (a >> 17);
    return b ^ ((b << 5) & UINT32_MAX);
}

static uint64_t arithmetic(uint64_t count, uint64_t state) {
    for (uint64_t i = 0; i < count; ++i) {
        const uint64_t a = state ^ ((state << 13) & UINT32_MAX);
        const uint64_t b = a ^ (a >> 17);
        state = b ^ ((b << 5) & UINT32_MAX);
    }
    return state;
}

static uint64_t calls(uint64_t count, uint64_t state) {
    for (uint64_t i = 0; i < count; ++i) state = advance(state);
    return state;
}

static uint64_t indexed(uint64_t count, uint64_t state) {
    uint64_t *table = malloc(131072 * sizeof *table);
    if (!table) exit(1);
    for (size_t i = 0; i < 131072; ++i) {
        state = advance(state);
        table[i] = state;
    }
    uint64_t answer = 0;
    for (uint64_t i = 0; i < count; ++i) {
        state = advance(state);
        answer += table[state & 131071];
    }
    free(table);
    return answer;
}

struct entry {
    char *name;
    size_t length;
    uint64_t code;
};

static uint64_t records(uint64_t count, uint64_t state, int fields) {
    struct entry *entries = malloc(4096 * sizeof *entries);
    if (!entries) exit(1);
    for (size_t i = 0; i < 4096; ++i) {
        state = advance(state);
        char *name = malloc(21);
        if (!name) exit(1);
        int length = snprintf(name, 21, "%" PRIu64, state);
        if (length < 0 || length >= 21) exit(1);
        entries[i] = (struct entry){ name, (size_t)length, state };
    }
    uint64_t answer = 0;
    for (uint64_t i = 0; i < count; ++i) {
        state = advance(state);
        const struct entry *item = &entries[state & 4095];
        answer += item->code;
        answer += fields ? (size_t)(item->name[0] == '1') : item->length;
    }
    for (size_t i = 0; i < 4096; ++i) free(entries[i].name);
    free(entries);
    return answer;
}

int main(int argc, char **argv) {
    if (argc != 4) return 1;
    const uint64_t count = strtoull(argv[2], NULL, 10);
    const uint64_t seed = strtoull(argv[3], NULL, 10);
    uint64_t answer;
    if (!strcmp(argv[1], "arithmetic")) answer = arithmetic(count, seed);
    else if (!strcmp(argv[1], "calls")) answer = calls(count, seed);
    else if (!strcmp(argv[1], "indexed")) answer = indexed(count, seed);
    else if (!strcmp(argv[1], "records")) answer = records(count, seed, 0);
    else if (!strcmp(argv[1], "fields")) answer = records(count, seed, 1);
    else return 1;
    printf("%" PRIu64 "\n", answer);
    return 0;
}
