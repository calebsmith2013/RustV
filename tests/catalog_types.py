# SPDX-License-Identifier: GPL-3.0-only
"""Concrete types for generated standard API probes."""
import re


PARAMETER = re.compile(r"\b[A-Z]\b")


def specialize(module, ty, *, alias=None, default="int"):
    """Supply real implementations of traits and values for const arguments."""
    arguments = {}
    if module == "streams":
        owner = alias or module
        arguments = {"R": f"{owner}.Memory", "W": f"{owner}.Sink"}
    elif module == "core" and "array<" in ty:
        arguments = {"N": "4"}
    return PARAMETER.sub(lambda match: arguments.get(match[0], default), ty)
