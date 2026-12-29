# Compiler stage checks

These drivers compare diagnostics, generated code and executable
behavior at the selected compiler stages. [Module targets](module_targets.py)
checks the synchronous inventory. [API differences](api_diff.py)
exercises compatibility reports. Input programs are organized by
[topic](../programs/README.md).

Independent models exercise [decimal arithmetic](bigdecimal.py),
[CBOR](cbor.py), [CRCs](crc.py), [device trees](devicetree.py),
[ELF symbols](elf_symbols.py), [three-way merges](merge3.py),
[Multiboot2](multiboot.py), [packet formats](packet.py),
[console fonts](psf.py) and [tar archives](tar.py). Pass compiler
paths on the command line to select stages.

See [database fixtures](database/README.md) and
[project tools](project/README.md) for specialized checks.
Use [the Make recipes](../../mk/check/README.md) for stage arguments
and dependencies.
