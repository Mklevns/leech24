//! Division-free FIPS 203 ML-KEM NTT, INTT, and BaseMul over `Z_3329[X]/(X^256 + 1)`.

pub const Q: i32 = 3329;
const INV_128: i32 = 3303;
/// Barrett multiplier for `q = 3329`: `round(2^26 / 3329) = 20159` (`2^26 / 3329 = 20158.86`).
const BARRETT_V: i64 = 20159;

pub const ZETAS: [i16; 128] = [
       1, 1729, 2580, 3289, 2642,  630, 1897,  848, 1062, 1919,  193,  797, 2786, 3260,  569, 1746,
     296, 2447, 1339, 1476, 3046,   56, 2240, 1333, 1426, 2094,  535, 2882, 2393, 2879, 1974,  821,
     289,  331, 3253, 1756, 1197, 2304, 2277, 2055,  650, 1977, 2513,  632, 2865,   33, 1320, 1915,
    2319, 1435,  807,  452, 1438, 2868, 1534, 2402, 2647, 2617, 1481,  648, 2474, 3110, 1227,  910,
      17, 2761,  583, 2649, 1637,  723, 2288, 1100, 1409, 2662, 3281,  233,  756, 2156, 3015, 3050,
    1703, 1651, 2789, 1789, 1847,  952, 1461, 2687,  939, 2308, 2437, 2388,  733, 2337,  268,  641,
    1584, 2298, 2037, 3220,  375, 2549, 2090, 1645, 1063,  319, 2773,  757, 2099,  561, 2466, 2594,
    2804, 1092,  403, 1026, 1143, 2150, 2775,  886, 1722, 1212, 1874, 1029, 2110, 2935,  885, 2154,
];

pub const ZETAS_BASEMUL: [i16; 128] = [
      17, 3312, 2761,  568,  583, 2746, 2649,  680, 1637, 1692,  723, 2606, 2288, 1041, 1100, 2229,
    1409, 1920, 2662,  667, 3281,   48,  233, 3096,  756, 2573, 2156, 1173, 3015,  314, 3050,  279,
    1703, 1626, 1651, 1678, 2789,  540, 1789, 1540, 1847, 1482,  952, 2377, 1461, 1868, 2687,  642,
     939, 2390, 2308, 1021, 2437,  892, 2388,  941,  733, 2596, 2337,  992,  268, 3061,  641, 2688,
    1584, 1745, 2298, 1031, 2037, 1292, 3220,  109,  375, 2954, 2549,  780, 2090, 1239, 1645, 1684,
    1063, 2266,  319, 3010, 2773,  556,  757, 2572, 2099, 1230,  561, 2768, 2466,  863, 2594,  735,
    2804,  525, 1092, 2237,  403, 2926, 1026, 2303, 1143, 2186, 2150, 1179, 2775,  554,  886, 2443,
    1722, 1607, 1212, 2117, 1874, 1455, 1029, 2300, 2110, 1219, 2935,  394,  885, 2444, 2154, 1175,
];

/// Division-free Barrett reduction mapping `a` into `[0, 3329)`.
#[inline(always)]
pub fn barrett_mod_q(a: i32) -> i16 {
    let t = ((a as i64 * BARRETT_V) >> 26) as i32;
    let mut r = a - t * Q;
    // Branchless normalize into [0, Q)
    let neg_mask = r >> 31;
    r += Q & neg_mask;
    let ge_q = (Q - 1 - r) >> 31;
    r -= Q & ge_q;
    r as i16
}

/// Forward FIPS 203 NTT (in-place, standard order -> bit-reversed order).
pub fn ntt(a: &mut [i16; 256]) {
    let mut i = 1usize;
    let mut len = 128usize;
    while len >= 2 {
        let mut start = 0usize;
        while start < 256 {
            let zeta = ZETAS[i] as i32;
            i += 1;
            let mut j = start;
            while j < start + len {
                let t = barrett_mod_q(zeta * (a[j + len] as i32)) as i32;
                let aj = a[j] as i32;
                a[j + len] = barrett_mod_q(aj - t + Q);
                a[j] = barrett_mod_q(aj + t);
                j += 1;
            }
            start += 2 * len;
        }
        len >>= 1;
    }
}

/// Inverse FIPS 203 NTT (in-place, bit-reversed order -> standard order).
pub fn intt(a: &mut [i16; 256]) {
    let mut i = 127usize;
    let mut len = 2usize;
    while len <= 128 {
        let mut start = 0usize;
        while start < 256 {
            let zeta = ZETAS[i] as i32;
            i = i.wrapping_sub(1);
            let mut j = start;
            while j < start + len {
                let t = a[j] as i32;
                let ajl = a[j + len] as i32;
                a[j] = barrett_mod_q(t + ajl);
                a[j + len] = barrett_mod_q(zeta * (ajl - t + Q));
                j += 1;
            }
            start += 2 * len;
        }
        len <<= 1;
    }
    let mut j = 0;
    while j < 256 {
        a[j] = barrett_mod_q((a[j] as i32) * INV_128);
        j += 1;
    }
}

/// Pointwise multiplication in NTT domain (`c = a o b`).
pub fn basemul(a: &[i16; 256], b: &[i16; 256]) -> [i16; 256] {
    let mut c = [0i16; 256];
    let mut i = 0usize;
    while i < 128 {
        let gamma = ZETAS_BASEMUL[i] as i32;
        let a0 = a[2 * i] as i32;
        let a1 = a[2 * i + 1] as i32;
        let b0 = b[2 * i] as i32;
        let b1 = b[2 * i + 1] as i32;

        let t = barrett_mod_q(a1 * b1) as i32;
        c[2 * i] = barrett_mod_q(a0 * b0 + t * gamma);
        c[2 * i + 1] = barrett_mod_q(a0 * b1 + a1 * b0);
        i += 1;
    }
    c
}

/// Accumulates `dst[i] = (dst[i] + src[i]) mod q`.
#[inline(always)]
pub fn poly_add_assign(dst: &mut [i16; 256], src: &[i16; 256]) {
    let mut i = 0;
    while i < 256 {
        dst[i] = barrett_mod_q((dst[i] as i32) + (src[i] as i32));
        i += 1;
    }
}

/// Computes `dst[i] = (a[i] - b[i]) mod q`.
#[inline(always)]
pub fn poly_sub(a: &[i16; 256], b: &[i16; 256]) -> [i16; 256] {
    let mut out = [0i16; 256];
    let mut i = 0;
    while i < 256 {
        out[i] = barrett_mod_q((a[i] as i32) - (b[i] as i32) + Q);
        i += 1;
    }
    out
}
