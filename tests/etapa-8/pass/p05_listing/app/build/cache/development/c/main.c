/* Generated from tests/etapa-8/pass/r11-listing/app/src/main.grz */
#include "grz_program.h"

bool grz_out_pending = false;
grz_sink_t *grz_sink = NULL;
grz_site_t grz_site;
#ifdef GRZ_ERROR_PATH
grz_err_place grz_err_ring[GRZ_ERR_RING];
unsigned grz_err_count;
#endif
uint64_t grz_key[2] = GRZ_KEY;
#ifdef GRZ_CONSOLE
grz_console_t grz_console;
#endif

#if defined(GRZ_DEBUG) && defined(__ELF__)
__asm__(
    ".pushsection \".debug_gdb_scripts\", \"MS\",%progbits,1\n"
    ".byte 4\n"
    ".ascii \"gdb.inlined-script.grizzly\\n\"\n"
    ".ascii \"import re\\n\"\n"
    ".ascii \"import gdb\\n\"\n"
    ".ascii \"MAX_ELEMENTS = 100\\n\"\n"
    ".ascii \"OWN = (\\\"grz_sl_\\\", \\\"grz_arr_\\\", \\\"grz_opt_\\\", \\\"grz_res_\\\", \\\"grz_fn\\\", \\\"grz_closure_\\\")\\n\"\n"
    ".ascii \"def _table(name):\\n\"\n"
    ".ascii \"    \\\"\\\"\\\"The enum of a C type: its Grizzly name and its variants by number.\\\"\\\"\\\"\\n\"\n"
    ".ascii \"    sym = gdb.lookup_static_symbol(\\\"grz_dbg_\\\" + name) or gdb.lookup_global_symbol(\\\"grz_dbg_\\\" + name)\\n\"\n"
    ".ascii \"    if sym is None:\\n\"\n"
    ".ascii \"        return None\\n\"\n"
    ".ascii \"    text = sym.value().string()\\n\"\n"
    ".ascii \"    enum_name, _, variants = text.partition(\\\"|\\\")\\n\"\n"
    ".ascii \"    table = {}\\n\"\n"
    ".ascii \"    for part in variants.split(\\\",\\\"):\\n\"\n"
    ".ascii \"        fields = part.split(\\\":\\\")\\n\"\n"
    ".ascii \"        if len(fields) == 3:\\n\"\n"
    ".ascii \"            table[int(fields[0])] = (fields[1], fields[2])\\n\"\n"
    ".ascii \"    return enum_name, table\\n\"\n"
    ".ascii \"def _shown(text):\\n\"\n"
    ".ascii \"    \\\"\\\"\\\"Whether the terminal of GDB can write the text.\\\"\\\"\\\"\\n\"\n"
    ".ascii \"    charset = getattr(gdb, \\\"host_charset\\\", lambda: \\\"utf-8\\\")()\\n\"\n"
    ".ascii \"    try:\\n\"\n"
    ".ascii \"        text.encode(charset)\\n\"\n"
    ".ascii \"        return all(c.isprintable() or c in \\\"\\\\t\\\\n\\\" for c in text)\\n\"\n"
    ".ascii \"    except (LookupError, UnicodeEncodeError):\\n\"\n"
    ".ascii \"        return False\\n\"\n"
    ".ascii \"def _letter(n):\\n\"\n"
    ".ascii \"    \\\"\\\"\\\"A `rune` as it is written: `'a'`, or `rune 7` for one with no shape.\\\"\\\"\\\"\\n\"\n"
    ".ascii \"    c = chr(n) if n <= 0x10FFFF else \\\"\\\"\\n\"\n"
    ".ascii \"    return f\\\"'{c}'\\\" if c.isprintable() and c and _shown(c) else f\\\"rune {n}\\\"\\n\"\n"
    ".ascii \"def _function(symbol):\\n\"\n"
    ".ascii \"    \\\"\\\"\\\"A function held as a value, by the name of its entry in the C.\\\"\\\"\\\"\\n\"\n"
    ".ascii \"    name = symbol.removesuffix(\\\"_env_call\\\")\\n\"\n"
    ".ascii \"    if name.endswith(\\\"_value\\\"):\\n\"\n"
    ".ascii \"        return \\\"fn \\\" + name.removesuffix(\\\"_value\\\")\\n\"\n"
    ".ascii \"    owner = re.sub(r\\\"_fn\\\\d+$\\\", \\\"\\\", name)\\n\"\n"
    ".ascii \"    return \\\"closure of \\\" + (\\\"main\\\" if owner == \\\"grz_main\\\" else owner)\\n\"\n"
    ".ascii \"def _type_name(val):\\n\"\n"
    ".ascii \"    t = val.type\\n\"\n"
    ".popsection\n");
