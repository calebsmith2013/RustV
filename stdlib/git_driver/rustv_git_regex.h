/* SPDX-License-Identifier: GPL-3.0-only */
/* Included by the private libgit2 adapter after regexp.h. */
#ifndef RUSTV_GIT_REGEX_H
#define RUSTV_GIT_REGEX_H

extern void *rustv_git_pattern(const char *, uint32_t, unsigned char *);
extern void rustv_git_pattern_dispose(void *);
extern uint32_t rustv_git_search(const void *, const char *, size_t, git_regmatch *);

int git_regexp_compile(git_regexp *r, const char *pattern, int flags)
{
    unsigned char message[256];
    *r = rustv_git_pattern(pattern, (flags & GIT_REGEXP_ICASE) != 0, message);
    if (*r)
        return 0;

    git_error_set_str(GIT_ERROR_REGEX, (const char *)message);
    return GIT_EINVALIDSPEC;
}

void git_regexp_dispose(git_regexp *r)
{
    rustv_git_pattern_dispose(*r);
    *r = NULL;
}

int git_regexp_search(const git_regexp *r, const char *input, size_t count, git_regmatch *matches)
{
    uint32_t result;
    GIT_ASSERT(r && *r && input && (!count || matches));
    GIT_ASSERT(count <= UINT32_MAX && count <= PTRDIFF_MAX / sizeof(*matches));
    result = rustv_git_search(*r, input, count, matches);
    if (result > 1) {
        git_error_set_str(GIT_ERROR_REGEX, "Git pattern match limit exceeded");
        return GIT_EINVALIDSPEC;
    }
    return result ? 0 : GIT_ENOTFOUND;
}

int git_regexp_match(const git_regexp *r, const char *input)
{
    return git_regexp_search(r, input, 0, NULL);
}
#endif
