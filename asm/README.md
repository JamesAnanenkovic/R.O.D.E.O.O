# RODEO NASM helpers

Rust is the main implementation language. Assembly is reserved for measured
hotspots, and only after a benchmark shows a real win. The default build does
not assemble or link anything here.

## `popcnt.asm`

```asm
; uint64_t rodeo_popcount(uint64_t x)
global rodeo_popcount
section .text
rodeo_popcount:
    popcnt rax, rdi
    ret
```

- ABI: System V AMD64. Argument in `rdi`, result in `rax`.
- Callee-saved registers: none touched.
- Stack: not used.
- Instruction requirement: `POPCNT` (SSE4.2 / ABM).
- Rust interface: `rodeo::bitops::popcount`, which falls back to
  `u64::count_ones` when the feature is off.
- Enable: `cargo build --release --features asm`.
- Requires: `nasm`, `ar`.

## Policy

1. Pure Rust is the reference implementation and always works.
2. An assembly path must be feature-gated and have a safe Rust wrapper.
3. Unsafe call sites document the ABI contract.
4. Assembly is not made the default without benchmark evidence.

At v0.1.0 the `popcount` helper is available but **not** claimed to be faster
than the compiler's `count_ones`. It exists as a documented, testable integration
point for later profiling work.
