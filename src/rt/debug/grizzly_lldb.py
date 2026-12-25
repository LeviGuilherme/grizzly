# Shows the values of a Grizzly program in LLDB as Grizzly writes them
# (Chapter 34 of the book): u8 and i8 as numbers, str as text, slices and
# arrays as [a, b, c], optionals as `none` or their value, error unions as
# their value or `error(Variant)`, enums by their variant, a rune as the
# letter, a function by its name and a closure by where it is.
#
# Load it with `command script import <path>/grizzly_lldb.py`, in
# `~/.lldbinit` or in the `initCommands` of a debug configuration; the
# Grizzly extension of VS Code does it for its configurations.

import re

import lldb

MAX_ELEMENTS = 100
OWN = ("grz_sl_", "grz_arr_", "grz_opt_", "grz_res_", "grz_fn", "grz_closure_")
_tables = {}


def _target():
    return lldb.debugger.GetSelectedTarget()


def _table(name):
    """The enum of a C type: its Grizzly name and its variants by number."""
    if name in _tables:
        return _tables[name]
    found = None
    target = _target()
    if target and target.IsValid():
        var = target.FindFirstGlobalVariable("grz_dbg_" + name)
        if not var.IsValid():
            vars_ = target.FindGlobalVariables("grz_dbg_" + name, 1)
            var = vars_.GetValueAtIndex(0) if vars_.GetSize() > 0 else var
        if var.IsValid():
            err = lldb.SBError()
            addr = var.GetAddress().GetLoadAddress(target)
            if addr == lldb.LLDB_INVALID_ADDRESS:
                addr = var.GetLoadAddress()
            text = target.GetProcess().ReadCStringFromMemory(addr, 4096, err)
            if err.Success() and "|" in text:
                enum_name, _, variants = text.partition("|")
                table = {}
                for part in variants.split(","):
                    fields = part.split(":")
                    if len(fields) == 3:
                        table[int(fields[0])] = (fields[1], fields[2])
                found = (enum_name, table)
    if found is not None:
        _tables[name] = found
    return found


def _letter(n):
    """A `rune` as it is written: `'a'`, or `rune 7` for one with no shape."""
    c = chr(n) if n <= 0x10FFFF else ""
    return f"'{c}'" if c and c.isprintable() else f"rune {n}"


def _function(symbol):
    """A function held as a value, by the name of its entry in the C."""
    name = symbol.removesuffix("_env_call")
    if name.endswith("_value"):
        return "fn " + name.removesuffix("_value")
    owner = re.sub(r"_fn\d+$", "", name)
    return "closure of " + ("main" if owner == "grz_main" else owner)


def _name(valobj):
    return valobj.GetType().GetName() or ""


def _int(v):
    t = v.GetType().GetCanonicalType()
    if t.GetBasicType() in (lldb.eBasicTypeSignedChar, lldb.eBasicTypeShort, lldb.eBasicTypeInt,
                            lldb.eBasicTypeLong, lldb.eBasicTypeLongLong, lldb.eBasicTypeChar):
        return v.GetValueAsSigned()
    return v.GetValueAsUnsigned()


def show(v):
    name = _name(v)
    if name in ("grz_u8", "grz_i8"):
        return str(_int(v))
    if name == "grz_rune":
        return _letter(v.GetValueAsUnsigned())
    if name.startswith(("grz_fn", "grz_closure_")):
        call = v.GetChildMemberWithName("call").GetValueAsUnsigned()
        symbol = _target().ResolveLoadAddress(call).GetSymbol()
        return _function(symbol.GetName()) if symbol.IsValid() else "fn"
    if name.startswith("grz_sl_"):
        ptr = v.GetChildMemberWithName("ptr")
        n = v.GetChildMemberWithName("len").GetValueAsUnsigned()
        if name == "grz_sl_u8" and n <= 4096:
            err = lldb.SBError()
            data = v.GetProcess().ReadMemory(ptr.GetValueAsUnsigned(), n, err) if n else b""
            if err.Success() or n == 0:
                try:
                    text = bytes(data).decode("utf-8")
                    if all(c.isprintable() or c in "\t\n" for c in text):
                        return '"' + text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'
                except UnicodeDecodeError:
                    pass
        items = [ptr.GetChildAtIndex(i, lldb.eNoDynamicValues, True) for i in range(min(n, MAX_ELEMENTS))]
        return _list(items, n)
    if name.startswith("grz_arr_"):
        data = v.GetChildMemberWithName("data")
        n = data.GetNumChildren()
        return _list([data.GetChildAtIndex(i) for i in range(min(n, MAX_ELEMENTS))], n)
    if name.startswith("grz_opt_"):
        # The optional of a handle is the handle, with zeros for `none`.
        there = v.GetChildMemberWithName("some")
        if not there.IsValid():
            there = v.GetChildMemberWithName("value").GetChildMemberWithName("grz_bits")
        if there.GetValueAsUnsigned():
            return show(v.GetChildMemberWithName("value"))
        return "none"
    if name.startswith("grz_res_"):
        union = v.GetChildMemberWithName("as")
        if v.GetChildMemberWithName("is_err").GetValueAsUnsigned():
            return "error(" + show(union.GetChildMemberWithName("err")) + ")"
        ok = union.GetChildMemberWithName("ok")
        return show(ok) if ok.IsValid() else "ok"
    found = _table(name) if name and not name.startswith("grz_") else None
    if found is not None:
        enum_name, table = found
        if v.GetType().GetCanonicalType().GetTypeClass() == lldb.eTypeClassStruct:
            tag = v.GetChildMemberWithName("tag").GetValueAsUnsigned()
            variant, member = table.get(tag, (str(tag), ""))
            data = v.GetChildMemberWithName("as").GetChildMemberWithName(member)
            if member and data.IsValid():
                parts = [show(data.GetChildAtIndex(i)) for i in range(data.GetNumChildren())]
                return f"{enum_name}.{variant}({', '.join(parts)})"
            return f"{enum_name}.{variant}"
        n = _int(v)
        return f"{enum_name}.{table.get(n, (str(n), ''))[0]}"
    t = v.GetType().GetCanonicalType()
    if t.GetByteSize() == 1 and t.GetTypeClass() == lldb.eTypeClassBuiltin and t.GetBasicType() != lldb.eBasicTypeBool:
        return str(_int(v))
    return v.GetSummary() or v.GetValue() or ""


def _list(items, n):
    text = ", ".join(show(i) for i in items)
    if n > len(items):
        text += f", ... ({n} elements)"
    return "[" + text + "]"


def is_grizzly(sbtype, internal_dict):
    name = sbtype.GetName() or ""
    if name in ("grz_u8", "grz_i8", "grz_rune") or name.startswith(OWN):
        return True
    return bool(name) and not name.startswith("grz_") and _table(name) is not None


def summary(valobj, internal_dict):
    return show(valobj)


def __lldb_init_module(debugger, internal_dict):
    debugger.HandleCommand(
        "type summary add --no-value --recognizer-function grizzly_lldb.is_grizzly "
        "-F grizzly_lldb.summary -w grizzly"
    )
    debugger.HandleCommand("type category enable grizzly")