__asm__(
    ".pushsection \".debug_gdb_scripts\", \"MS\",%progbits,1\n"
    ".ascii \"    return t.name or t.strip_typedefs().name or t.strip_typedefs().tag or \\\"\\\"\\n\"\n"
    ".ascii \"def show(val):\\n\"\n"
    ".ascii \"    \\\"\\\"\\\"The text of a value, as Grizzly writes it.\\\"\\\"\\\"\\n\"\n"
    ".ascii \"    name = _type_name(val)\\n\"\n"
    ".ascii \"    if name in (\\\"grz_u8\\\", \\\"grz_i8\\\"):\\n\"\n"
    ".ascii \"        return str(int(val))\\n\"\n"
    ".ascii \"    if name == \\\"grz_rune\\\":\\n\"\n"
    ".ascii \"        return _letter(int(val))\\n\"\n"
    ".ascii \"    if name.startswith((\\\"grz_fn\\\", \\\"grz_closure_\\\")):\\n\"\n"
    ".ascii \"        at = gdb.block_for_pc(int(val[\\\"call\\\"]))\\n\"\n"
    ".ascii \"        return _function(at.function.name) if at and at.function else \\\"fn\\\"\\n\"\n"
    ".ascii \"    if name.startswith(\\\"grz_sl_\\\"):\\n\"\n"
    ".ascii \"        ptr, n = val[\\\"ptr\\\"], int(val[\\\"len\\\"])\\n\"\n"
    ".ascii \"        if name == \\\"grz_sl_u8\\\" and n <= 4096:\\n\"\n"
    ".ascii \"            try:\\n\"\n"
    ".ascii \"                data = bytes(int(ptr[i]) & 0xFF for i in range(n))\\n\"\n"
    ".ascii \"                text = data.decode(\\\"utf-8\\\")\\n\"\n"
    ".ascii \"                if _shown(text):\\n\"\n"
    ".ascii \"                    return '\\\"' + text.replace(\\\"\\\\\\\\\\\", \\\"\\\\\\\\\\\\\\\\\\\").replace('\\\"', '\\\\\\\\\\\"').replace(\\\"\\\\n\\\", \\\"\\\\\\\\n\\\") + '\\\"'\\n\"\n"
    ".ascii \"            except (UnicodeDecodeError, gdb.MemoryError):\\n\"\n"
    ".ascii \"                pass\\n\"\n"
    ".ascii \"        return _list([ptr[i] for i in range(min(n, MAX_ELEMENTS))], n)\\n\"\n"
    ".ascii \"    if name.startswith(\\\"grz_arr_\\\"):\\n\"\n"
    ".ascii \"        data = val[\\\"data\\\"]\\n\"\n"
    ".ascii \"        n = data.type.strip_typedefs().range()[1] + 1\\n\"\n"
    ".ascii \"        return _list([data[i] for i in range(min(n, MAX_ELEMENTS))], n)\\n\"\n"
    ".ascii \"    if name.startswith(\\\"grz_opt_\\\"):\\n\"\n"
    ".ascii \"        fields = [f.name for f in val.type.strip_typedefs().fields()]\\n\"\n"
    ".ascii \"        there = val[\\\"some\\\"] if \\\"some\\\" in fields else val[\\\"value\\\"][\\\"grz_bits\\\"]\\n\"\n"
    ".ascii \"        return show(val[\\\"value\\\"]) if bool(there) else \\\"none\\\"\\n\"\n"
    ".ascii \"    if name.startswith(\\\"grz_res_\\\"):\\n\"\n"
    ".ascii \"        if bool(val[\\\"is_err\\\"]):\\n\"\n"
    ".ascii \"            return \\\"error(\\\" + show(val[\\\"as\\\"][\\\"err\\\"]) + \\\")\\\"\\n\"\n"
    ".ascii \"        fields = [f.name for f in val[\\\"as\\\"].type.strip_typedefs().fields()]\\n\"\n"
    ".ascii \"        return show(val[\\\"as\\\"][\\\"ok\\\"]) if \\\"ok\\\" in fields else \\\"ok\\\"\\n\"\n"
    ".ascii \"    found = _table(name) if name else None\\n\"\n"
    ".ascii \"    if found is not None:\\n\"\n"
    ".ascii \"        enum_name, table = found\\n\"\n"
    ".ascii \"        t = val.type.strip_typedefs()\\n\"\n"
    ".ascii \"        if t.code == gdb.TYPE_CODE_STRUCT:\\n\"\n"
    ".popsection\n");
