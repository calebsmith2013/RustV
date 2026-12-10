# Executed with sh -ec inside the SDK. Only the selected checkout is writable.
phase=$1
expected=$2
transport=$3
branch=$(git symbolic-ref --quiet --short HEAD) || branch=
remote=origin
if [ -n "$branch" ]; then remote=$(git config --get "branch.$branch.remote") || remote=origin; fi
address=$(git remote get-url -- "$remote")
if [ -n "$expected" ] && { [ "$remote" != origin ] || [ "$address" != "$expected" ]; }; then
    echo origin_mismatch
    exit 0
fi
case "$transport" in
    ssh) [ -n "$expected" ] && [ "$address" = "$expected" ] || exit 64 ;;
    http) case "$address" in http://*|https://*) ;; *) exit 64 ;; esac ;;
    *) exit 64 ;;
esac

if [ "$phase" = pull ]; then
    git lfs pull "$remote" >&2
    echo lfs_pulled
    exit 0
fi
for marker in MERGE_HEAD CHERRY_PICK_HEAD REVERT_HEAD BISECT_LOG rebase-apply rebase-merge sequencer; do
    if [ -e ".git/$marker" ]; then echo dirty; exit 0; fi
done
git status --porcelain=v1 -z --untracked-files=all > /tmp/worktree-status
if [ -s /tmp/worktree-status ]; then echo dirty; exit 0; fi
if [ -z "$branch" ]; then echo detached; exit 0; fi
if [ "$phase" = check ]; then echo ready; exit 0; fi
if [ "$phase" = fetch ]; then git fetch -- "$remote" >&2; fi
head=$(git rev-parse --verify HEAD) || head=unborn
upstream=$(git rev-parse --abbrev-ref --symbolic-full-name '@{upstream}') || upstream=
if [ -z "$upstream" ] && [ "$head" = unborn ]; then upstream="origin/$branch"; fi
if [ -z "$upstream" ] || ! tip=$(git rev-parse --verify "refs/remotes/$upstream^{commit}"); then
    echo "no_upstream $branch"
    exit 0
fi
pending="behind $branch $head $upstream $tip"
if [ "$phase" != fetch ] && [ "$phase" != "$pending" ]; then
    echo 'checkout changed after Git LFS fetch' >&2
    exit 1
fi
if [ "$head" != unborn ]; then
    counts=$(git rev-list --left-right --count "$head...$tip")
    set -- $counts
    if [ "$1" -gt 0 ]; then
        if [ "$2" -gt 0 ]; then echo "diverged $upstream"; else echo "ahead $upstream"; fi
        exit 0
    fi
    if [ "$2" -eq 0 ]; then echo up_to_date; exit 0; fi
fi
if [ "$phase" = fetch ]; then
    echo "$pending"
elif [ "$head" = unborn ]; then
    git checkout -B "$branch" --track "$upstream" >&2
    echo pulled
else
    git merge --ff-only --no-edit "$tip" >&2
    echo pulled
fi
