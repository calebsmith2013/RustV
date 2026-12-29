# Search, sort and enumerate choices

Use `std algorithms` for operations on lists, from matching a pattern to choosing a subset. The generators return [lazy iterators](iter.md), so you can stop after the first few answers. See [std seq](seq.md) for operations that apply a callback to each item.

## Search a sorted list by key

Sort by the same key you use for lookup. The matching interval is half-open, so its length is the difference between the two positions. A missing key produces two equal positions where you could insert a new value.

```rustv
use std algorithms as a;

struct Row(int group, text name);

fn main() -> result<unit> {
    let rows = [Row(3, "tea"), Row(5, "lime"), Row(5, "pear")];
    let (lo, hi) = a.equal_range_by(rows, 5, |r| r.group);
    if a.binary_search_by(rows, 5, |r| r.group) != some(lo) { return err("first"); }
    print(f"{lo} {hi}");
    ok(())
}
```

```text
1 3
```

### `algorithms.equal_range_by`

Return the lower and upper insertion positions in ascending key order. Two binary searches require a logarithmic number of key evaluations. The callback can see the same item more than once.

### `algorithms.binary_search_by`

Return the first index whose key equals the query or `none()` if no key matches.

## Find overlapping matches

The last `a` of the first match can also begin the second match. The search keeps the length of the matched prefix as it advances.

```rustv
use std algorithms as a;
use std iter;

fn main() -> result<unit> {
    let letters = ["a", "b", "a", "b", "a"];
    let pattern = ["a", "b", "a"];
    let hits = iter.collect(a.occurrences(letters, pattern));
    if a.prefix_table(pattern) != [0, 0, 1] || a.find_slice(letters, pattern) != some(0) {
        return err("prefix");
    }
    print(f"{hits[0]} {hits[1]}");
    ok(())
}
```

```text
0 2
```

### `algorithms.occurrences`

Yield the start index of each contiguous match, including overlaps. An empty pattern matches every boundary from zero through the list length. The Knuth–Morris–Pratt search scans the data and pattern in linear time and stores a table the length of the pattern.

### `algorithms.find_slice`

Stop at the first matching start index. Return `none()` on a miss and `some(0)` for an empty pattern.

### `algorithms.prefix_table`

For each pattern prefix, give the length of its longest proper prefix that is also a suffix. These lengths tell the search how much of a partial match it can reuse.

## Index the suffixes of a sequence

A suffix array lists every suffix of a sequence in sorted order, and its LCP array records how much each suffix shares with the one before it. Together they find repeated substrings or count distinct ones. The Z-array compares every suffix with the whole sequence.

```rustv
use std algorithms as a;
use std text;

fn main() -> result<unit> {
    let word = "banana";
    let items = text.codepoints(word);
    let order = a.suffix_array(items);
    let shared = option_ok_or(a.lcp_array(items, order), "suffix array")?;
    print(text_join([for i in order { int_text(i) }], " "));
    print(text_join([for n in shared { int_text(n) }], " "));
    // The longest repeated substring starts where the shared length peaks.
    let mut best = 0;
    for i in 1..list_len(shared) { if shared[i] > shared[best] { best = i; } }
    let repeat = option_ok_or(text.get_range(word, order[best], some(order[best] + shared[best]), false), "range")?;
    print(f"longest repeat {repeat}");
    print(text_join([for n in a.z_array(text.codepoints("aabaab")) { int_text(n) }], " "));
    ok(())
}
```

```text
5 3 1 0 4 2
0 1 3 0 0 2
longest repeat ana
6 1 0 3 1 0
```

### `algorithms.suffix_array`

Return the start positions of all suffixes in lexicographic order. A suffix sorts before any longer suffix that begins with it. Prefix doubling takes `O(n log² n)` time.

### `algorithms.lcp_array`

Return the length of the common prefix of each suffix and the one before it in a suffix array, with zero first, using Kasai's linear-time algorithm. Return `none()` unless the positions are a permutation of the sequence's indices. Pass the result of `suffix_array` for meaningful lengths.

### `algorithms.z_array`

Return, for each position, the length of the longest common prefix of the sequence and its suffix at that position. Entry zero is the whole length. The algorithm runs in linear time.

## Order and select values

Radix sorting works on unsigned integer keys. Equal keys keep their original order. To get the median of an odd-length list, select the rank halfway through it.

```rustv
use std algorithms as a;

struct Job(int priority, text label);

fn main() -> result<unit> {
    let jobs = [Job(7, "b"), Job(1, "a"), Job(7, "c")];
    let sorted = a.radix_sort_by(jobs, |job| job.priority);
    let keys = [7, 1, 7];
    if a.radix_order(keys) != [1, 0, 2] || a.radix_sort(keys) != [1, 7, 7] {
        return err("order");
    }
    print(text_join([for job in sorted { job.label }], " "));
    let middle = option_ok_or(a.select_nth(keys, 1), "rank")?;
    print(int_text(middle));
    ok(())
}
```

```text
a b c
7
```

### `algorithms.radix_order`

Return indices in ascending key order. Use the same permutation to rearrange several lists with corresponding entries. Each pass processes one byte. The algorithm skips bytes shared by all keys.

### `algorithms.radix_sort`

Return the sorted integer values, using at most eight stable counting passes and linear auxiliary storage.

### `algorithms.radix_sort_by`

Evaluate the integer key once per item in input order and rearrange the items stably. For signed `i64` values use the key `math.i64_bits(x) ^ (1 << 63)` with `use std math;`.

