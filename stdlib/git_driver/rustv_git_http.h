/* SPDX-License-Identifier: GPL-3.0-only
 * Private callback adapter for the pinned Git client's response reader.
 * RustV owns the wire grammar, message boundaries and persistence policy.
 */
#ifndef RUSTV_GIT_HTTP_H
#define RUSTV_GIT_HTTP_H
#include <stddef.h>
#include <stdint.h>
#include <string.h>

typedef struct {
    uint64_t event, used, name, start, size, status, keep;
} rustv_git_http_step;

rustv_git_http_step rustv_git_http(const unsigned char *, size_t,
    unsigned char *, size_t, uint32_t);

enum { GIT_HTTP_PARSER_OK, GIT_HTTP_PARSER_PAUSED, RUSTV_GIT_HTTP_ERROR };
enum { GIT_HTTP_PARSER_RESPONSE = 1 };

typedef struct git_http_parser git_http_parser;

typedef struct {
    int (*on_header_field)(git_http_parser *, const char *, size_t);
    int (*on_header_value)(git_http_parser *, const char *, size_t);
    int (*on_headers_complete)(git_http_parser *);
    int (*on_body)(git_http_parser *, const char *, size_t);
    int (*on_message_complete)(git_http_parser *);
} git_http_parser_settings;

struct git_http_parser {
    void *data;
    const git_http_parser_settings *callbacks;
    int error, status, keep;
    unsigned char state[32 + 8192];
};

static inline void git_http_parser_init(git_http_parser *p, int direction,
    const git_http_parser_settings *callbacks)
{
    memset(p, 0, sizeof(*p));
    p->callbacks = callbacks;
    if (direction != GIT_HTTP_PARSER_RESPONSE)
        p->error = RUSTV_GIT_HTTP_ERROR;
}

#define git_http_parser_status_code(p) ((p)->status)
#define git_http_parser_keep_alive(p) ((p)->keep)
#define git_http_parser_errno(p) ((p)->error)
#define git_http_parser_errmsg(p, code) "invalid Git HTTP response"
#define git_http_parser_pause(p) ((p)->error = GIT_HTTP_PARSER_PAUSED)
#define git_http_parser_resume(p) ((p)->error = GIT_HTTP_PARSER_OK)
#define git_http_parser_remain_after_pause(p) 0

/* Return the exact prefix consumed, including the final CRLF on pause.
 * A final empty step can finish a body at the end of this read. */
static inline size_t git_http_parser_execute(git_http_parser *p, const char *data, size_t len)
{
    const git_http_parser_settings *cb = p->callbacks;
    const char *line = (const char *)p->state;
    size_t at = 0;
    if (p->error) return 0;
    if (!data && len) {
        p->error = RUSTV_GIT_HTTP_ERROR;
        return 0;
    }
    for (;;) {
        const char *part = data ? data + at : NULL;
        rustv_git_http_step step = rustv_git_http((const unsigned char *)part,
            len - at, p->state, sizeof(p->state), len == 0);
        int result = 0;
        at += (size_t)step.used;
        switch (step.event) {
        case 0:
            return at;
        case 1:
            result = cb->on_header_field(p, line + 32, (size_t)step.name);
            if (!result)
                result = cb->on_header_value(p, line + step.start, (size_t)step.size);
            break;
        case 2:
            p->status = (int)step.status;
            p->keep = (int)step.keep;
            result = cb->on_headers_complete(p);
            break;
        case 3:
            result = cb->on_body(p, part + step.start, (size_t)step.size);
            break;
        case 4:
            if (cb->on_message_complete(p)) p->error = RUSTV_GIT_HTTP_ERROR;
            return at;
        default:
            p->error = RUSTV_GIT_HTTP_ERROR;
            return at;
        }
        if (p->error == GIT_HTTP_PARSER_PAUSED) return at;
        if (result) {
            p->error = RUSTV_GIT_HTTP_ERROR;
            return at;
        }
    }
}
#endif
