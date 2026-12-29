# Compare sequences and text and apply patches

Import `use std diff;` to compare lists or texts, write and apply a unified diff, mark changed words or merge two edits of a common base. `edits` finds a shortest edit script with Myers' linear-space algorithm, so the result keeps as many items as possible. The [module is written in RustV](../../core/diff/diff.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly.

## Compare two lists

`edits` describes how to turn one list into another as a list of `diff.Edit` records. Each record covers a range of the old list and a range of the new list, and the ranges follow one another without gaps. Items can be any type that supports equality.

```rustv
use std diff;

fn main() {
    let old = ["apple", "banana", "cherry", "date"];
    let new = ["apple", "cherry", "date", "elderberry"];
    let changes = diff.edits(old, new);
    for edit in changes {
        print(f"{edit.tag} old {edit.old_start}..{edit.old_end} new {edit.new_start}..{edit.new_end}");
    }
    print(f"{diff.deleted(changes)} deleted, {diff.inserted(changes)} inserted");
    print(f"removed banana: {changes[1] == diff.Edit("delete", 1, 2, 1, 1)}");
    print(text_join(diff.lcs(old, new), " "));
}
```

```text
equal old 0..1 new 0..1
delete old 1..2 new 1..1
equal old 2..4 new 1..3
insert old 4..4 new 3..4
1 deleted, 1 inserted
removed banana: true
apple cherry date
```

### `diff.Edit`

Describe one step of an edit script with a `text tag` and the half-open ranges `old_start..old_end` and `new_start..new_end`. The tag is `equal` for matching items, `delete` for items only in the old list, `insert` for items only in the new list and `replace` when a range of old items gives way to a range of new ones.

### `diff.edits`

Return the steps that turn the old list into the new one. Consecutive changes merge into one `delete`, `insert` or `replace` step. The number of deleted and inserted items is the smallest possible. Time grows with the total length times the number of changes, and memory with the total length.

### `diff.lcs`

Return a longest common subsequence: the items both lists share, in order. Several subsequences may have the same length, and the result is the one kept by `edits`.

### `diff.deleted`

Count the old items removed by `delete` and `replace` steps.

### `diff.inserted`

Count the new items added by `insert` and `replace` steps.

## Compare lines of text

`lines` compares two texts line by line. Each line keeps its line feed, so a last line without one differs from the same line with one, as in GNU diff. The ranges index the lists that `split` returns.

```rustv
use std diff;

fn main() {
    let old = "red\ngreen\nblue\n";
    let new = "red\nyellow\nblue";
    print(f"{list_len(diff.split(old))} and {list_len(diff.split(new))} lines");
    for edit in diff.lines(old, new) {
        print(f"{edit.tag} {edit.old_start}..{edit.old_end} -> {edit.new_start}..{edit.new_end}");
    }
}
```

```text
3 and 3 lines
equal 0..1 -> 0..1
replace 1..3 -> 1..3
```

### `diff.split`

Split text after each line feed and keep the line feed. A carriage return stays part of its line. Text that ends with a line feed has no empty last line, and empty text has no lines.

### `diff.lines`

Return the edit script between the lines of two texts. Lines are compared as whole strings.

## Write a unified diff

`unified` prints the changes between two texts in the format that `diff -u`, `git diff` and `patch` use. Each hunk shows up to `context` unchanged lines around the changes, and changes closer together than twice the context share a hunk. Use `group` to split an edit script into the same hunks for your own display.

```rustv
use std diff;
use std text;

fn main() {
    let old = "one\ntwo\nthree\nfour\n";
    let new = "one\n2\nthree\nfour\nfive\n";
    print(text.trim_end(diff.unified(old, new, "a/list.txt", "b/list.txt", 1)));
    print(f"{list_len(diff.group(diff.lines(old, new), 0))} hunks without context");
}
```

```text
--- a/list.txt
+++ b/list.txt
@@ -1,4 +1,5 @@
 one
-two
+2
 three
 four
+five
2 hunks without context
```

### `diff.unified`

Return a unified diff with `---` and `+++` header lines naming the two texts, followed by one `@@` hunk per group. A hunk range shows the first line number and the line count, omitting a count of one. A last line without a line feed is followed by `\ No newline at end of file`. Return empty text when the texts are equal.

### `diff.group`

Split an edit script into hunks. Each hunk starts and ends with at most `context` unchanged items, and a run of more than twice the context unchanged items ends a hunk. Return no hunks when nothing changed.

## Apply a patch

`apply` reads a unified diff for one file and applies it to the old text. Every context and removed line must match exactly, but a hunk may sit at a different line than its header states, as when lines were added above it.

```rustv
use std diff;
use std text;

fn main() -> result<unit> {
    let old = "one\ntwo\nthree\n";
    let patch = "--- a\n+++ b\n@@ -1,3 +1,3 @@\n one\n-two\n+2\n three\n";
    print(text.trim_end(diff.apply(old, patch)?));
    print(text.trim_end(diff.apply("zero\n" + old, patch)?));
    let edited = "one\nTWO\nthree\n";
    print(f"{is_err(diff.apply(edited, patch))}");
    ok(())
}
```

```text
one
2
three
zero
one
2
three
true
```

### `diff.apply`

Apply each hunk in order and return the new text. Lines before the first hunk, such as `---` and `+++` headers, are ignored, and an empty line inside a hunk counts as an empty context line. Each hunk goes to the matching position nearest its stated line that does not overlap an earlier hunk. Return an error when the patch has no hunks, a hunk header is malformed, a hunk is shorter or longer than its header states, a hunk matches nowhere, or the patch changes a second file.

