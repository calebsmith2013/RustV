# Standard library contracts

Look up the import in [the API index](../../../docs/api/README.md)
and find its suite with `python3 tools/contracts.py --list`. A large
module can have several suites for distinct protocols or input types.

Run `python3 tools/contracts.py stdlib.tensor_vectors --stage 2` for
[local vector search](tensor_vectors.rv). Compare the ranked prefix with
an independent sort after each edit, then load valid and malformed
SafeTensors archives assembled separately from the index writer.

Run [finite.rv](finite.rv) to check every input within eight declared
domains, including all ordered pairs of bytes, six-sample encoder traces,
sparse flash updates, permuted tensor coordinates and Unicode carets. The [verification guide](../../../docs/contract-tests.md#verify-exhaustive-checks)
explains how to record measurements separately from the loop counts.

Use `python3 tools/contracts.py stdlib.replay_dispatch --stage 2` to run
[standalone timer and scheduler checks](replay_dispatch.rv) with generated
queue lengths and deadlines, including waits spanning days of virtual time.

Run `python3 tools/contracts.py stdlib.modbus_gateway --stage 2` for the
[serial gateway](modbus_gateway.rv). It checks queue limits, client
isolation, frame boundaries, lost responses and transport recovery.

Use `python3 tools/contracts.py stdlib.paged_decoder --stage 2` to compare
[paged inference](paged_decoder.rv) with contiguous attention and independent
decoders. The tests fork requests, cancel them and reuse the released pages.

Run `python3 tools/contracts.py stdlib.event_feed --stage 2` to check
[bounded histories](event_feed.rv), independent subscribers and resets
across byte limits, reconnects and publisher changes.

The [socket tests](socket_io.rv) check that the committed prefix survives
cancelled and failed reads, partial writes and write shutdown.

For example, `python3 tools/contracts.py stdlib.webapp --stage 2` runs
the [web application contracts](webapp.rv). Run `stdlib.webapp_room` to test
[subscriber lifetimes, replay and byte budgets](webapp_room.rv). The [contract guide](../../../docs/contract-tests.md)
explains how to capture a failing input and inspect direct references,
runtime hits and safety assertions.
