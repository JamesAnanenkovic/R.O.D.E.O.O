//! Deterministic Zobrist hashing keys.

use std::sync::OnceLock;

pub struct Zobrist {
    pub piece: [[[u64; 64]; 6]; 2],
    pub side: u64,
    pub castling: [u64; 16],
    pub ep_file: [u64; 8],
}

static ZOBRIST: OnceLock<Zobrist> = OnceLock::new();

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn zobrist() -> &'static Zobrist {
    ZOBRIST.get_or_init(|| {
        let mut state = 0x0DDB_1A5E_5EED_1234u64;
        let mut next = || {
            let v = splitmix64(&mut state);
            if v == 0 {
                1
            } else {
                v
            }
        };

        let mut z = Zobrist {
            piece: [[[0u64; 64]; 6]; 2],
            side: next(),
            castling: [0u64; 16],
            ep_file: [0u64; 8],
        };

        for color in z.piece.iter_mut() {
            for piece in color.iter_mut() {
                for key in piece.iter_mut() {
                    *key = next();
                }
            }
        }
        for key in z.castling.iter_mut() {
            *key = next();
        }
        for key in z.ep_file.iter_mut() {
            *key = next();
        }

        z
    })
}
