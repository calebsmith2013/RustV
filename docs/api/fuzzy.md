# Measure text similarity and rank fuzzy matches

Import `use std fuzzy;` to count the edits between two strings, score similar names, suggest a correction for a typo or filter a list as someone types. Text functions compare Unicode scalar values as written, so `é` and `e` differ. The [module is written in RustV](../../core/fuzzy/fuzzy.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly.

## Count the edits between two strings

`levenshtein` counts the insertions, deletions and substitutions needed to turn one string into another. `damerau` also counts swapping two neighbours as one edit. Use `levenshtein_within` to stop early once the distance exceeds a limit.

```rustv
use std fuzzy;

fn main() {
    print(int_text(fuzzy.levenshtein("kitten", "sitting")));
    print(int_text(fuzzy.levenshtein("recieve", "receive")));
    print(int_text(fuzzy.damerau("recieve", "receive")));
    print(f"{fuzzy.levenshtein_within(\"kitten\", \"sitting\", 2) == none()}");
    print(int_text(option_unwrap_or(fuzzy.hamming("karolin", "kathrin"), 0)));
    print(int_text(fuzzy.lcs_length("ABCBDAB", "BDCABA")));
    print(int_text(fuzzy.distance(["the", "quick", "fox"], ["the", "slow", "fox"])));
}
```

```text
3
2
1
true
3
4
1
```

### `fuzzy.levenshtein`

Return the number of single-scalar insertions, deletions and substitutions that turn the first text into the second. The result is symmetric and at most the longer length.

### `fuzzy.levenshtein_within`

Return the Levenshtein distance when it is at most the limit, or `none()` otherwise. Only cells within the limit of the diagonal are computed, and the search stops once a whole row exceeds the limit, so a small limit stays fast on long text.

### `fuzzy.damerau`

Return the optimal string alignment distance. Swapping two adjacent scalars counts as one edit. No substring is edited twice, so `damerau("ca", "abc")` is `3`.

### `fuzzy.hamming`

Count the positions where two texts of the same scalar length differ. Return `none()` when the lengths differ.

### `fuzzy.lcs_length`

Return the length of the longest common subsequence. The scalars keep their order but need not be adjacent.

### `fuzzy.distance`

Return the Levenshtein distance between two lists of any type with equality, such as words or tokens.

## Score similar names

Similarity scores run from `0.0` for nothing in common to `1.0` for identical text. Jaro–Winkler favours a shared beginning, which suits names and identifiers. Soundex codes group English names that sound alike.

```rustv
use std fuzzy;
use std text;

fn main() -> result<unit> {
    print(text.fixed(fuzzy.jaro("MARTHA", "MARHTA"), 4)?);
    print(text.fixed(fuzzy.jaro_winkler("MARTHA", "MARHTA"), 4)?);
    print(text.fixed(fuzzy.similarity("kitten", "sitting"), 4)?);
    print(text.fixed(fuzzy.dice("night", "nacht"), 2)?);
    print(fuzzy.soundex("Robert") + " " + fuzzy.soundex("Rupert") + " " + fuzzy.soundex("Ashcraft"));
    ok(())
}
```

```text
0.9444
0.9611
0.5714
0.25
R163 R163 A261
```

### `fuzzy.similarity`

Return one minus the Levenshtein distance divided by the longer scalar length. Two empty texts return `1.0`.

### `fuzzy.jaro`

Return the Jaro similarity. Scalars count as matching when equal and no further apart than half the longer length minus one. Half the matches that appear in a different order count as transpositions. Two empty texts return `1.0` and one empty text returns `0.0`.

### `fuzzy.jaro_winkler`

Return the Jaro similarity raised by 0.1 for each of up to four shared leading scalars, scaled by the remaining distance to `1.0`. The adjustment applies only when the Jaro similarity exceeds 0.7.

### `fuzzy.dice`

Return the Sørensen–Dice coefficient of the adjacent scalar pairs, counting repeated pairs. Texts shorter than two scalars score `1.0` when equal and `0.0` otherwise.

### `fuzzy.soundex`

Return the four-character American Soundex code. The first ASCII letter is kept and the following consonants become digits. Vowels separate repeated digits, while `H` and `W` do not. Other characters are skipped and text without ASCII letters returns `""`.

## Suggest a correction

`suggest` keeps the candidates within a number of edits, nearest first. Equal distances keep the input order and repeated candidates appear once. `closest` returns only the first suggestion.

```rustv
use std fuzzy;

fn main() {
    let commands = ["status", "stash", "start", "stats", "push", "pull"];
    print(text_join(fuzzy.suggest("stat", commands, 1), ", "));
    print(text_join(fuzzy.suggest("stat", commands, 2), ", "));
    match fuzzy.closest("psuh", commands, 2) {
        some(name) { print(f"did you mean `{name}`?"); }
        none() { print("unknown command"); }
    }
}
```

```text
start, stats
start, stats, status, stash
did you mean `push`?
```

### `fuzzy.suggest`

Return each distinct candidate whose Levenshtein distance from the query is at most `max_distance`. Nearer candidates come first, and equal distances keep their input order.

### `fuzzy.closest`

Return the first suggestion, or `none()` if no candidate is close enough.

## Filter a list as the user types

`search` checks whether the pattern's scalars appear in order within a candidate and scores the best alignment. Matches at the start of a word, after a separator or at a camel case hump score higher, as do consecutive runs. `rank` orders a list of candidates and `highlight` marks the matched scalars.

```rustv
use std fuzzy;

fn main() {
    let files = ["src/main.rv", "docs/manual.md", "tests/main_test.rv", "make.rv", "README.md"];
    let saved = fuzzy.Match(0, 0i64, [4, 5, 6, 7]);
    print(fuzzy.highlight(files[saved.index], saved.positions, "[", "]"));
    for hit in fuzzy.rank("mrv", files) {
        print(f"{hit.score} " + fuzzy.highlight(files[hit.index], hit.positions, "[", "]"));
    }
    if let some(hit) = fuzzy.search("gfn", "getFileName") {
        print(fuzzy.highlight("getFileName", hit.positions, "<", ">"));
    }
    print(f"{fuzzy.search(\"Readme\", \"README.md\") == none()}");
}
```

```text
src/[main].rv
74 [m]ake.[rv]
74 src/[m]ain.[rv]
69 tests/[m]ain_test.[rv]
<g>et<F>ile<N>ame
true
```

A lowercase pattern ignores ASCII case. Any ASCII capital in the pattern makes the whole search case-sensitive, so `Readme` finds nothing in `README.md`.

### `fuzzy.search`

Return the best alignment of the pattern as a subsequence of the candidate, or `none()`. Each matched scalar scores 16 plus a bonus of 8 at the start of the text or after a space, tab or one of ``_-/.:\,;|``, or 6 at a lowercase to uppercase change or the first digit after a non-digit. The first pattern scalar's bonus counts twice. A scalar directly after the previous match earns at least 4 and the bonus of its run's first scalar, unless it starts a stronger word itself. Each gap between matches costs 3 plus 1 for each additional skipped scalar. An empty pattern matches with score `0`. Patterns longer than 128 scalars and candidates longer than 4,096 scalars never match.

### `fuzzy.rank`

Search every candidate and return the matches with the highest score first. Shorter candidates win ties, then earlier ones. Each `index` refers to the input list.

### `fuzzy.Match`

A match with the candidate's zero-based `int index` in the input list, its `i64 score` and the ascending zero-based scalar `list<int> positions` of the matched pattern. `search` sets `index` to zero.

### `fuzzy.highlight`

Insert the open text before and the close text after each run of matched positions. Positions count Unicode scalars, as reported by `search`. Out-of-range positions are ignored.
