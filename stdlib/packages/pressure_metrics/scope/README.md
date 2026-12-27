# Pressure scope

[Group selection](directory.rv) reads one process view through bounded
directory handles. A membership change invalidates the observation.
[Fixture tests](../../../../tests/programs/packages/pressure_metrics_scope_tests.rv)
supply cgroup files without relying on the test machine’s layout.
See [pressure counters](../README.md) for application calls.
