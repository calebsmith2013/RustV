# Calculate with vectors and matrices

Use `std matrix` for dense matrices and ordinary `list<f64>` vectors. Write `3f64` for a double-precision constant. Rows and columns start at zero. Matrix operations preserve the inputs. A checked operation rejects invalid shapes and nonfinite inputs or results.

## Build and inspect a matrix

Start with a list of equally long rows. If your data is already flat, put each row after the previous one and check the dimensions before using it.

```rustv
use std matrix as m;

fn main() -> result<unit> {
    let a = m.from_rows([[1f64,2f64,3f64], [4f64,5f64,6f64]])?;
    let flat = m.Matrix(2, 3, [1f64,2f64,3f64,4f64,5f64,6f64]);
    if !m.valid(flat) || flat != a { return err("shape"); }
    if m.get(a, 0, 1) != some(2f64) || m.column(a, 2) != some([3f64, 6f64]) {
        return err("position");
    }
    print(f"{a.rows} rows by {a.columns} columns");
    if let some(last) = m.row(a, 1) {
        print(f"{last[0]:.0} {last[1]:.0} {last[2]:.0}");
    }
    ok(())
}
```

### `matrix.from_rows`

Check that the input is rectangular, nonempty and finite. Return a [matrix](../api-types.md#matrixmatrix) with its own row-major data.

### `matrix.Matrix`

Bundle a row count, column count and flat list without validation. Use `matrix.valid` if the dimensions came from another source.

### `matrix.valid`

Check for positive dimensions, the exact number of entries and finite values. Malformed dimensions cannot overflow this check.

### `matrix.get`

Read a single entry in constant time. Return `none()` for an invalid shape, an out-of-bounds index or a nonfinite entry at that position.

### `matrix.row`

Return one row as a list. Invalid matrices and out-of-range indexes give `none()`.

### `matrix.column`

Return one column from top to bottom. Invalid matrices and out-of-range indexes give `none()`.

## Combine matrices

Multiply a matrix by its transpose to obtain the dot products of all pairs of rows. Here the input is two by three, so the product is two by two.

```rustv
use std matrix as m;

fn main() -> result<unit> {
    let a = m.from_rows([[1f64,2f64,3f64], [4f64,5f64,6f64]])?;
    let product = m.multiply(a, m.transpose(a)?)?;
    for values in m.rows(product)? { print(f"{values[0]:.0} {values[1]:.0}"); }
    let unit = m.identity(2)?;
    if m.power(product, 0)? != unit || m.subtract(a, a)? != m.zeros(2, 3)? {
        return err("identity");
    }
    let twice = m.add(unit, unit)?;
    if twice != m.scale(unit, 2f64)? || twice != m.diagonal([2f64, 2f64])? {
        return err("scaling");
    }
    ok(())
}
```

### `matrix.transpose`

Swap the row and column axes.

### `matrix.multiply`

Compute a matrix product. The number of columns on the left must equal the number of rows on the right.

### `matrix.rows`

Return a list of rows, in order.

### `matrix.identity`

Create a square matrix with ones on the diagonal and zeros elsewhere. The size must be positive.

### `matrix.power`

Raise a square matrix to a nonnegative integer power by repeated squaring. Zero gives the identity matrix.

### `matrix.zeros`

Create a matrix filled with zeros. Both dimensions must be positive. Dimension overflow or a failed allocation returns an error.

### `matrix.add`

Add corresponding entries of two matrices of the same shape.

### `matrix.subtract`

Subtract each entry on the right from the corresponding entry on the left. The shapes must match.

### `matrix.scale`

Multiply all entries by the supplied factor.

### `matrix.diagonal`

Build a square matrix from a nonempty list of diagonal entries. Other positions start at zero.

## Measure vectors

Compute a vector length and a dot product. A matrix can transform a column vector or come from two vectors.

```rustv
use std matrix as m;

fn main() -> result<unit> {
    let point = [3f64, 4f64];
    let axis = m.normalize(point)?;
    print(f"length {m.norm(point)?:.0}");
    print(f"dot {m.dot(point, [1f64, 2f64])?:.0}");
    let projection = m.outer(axis, axis)?;
    let projected = m.transform(projection, point)?;
    if m.norm(projected)? < 4.999f64 { return err("projection"); }
    ok(())
}
```

### `matrix.norm`

Compute the Euclidean length using successive hypotenuses. This avoids first squaring large coordinates. The empty vector has length zero.

### `matrix.normalize`

Divide by the vector length. A zero vector has no direction and returns an error.

### `matrix.dot`

Sum corresponding products with compensated addition. The vectors must have the same length. Two empty inputs give zero.

### `matrix.outer`

Return a matrix whose entry at row `i` and column `j` is `left[i] * right[j]`. Both vectors must be nonempty.

### `matrix.transform`

Multiply the matrix by a column vector. The length of the input must match the number of columns. The output contains one value per row.

## Solve for unknowns

Use `solve` for one right side. If the coefficient matrix stays the same, factor it once and use `solve_lu` for each new right side.

```rustv
use std matrix as m;

fn main() -> result<unit> {
    let a = m.from_rows([[0f64,2f64,1f64], [1f64,1f64,0f64], [2f64,0f64,1f64]])?;
    let target = [5f64, 5f64, 3f64];
    let x = m.solve(a, target)?;
    print(f"{x[0]:.0} {x[1]:.0} {x[2]:.0}");
    print(f"determinant {m.determinant(a)?:.0}");
    let some(parts) = m.lu(a)? else { return err("singular"); };
    let saved = m.LU(parts.combined, parts.permutation, parts.odd);
    if m.solve_lu(saved, [2f64,1f64,0f64])? != [0f64,1f64,0f64] {
        return err("second system");
    }
    let inverse = m.inverse(a)?;
    if m.transform(inverse, target)? != x { return err("inverse"); }
    ok(())
}
```

### `matrix.solve`

Solve `A x = b` for a square matrix and a matching vector. A zero pivot after row selection returns a singular-matrix error. Near-singular systems can still yield inaccurate solutions. Check the residual by comparing `matrix.transform(a, x)?` with the target.

### `matrix.lu`

Use partial row pivoting to split a square matrix into lower and upper triangular factors. Return `ok(none())` for a zero pivot. Invalid shapes or arithmetic overflow return errors.

### `matrix.LU`

Restore the [combined triangular factors and row permutation](../api-types.md#matrixlu) with the original swap parity. The constructor trusts its inputs. Save all three fields together.

### `matrix.solve_lu`

Apply the permutation, then solve the lower and upper triangular systems. Check dimensions, the permutation and diagonal entries. A changed factorization can still solve a different system.

### `matrix.determinant`

Return the signed product of the pivots, or zero if factorization encountered a zero pivot. The product balances large and small factors. An unrepresentable result returns an error.

### `matrix.inverse`

Solve once per identity column using a single factorization. For a single vector, `matrix.solve` avoids building the entire inverse.

## Fit an overdetermined system

Fit a line to four observations. The first column multiplies the intercept and the second multiplies the slope. The returned coefficients minimize the sum of squared residuals.

```rustv
use std matrix as m;

fn main() -> result<unit> {
    let design = m.from_rows([[1f64,0f64], [1f64,1f64], [1f64,2f64], [1f64,3f64]])?;
    let fit = m.least_squares(design, [1f64, 2f64, 2f64, 4f64])?;
    print(f"intercept {fit[0]:.1} slope {fit[1]:.1}");
    ok(())
}
```

### `matrix.least_squares`

Use Givens rotations on the matrix and target vector. Supply at least as many rows as columns, with one observation per row. A column is treated as dependent when its remaining pivot magnitude is at most its original length times the row count times the `f64` machine epsilon. Dependent columns return an error.