### `algorithms.select_nth`

Return the value at a zero-based rank in ascending order. An invalid rank gives `none()`. Selection partitions the list around pivots and falls back to sorting after too many poor splits. The caller's list retains its original order.

## Rank and pick values

These functions work on any ordered values. They answer how sorted a list already is, which values rise in order, and which values lead without sorting everything.

```rustv
use std algorithms as a;

fn main() {
    let scores = [3, 1, 4, 1, 5, 9, 2, 6];
    let rising = a.longest_increasing(scores);
    print(text_join([for i in rising { int_text(scores[i]) }], " "));
    print(f"{a.inversions(scores)} pairs out of order");
    print(text_join([for r in a.dense_ranks(scores) { int_text(r) }], " "));
    print(text_join([for v in a.largest(scores, 3) { int_text(v) }], " "));
    print(text_join([for v in a.smallest(scores, 3) { int_text(v) }], " "));
    print(f"{a.majority([\"yes\", \"no\", \"yes\"]) == some(\"yes\")}");
}
```

```text
1 4 5 6
8 pairs out of order
2 0 3 0 4 6 1 5
9 6 5
1 1 2
true
```

### `algorithms.longest_increasing`

Return the indices of one longest strictly increasing subsequence, in order. Patience sorting with binary search takes `O(n log n)` time.

### `algorithms.inversions`

Count the pairs of positions whose values appear in decreasing order. A sorted list has none, and a reversed list of `n` distinct values has `n(n - 1) / 2`. A merge sort counts them in `O(n log n)` time.

### `algorithms.dense_ranks`

Replace each value with the number of distinct smaller values. Equal values share a rank and the ranks have no gaps.

### `algorithms.largest`

Return up to `count` largest values in descending order. A heap of `count` values keeps the cost at `O(n log count)`.

### `algorithms.smallest`

Return up to `count` smallest values in ascending order.

### `algorithms.majority`

Return the value that fills more than half of the list, or `none()` when no value does. Boyer–Moore voting needs two passes and no extra storage.

## Count choices before enumerating

Counts that fit in `int` return `some(count)`. A larger answer returns `none()`. Choosing more positions than there are items gives zero. There is one way to choose zero items.

```rustv
use std algorithms as a;

fn main() -> result<unit> {
    let pairs = option_ok_or(a.choose(5, 2), "pairs")?;
    let ordered = option_ok_or(a.arrangements(5, 2), "ordered")?;
    let all = option_ok_or(a.factorial(5), "all")?;
    print(f"{pairs} {ordered} {all}");
    ok(())
}
```

```text
10 20 120
```

### `algorithms.choose`

Count ways to choose `k` distinct positions out of `n` without regard to order. The calculation reduces each fraction before multiplying to avoid intermediate overflow.

### `algorithms.arrangements`

Count ordered selections of `k` different positions from `n` items.

### `algorithms.factorial`

Count all permutations of `n` distinct positions. Both zero and one give one. The largest input whose factorial fits in `int` is 20.

## Take a prefix of the choices

Take only the combinations you need. Every iterator can be traversed again. Equal values in different input positions count as separate choices unless you request unique permutations.

```rustv
use std algorithms as a;
use std iter;

fn main() -> result<unit> {
    let colors = ["red", "green", "blue"];
    let pairs = a.combinations(colors, 2);
    for pair in iter.take(pairs, 2) { print(text_join(pair, " ")); }
    if iter.count(a.permutations(colors, 2)) != 6 ||
        iter.count(a.unique_permutations([1, 2, 1])) != 3 ||
        a.next_permutation([1, 1, 2]) != some([1, 2, 1]) ||
        iter.count(a.product([[1, 2], [3, 4]])) != 4 ||
        iter.count(a.powerset(colors)) != 8 { return err("choices"); }
    ok(())
}
```

```text
red green
red blue
```

### `algorithms.combinations`

Yield length-`k` lists in lexicographic order of input positions. Within each list, indices increase strictly.

### `algorithms.permutations`

Yield length-`k` ordered selections without reusing an input position. Input positions determine the order even when the list is unsorted.

### `algorithms.unique_permutations`

Yield all distinct full-length arrangements in ascending lexicographic value order. Repeated values do not generate duplicate results.

### `algorithms.next_permutation`

Return the next lexicographically greater arrangement of the given list, or `none()` if it is already last.

### `algorithms.product`

Choose one item from each pool. The rightmost position changes fastest. An empty pool produces no results. Zero pools yield one empty list.

### `algorithms.powerset`

Yield subsets in binary counting order with the first input position changing fastest. The empty list comes first. The state uses one flag per position, so you can take a prefix even when the number of subsets exceeds the range of `int`.

## Detect a cycle

Repeatedly applying a function to a finite set of states must eventually revisit one. `find_cycle` reports how many steps lead into the loop and how long the loop is without storing the visited states.

```rustv
use std algorithms as a;

fn main() {
    match a.find_cycle(3, 1000, |x| (x * x + 1) % 255) {
        some((start, length)) { print(f"repeats after {start} steps with period {length}"); }
        none() { print("no repeat within 1000 steps"); }
    }
}
```

```text
repeats after 2 steps with period 6
```

### `algorithms.find_cycle`

Apply `step` from `start` and return the pair `(offset, length)`: after `offset` steps the values repeat every `length` steps. Brent's algorithm compares values for equality and uses constant space. The budget covers at most `limit` calls to `step`, including the calls used to locate the start after detecting a cycle. Return `none()` if the budget runs out first.
