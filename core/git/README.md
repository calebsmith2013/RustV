# git

Inspect and synchronize Git repositories. Import with `use std git;`.

[API guide](../../docs/api/git.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Read the current commit | `git.open`, `git.commit`, `git.head_commit` |
| Inspect a committed file without checking it out | `git.head`, `git.blob_size`, `git.blob` |
| Bound a tree traversal | `git.limits`, `git.bounded_head` |
| Compare working files and registered worktrees | `git.worktrees`, `git.working_files`, `git.status_report` |
| Compare staged and committed text | `git.snapshot_text`, `git.version_refs` |
| Check the SDK Git engine | `git.engine_version`, `git.tracked_paths`, `git.status_v2` |
| List paths across revisions | `git.tree_paths`, `git.changed_paths`, `git.history_paths` |
| Find commits that touch a file | `git.literal_file_pattern`, `git.history_commits`, `git.path_commits` |
| Read a commit and annotate a line | `git.show_commit`, `git.show_file`, `git.blame_file` |
| Search current and historical content | `git.grep_tree`, `git.grep_worktree`, `git.pickaxe` |
| Review differences | `git.diff_paths`, `git.diff_patch`, `git.commit_files` |
| Create a checkout | `git.clone`, `git.clone_public` |
| Inspect an update before applying it | `git.update_status`, `git.fetch_update`, `git.fetch_update_at` |
| Choose between checking and updating | `git.update`, `git.fetch_update_public`, `git.update_public` |
| Use an origin-scoped HTTPS account | `git.https_credentials`, `git.clone_https`, `git.fetch_update_https` |
| Allow the SDK transport fallback | `git.clone_external`, `git.fetch_external` |
| Mirror a disposable backup | `git.mirror` |

## Source files

[`git_ancestry.rv`](git_ancestry.rv) [`git_commit.rv`](git_commit.rv) [`git_index.rv`](git_index.rv) [`git_varint.rv`](git_varint.rv) [`git_history.rv`](git_history.rv) [`git_records.rv`](git_records.rv) [`git_pack.rv`](git_pack.rv) [`git_status.rv`](git_status.rv) [`git_storage.rv`](git_storage.rv) [`git_tag.rv`](git_tag.rv) [`git_transport.rv`](git_transport.rv) [`git_tree.rv`](git_tree.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/git/git.rv) links the implementation to the native runtime.

## Tests

[`stdlib.git`](../../tests/contracts/stdlib/git.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.git --stage 2
```
