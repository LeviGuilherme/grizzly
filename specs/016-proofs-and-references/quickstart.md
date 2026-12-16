# Quickstart: checking proofs and references

Prerequisites: stable Rust, the Clang of the installation or `clang` on the `PATH`, Python 3.12; on Linux the sanitizer runtime.

1. `cargo test` runs the whole suite with the sanitizers.
   - The cases of BUG-008 are refused with `E0504` at their lines, and the cases of BUG-009 compile and run.
   - Every `trap/` case still traps at its line.
   - Every `expect-no-check` holds.
2. `grizzly emit-c wire` in the folder of Chapter 17 has no `grz_index_` and no `grz_add_usize` in `queue_Queue_u8_4_push` and `queue_Queue_u8_4_pop`.
   - The same queue with `head` made `pub` keeps them.
3. `python3 bench/run.py --compare <dev report>`:
   - `ring_buffer` and `generic_queue` are within 5% of C;
   - no program is marked as a regression.
4. `python3 bench/evaluate.py --quick` reports fewer checks left in `ring_buffer`, `generic_queue` and `list_ops` than on `dev`, and more in none.
