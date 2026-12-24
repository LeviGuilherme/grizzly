# Shows the values of a Grizzly program in GDB as Grizzly writes them
# (Chapter 34 of the book): u8 and i8 as numbers, str as text, slices and
# arrays as [a, b, c], optionals as `none` or their value, error unions as
# their value or `error(Variant)`, enums by their variant, a rune as the
# letter, a function by its name and a closure by where it is. The temporaries
# of the generated C, `grz_t1` and the like, are left out of the locals.
#
# The development build carries this script in its `.debug_gdb_scripts`
# section; GDB loads it when the program's folder is in its auto-load safe
# path (`set auto-load safe-path`). It can also be loaded by hand with
# `source grizzly_gdb.py`.

import re

import gdb

MAX_ELEMENTS = 100
OWN = ("grz_sl_", "grz_arr_", "grz_opt_", "grz_res_", "grz_fn", "grz_closure_")


def _table(name):
    """The enum of a C type: its Grizzly name and its variants by number."""
    sym = gdb.lookup_static_symbol("grz_dbg_" + name) or gdb.lookup_global_symbol("grz_dbg_" + name)
    if sym is None:
        return None
    text = sym.value().string()
    enum_name, _, variants = text.partition("|")
    table = {}
    for part in variants.split(","):
        fields = part.split(":")
        if len(fields) == 3:
            table[int(fields[0])] = (fields[1], fields[2])
    return enum_name, table


def _shown(text):
    """Whether the terminal of GDB can write the text."""
    charset = getattr(gdb, "host_charset", lambda: "utf-8")()
    try:
        text.encode(charset)
        return all(c.isprintable() or c in "\t\n" for c in text)
    except (LookupError, UnicodeEncodeError):
        return False


def _letter(n):
    """A `rune` as it is written: `'a'`, or `rune 7` for one with no shape."""
    c = chr(n) if n <= 0x10FFFF else ""
    return f"'{c}'" if c.isprintable() and c and _shown(c) else f"rune {n}"


def _function(symbol):
    """A function held as a value, by the name of its entry in the C."""
    name = symbol.removesuffix("_env_call")
    if name.endswith("_value"):
        return "fn " + name.removesuffix("_value")
    owner = re.sub(r"_fn\d+$", "", name)
    return "closure of " + ("main" if owner == "grz_main" else owner)


def _type_name(val):
    t = val.type
    return t.name or t.strip_typedefs().name or t.strip_typedefs().tag or ""


def show(val):
    """The text of a value, as Grizzly writes it."""
    name = _type_name(val)
    if name in ("grz_u8", "grz_i8"):
        return str(int(val))
    if name == "grz_rune":
        return _letter(int(val))
    if name.startswith(("grz_fn", "grz_closure_")):
        at = gdb.block_for_pc(int(val["call"]))
        return _function(at.function.name) if at and at.function else "fn"
    if name.startswith("grz_sl_"):
        ptr, n = val["ptr"], int(val["len"])
        if name == "grz_sl_u8" and n <= 4096:
            try:
                data = bytes(int(ptr[i]) & 0xFF for i in range(n))
                text = data.decode("utf-8")
                if _shown(text):
                    return '"' + text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'
            except (UnicodeDecodeError, gdb.MemoryError):
                pass
        return _list([ptr[i] for i in range(min(n, MAX_ELEMENTS))], n)
    if name.startswith("grz_arr_"):
        data = val["data"]
        n = data.type.strip_typedefs().range()[1] + 1
        return _list([data[i] for i in range(min(n, MAX_ELEMENTS))], n)
    if name.startswith("grz_opt_"):
        # The optional of a handle is the handle, with zeros for `none`.
        fields = [f.name for f in val.type.strip_typedefs().fields()]
        there = val["some"] if "some" in fields else val["value"]["grz_bits"]
        return show(val["value"]) if bool(there) else "none"
    if name.startswith("grz_res_"):
        if bool(val["is_err"]):
            return "error(" + show(val["as"]["err"]) + ")"
        fields = [f.name for f in val["as"].type.strip_typedefs().fields()]
        return show(val["as"]["ok"]) if "ok" in fields else "ok"
    found = _table(name) if name else None
    if found is not None:
        enum_name, table = found
        t = val.type.strip_typedefs()
        if t.code == gdb.TYPE_CODE_STRUCT:
            tag = int(val["tag"])
            variant, member = table.get(tag, (str(tag), ""))
            union = val["as"]
            members = [f.name for f in union.type.strip_typedefs().fields()]
            if member in members:
                data = union[member]
                parts = [show(data[f.name]) for f in data.type.strip_typedefs().fields()]
                return f"{enum_name}.{variant}({', '.join(parts)})"
            return f"{enum_name}.{variant}"
        n = int(val)
        return f"{enum_name}.{table.get(n, (str(n), ''))[0]}"
    t = val.type.strip_typedefs()
    # The bytes behind a slice are C's `uint8_t`, which GDB shows as
    # characters.
    if t.code == gdb.TYPE_CODE_INT and t.sizeof == 1:
        return str(int(val))
    return str(val)


def _list(items, n):
    text = ", ".join(show(v) for v in items)
    if n > len(items):
        text += f", ... ({n} elements)"
    return "[" + text + "]"


class Printer:
    def __init__(self, val):
        self.val = val

    def to_string(self):
        return show(self.val)


def lookup(val):
    name = _type_name(val)
    if name in ("grz_u8", "grz_i8", "grz_rune") or name.startswith(OWN):
        return Printer(val)
    if name and not name.startswith("grz_") and _table(name) is not None:
        return Printer(val)
    return None


try:
    from gdb.FrameDecorator import FrameDecorator

    class _WithoutTemporaries(FrameDecorator):
        def frame_locals(self):
            locals_ = super().frame_locals()
            if locals_ is None:
                return None
            return [v for v in locals_ if not str(v.sym).startswith(("grz_t", "grz_env"))]

    class _HideTemporaries:
        name = "grizzly-temporaries"
        priority = 100
        enabled = True

        def __init__(self):
            gdb.frame_filters[self.name] = self

        def filter(self, frames):
            return map(_WithoutTemporaries, frames)

    _HideTemporaries()
except ImportError:
    pass

gdb.pretty_printers.append(lookup)