## Mark changed words

`words` compares two texts word by word and marks removed words with `[-…-]` and added words with `{+…+}`, like `git diff --word-diff=plain`.

```rustv
use std diff;

fn main() {
    print(diff.words("the quick brown fox", "the slow brown dog"));
    print(diff.words("naïve café", "naïve cafés"));
}
```

```text
the [-quick-]{+slow+} brown [-fox-]{+dog+}
naïve [-café-]{+cafés+}
```

### `diff.words`

Split both texts into runs of ASCII whitespace and runs of other characters, compare the runs and return the new text with removed and added runs marked. Unchanged runs appear once without marks.

## Merge two edited copies

`merge` combines two edits of the same text, as `diff3 -m` and `git merge-file` do. A change made on only one side is taken. A change made identically on both sides is taken once. When the sides change the same lines differently, or change neighboring lines, the result marks a conflict with `<<<<<<<`, `=======` and `>>>>>>>` lines and `conflicts` counts it.

```rustv
use std diff;

fn main() {
    let base = "name: lamp\ncolor: red\nwatts: 40\n";
    let ours = "name: desk lamp\ncolor: red\nwatts: 40\n";
    let theirs = "name: lamp\ncolor: red\nwatts: 60\n";
    let clean = diff.merge(base, ours, theirs);
    let expected = diff.Merge("name: desk lamp\ncolor: red\nwatts: 60\n", 0);
    print(f"clean merge as expected: {clean == expected}");
    print(clean.merged);
    let fight = diff.merge_labeled(base, "name: lamp\ncolor: blue\nwatts: 40\n",
        "name: lamp\ncolor: green\nwatts: 40\n", "kitchen", "original", "office", true);
    print(f"{fight.conflicts} conflict");
    print("| " + text_join(diff.split(fight.merged), "| "));
}
```

```text
clean merge as expected: true
name: desk lamp
color: red
watts: 60

1 conflict
| name: lamp
| <<<<<<< kitchen
| color: blue
| ||||||| original
| color: red
| =======
| color: green
| >>>>>>> office
| watts: 40

```

### `diff.Merge`

The merged text and the number of conflicts marked in it: `text merged` · `int conflicts`.

### `diff.merge`

`merge(text base, text ours, text theirs) -> diff.Merge` merges lines and labels conflicts `ours` and `theirs` without the base lines. This follows `diff3 -m -E -L ours -L base -L theirs OURS BASE THEIRS`. Repeated lines can align differently, changing the conflict boundaries.

### `diff.merge_labeled`

`merge_labeled(text base, text ours, text theirs, text ours_name, text base_name, text theirs_name, bool show_base) -> diff.Merge` puts the names after the conflict markers, omitting an empty name. With `show_base`, each conflict also lists the base lines after a `|||||||` marker, like `git merge-file --diff3`; the output matches `diff3 -m` except that identical changes are merged rather than bracketed. A conflicting line without a final newline gets one so that the next marker starts its own line, as in `git merge-file`.

## Merge lists

`three_way` describes a three-way merge of any lists as chunks. `resolve` returns the merged list and chooses how to settle conflicts: `"none"` fails with the number of conflicts, `"ours"` or `"theirs"` takes one side, and `"union"` keeps ours followed by theirs.

```rustv
use std diff;

fn main() -> result<unit> {
    let base = ["milk", "eggs", "bread"];
    let ours = ["milk", "eggs", "butter", "bread"];
    let theirs = ["oat milk", "eggs", "bread", "jam"];
    let chunks = diff.three_way(base, ours, theirs);
    for chunk in chunks {
        print(f"{chunk.tag} base {chunk.base_start}..{chunk.base_end}");
    }
    let added = diff.Chunk("ours", 2, 2, 2, 3, 2, 2);
    print(f"inserted butter: {chunks[2] == added}, conflicts: {diff.conflicts(chunks)}");
    print(text_join(diff.resolve(base, ours, theirs, "none")?, ", "));
    let other = ["milk", "eggs", "rolls"];
    if let err(problem) = diff.resolve(base, ours, other, "none") { print(problem); }
    print(text_join(diff.resolve(base, ours, other, "union")?, ", "));
    ok(())
}
```

```text
theirs base 0..1
equal base 1..2
ours base 2..2
equal base 2..3
theirs base 3..3
inserted butter: true, conflicts: 0
oat milk, eggs, butter, bread, jam
1 conflict
milk, eggs, butter, bread, rolls
```

### `diff.Chunk`

One step of a three-way merge: `text tag` · `int base_start` · `int base_end` · `int ours_start` · `int ours_end` · `int theirs_start` · `int theirs_end`. The ranges cover all three lists in order without gaps. The tag is `"equal"` when no side changed the range, `"ours"` or `"theirs"` when only that side changed it, `"both"` when both sides made the same change and `"conflict"` otherwise.

### `diff.three_way`

`three_way<T:eq>(list<T> base, list<T> ours, list<T> theirs) -> list<diff.Chunk>` compares each side with the base using `edits`. Changes that overlap or touch in the base form one chunk, so changes to neighboring items conflict, as in GNU diff3.

### `diff.conflicts`

`conflicts(list<diff.Chunk> chunks) -> int` counts the conflict chunks.

### `diff.resolve`

`resolve<T:eq>(list<T> base, list<T> ours, list<T> theirs, text favor) -> result<list<T>>` merges the lists. `favor` must be `"none"`, `"ours"`, `"theirs"` or `"union"`. With `"none"` a conflict returns an error such as `1 conflict`.
