# Scalar math bindings

[math_values.rv](math_values.rv) exposes the same scalar functions to
native applications and browser workers. The [core math sources](../../../core/math/)
implement the calculations. [bounds.rv](bounds.rv) reports invalid clamp
bounds, including the original endpoints.

See [math](../../../docs/api/math.md) for the public operations. Run
`make check-value-seeds` when changing the boundary used by the synchronous
compiler and `python3 tools/contracts.py stdlib.math` to check behavior.
