# Identifier adapters

[ids.rv](ids.rv) supplies the state used by the [identifier generators](../../../core/ids/).
It keeps process-wide counters and per-thread counters separate and looks
up the machine name on hosts that expose it.

[uuid.rv](uuid.rv) shares a clock slot across calls and connects name-based
UUID generation to the [digest routines](../hash/). The [UUID sources](../../../core/uuid/)
define the layouts and conversions.

See [ids](../../../docs/api/ids.md) and [uuid](../../../docs/api/uuid.md) for
examples. Run `python3 tools/contracts.py stdlib.ids stdlib.uuid` to check both.