__asm__(
    ".pushsection \".debug_gdb_scripts\", \"MS\",%progbits,1\n"
    ".ascii \"            tag = int(val[\\\"tag\\\"])\\n\"\n"
    ".ascii \"            variant, member = table.get(tag, (str(tag), \\\"\\\"))\\n\"\n"
    ".ascii \"            union = val[\\\"as\\\"]\\n\"\n"
    ".ascii \"            members = [f.name for f in union.type.strip_typedefs().fields()]\\n\"\n"
    ".ascii \"            if member in members:\\n\"\n"
    ".ascii \"                data = union[member]\\n\"\n"
    ".ascii \"                parts = [show(data[f.name]) for f in data.type.strip_typedefs().fields()]\\n\"\n"
    ".ascii \"                return f\\\"{enum_name}.{variant}({', '.join(parts)})\\\"\\n\"\n"
    ".ascii \"            return f\\\"{enum_name}.{variant}\\\"\\n\"\n"
    ".ascii \"        n = int(val)\\n\"\n"
    ".ascii \"        return f\\\"{enum_name}.{table.get(n, (str(n), ''))[0]}\\\"\\n\"\n"
    ".ascii \"    t = val.type.strip_typedefs()\\n\"\n"
    ".ascii \"    if t.code == gdb.TYPE_CODE_INT and t.sizeof == 1:\\n\"\n"
    ".ascii \"        return str(int(val))\\n\"\n"
    ".ascii \"    return str(val)\\n\"\n"
    ".ascii \"def _list(items, n):\\n\"\n"
    ".ascii \"    text = \\\", \\\".join(show(v) for v in items)\\n\"\n"
    ".ascii \"    if n > len(items):\\n\"\n"
    ".ascii \"        text += f\\\", ... ({n} elements)\\\"\\n\"\n"
    ".ascii \"    return \\\"[\\\" + text + \\\"]\\\"\\n\"\n"
    ".ascii \"class Printer:\\n\"\n"
    ".ascii \"    def __init__(self, val):\\n\"\n"
    ".ascii \"        self.val = val\\n\"\n"
    ".ascii \"    def to_string(self):\\n\"\n"
    ".ascii \"        return show(self.val)\\n\"\n"
    ".ascii \"def lookup(val):\\n\"\n"
    ".ascii \"    name = _type_name(val)\\n\"\n"
    ".ascii \"    if name in (\\\"grz_u8\\\", \\\"grz_i8\\\", \\\"grz_rune\\\") or name.startswith(OWN):\\n\"\n"
    ".ascii \"        return Printer(val)\\n\"\n"
    ".ascii \"    if name and not name.startswith(\\\"grz_\\\") and _table(name) is not None:\\n\"\n"
    ".ascii \"        return Printer(val)\\n\"\n"
    ".ascii \"    return None\\n\"\n"
    ".ascii \"try:\\n\"\n"
    ".ascii \"    from gdb.FrameDecorator import FrameDecorator\\n\"\n"
    ".ascii \"    class _WithoutTemporaries(FrameDecorator):\\n\"\n"
    ".ascii \"        def frame_locals(self):\\n\"\n"
    ".ascii \"            locals_ = super().frame_locals()\\n\"\n"
    ".ascii \"            if locals_ is None:\\n\"\n"
    ".ascii \"                return None\\n\"\n"
    ".ascii \"            return [v for v in locals_ if not str(v.sym).startswith((\\\"grz_t\\\", \\\"grz_env\\\"))]\\n\"\n"
    ".popsection\n");
__asm__(
    ".pushsection \".debug_gdb_scripts\", \"MS\",%progbits,1\n"
    ".ascii \"    class _HideTemporaries:\\n\"\n"
    ".ascii \"        name = \\\"grizzly-temporaries\\\"\\n\"\n"
    ".ascii \"        priority = 100\\n\"\n"
    ".ascii \"        enabled = True\\n\"\n"
    ".ascii \"        def __init__(self):\\n\"\n"
    ".ascii \"            gdb.frame_filters[self.name] = self\\n\"\n"
    ".ascii \"        def filter(self, frames):\\n\"\n"
    ".ascii \"            return map(_WithoutTemporaries, frames)\\n\"\n"
    ".ascii \"    _HideTemporaries()\\n\"\n"
    ".ascii \"except ImportError:\\n\"\n"
    ".ascii \"    pass\\n\"\n"
    ".ascii \"gdb.pretty_printers.append(lookup)\\n\"\n"
    ".byte 0\n"
    ".popsection\n");
#endif

int main(void) {
    grz_start();
    grz_main();
    return 0;
}

#line 9 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
GRZ_FN void grz_main(void) {
#line 10 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
    uint32_t grz_t1 = wire_half(((uint32_t)8));
#line 10 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
    uint32_t grz_t2 = other_two();
#line 10 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
    grz_print_u((uint64_t)grz_t1);
#line 10 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
    grz_print_text(" ", 1);
#line 10 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
    grz_print_u((uint64_t)grz_t2);
#line 10 "tests/etapa-8/pass/r11-listing/app/src/main.grz"
    grz_print_nl();
}
