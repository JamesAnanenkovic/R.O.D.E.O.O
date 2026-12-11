//! Bit helpers with an optional NASM-backed population count.
//!
//! The pure-Rust fallback is the default. The assembly implementation is only
//! compiled when the `asm` Cargo feature is enabled, and it is not adopted by
//! default: the project policy requires a benchmark win before making an
//! assembly path the default.

#[cfg(feature = "asm")]
extern "C" {
    fn rodeo_popcount(x: u64) -> u64;
}

#[inline]
pub fn popcount(x: u64) -> u32 {
    #[cfg(feature = "asm")]
    {
        // SAFETY: `rodeo_popcount` is implemented in asm/popcnt.asm. It follows
        // the System V AMD64 ABI: the single u64 argument is in rdi, the u64
        // result is in rax, and no callee-saved registers are touched.
        unsafe { rodeo_popcount(x) as u32 }
    }
    #[cfg(not(feature = "asm"))]
    {
        x.count_ones()
    }
}
