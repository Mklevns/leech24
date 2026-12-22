#!/usr/bin/env python3
"""
Experimental model-based Decryption Failure Rate (DFR) Estimator for LEECH-24-768
(ML-KEM-768: k=3, n=256, q=3329, eta1=eta2=2).

Convolves the exact discrete distributions of CBD_2 and (d_u, d_v) rounding errors
into the distribution of one noise coefficient, then reports two per-block estimates,
summed over the variant's Leech blocks:

1. Packing radius: a Chernoff / Cramer bound on Pr[||n||_2 >= r_pack]. Any noise inside
   the packing radius decodes correctly, but this bound is loose.
2. Minimal vectors: a union bound over the 196,560 minimal vectors of the Leech lattice,
   Pr[<n, v> > |v|^2 / 2] for each type. It is the usual nearest-point decoding estimate
   and ignores the much rarer events past non-minimal Voronoi-relevant vectors.

Both treat coefficients as independent. Coefficients of one block share the secret, so
this is a heuristic, not a proven bound. The baseline row uses the same noise model with
one bit per coefficient: Pr[|n| > q / 4] summed over 256 coefficients.
"""

import math
import numpy as np

Q = 3329

def cbd2_dist():
    return {-2: 1/16, -1: 4/16, 0: 6/16, 1: 4/16, 2: 1/16}

def compress_error_dist(d):
    counts = {}
    for x in range(Q):
        y = ((x << d) + Q // 2) // Q % (1 << d)
        x_hat = (y * Q + (1 << (d - 1))) >> d
        err = (x_hat - x) % Q
        if err > Q // 2:
            err -= Q
        counts[err] = counts.get(err, 0) + 1
    return {k: v / Q for k, v in counts.items()}

def prod_dist(d1, d2):
    out = {}
    for k1, p1 in d1.items():
        for k2, p2 in d2.items():
            out[k1 * k2] = out.get(k1 * k2, 0.0) + p1 * p2
    return out

def conv_dist(d1, d2):
    min1, max1 = min(d1), max(d1)
    min2, max2 = min(d2), max(d2)
    a1 = np.zeros(max1 - min1 + 1)
    for k, p in d1.items():
        a1[k - min1] = p
    a2 = np.zeros(max2 - min2 + 1)
    for k, p in d2.items():
        a2[k - min2] = p
    c = np.convolve(a1, a2)
    off = min1 + min2
    return {i + off: float(p) for i, p in enumerate(c) if p > 1e-300}

def pow_conv(d, n):
    res = {0: 1.0}
    base = d
    while n > 0:
        if n & 1:
            res = conv_dist(res, base)
        n >>= 1
        if n > 0:
            base = conv_dist(base, base)
    return res

def coefficient_dist(du, dv):
    """Distribution of one coefficient of e^T r - s^T (e1 + cu) + e2 + cv."""
    cbd = cbd2_dist()
    cu = compress_error_dist(du)
    cv = compress_error_dist(dv)
    d_term1 = pow_conv(prod_dist(cbd, cbd), 1536)
    d_term2 = pow_conv(prod_dist(cbd, cu), 768)
    return conv_dist(conv_dist(d_term1, d_term2), conv_dist(cbd, cv))


def scale_dist(d, a):
    return {a * k: p for k, p in d.items()}


def tail(d, threshold):
    """Pr[X > threshold]."""
    return sum(p for k, p in d.items() if k > threshold)


def log2_or_neg_inf(x):
    return math.log2(x) if x > 0 else float("-inf")


def minimal_vector_union_log2(d_1d):
    """Union bound over the minimal vectors of (q / 8) * sqrt(8) Lambda_24, per block.

    Type (+-4, +-4, 0^22): 1,104 vectors, error when n_i + n_j > q / 2.
    Type (+-2^8, 0^16) on an octad: 97,152 vectors, error when a sum of 8 exceeds q.
    Type (-+3, +-1^23): 98,304 vectors, error when 3 n_i + a sum of 23 exceeds 2 q.
    The noise distribution is symmetric, so signs do not matter.
    """
    t1 = tail(pow_conv(d_1d, 2), Q / 2)
    t2 = tail(pow_conv(d_1d, 8), Q)
    t3 = tail(conv_dist(scale_dist(d_1d, 3), pow_conv(d_1d, 23)), 2 * Q)
    return log2_or_neg_inf(1104 * t1 + 97152 * t2 + 98304 * t3)


def baseline_bit_log2(d_1d):
    """ML-KEM: one bit per coefficient fails when |n| > q / 4, over 256 coefficients."""
    p = sum(pr for k, pr in d_1d.items() if abs(k) > Q / 4)
    return log2_or_neg_inf(256 * p)


def packing_radius_log2(d_1d, r_pack):
    """Chernoff bound on Pr[||n||_2 >= r_pack] for one 24-coordinate block."""
    xs = np.array(list(d_1d.keys()), dtype=np.float64)
    ps = np.array(list(d_1d.values()), dtype=np.float64)
    x2 = xs * xs
    R2 = r_pack * r_pack

    best_log2_p = 0.0
    t_max = 600.0 / float(np.max(x2))
    for t in np.geomspace(1e-9, t_max, 500):
        exponents = t * x2
        m = np.max(exponents)
        mgf_log = m + math.log(float(np.sum(ps * np.exp(exponents - m))))
        log2_p = (24.0 * mgf_log - t * R2) / math.log(2.0)
        if log2_p < best_log2_p:
            best_log2_p = log2_p

    return best_log2_p


def sigma(d_1d):
    return math.sqrt(sum(k * k * p for k, p in d_1d.items()))


# (name, du, dv, ciphertext bytes, Leech blocks); blocks = 0 marks the 1-bit baseline.
ROWS = [
    ("ML-KEM-768 baseline (du=10,dv=4)", 10, 4, 1088, 0),
    ("LEECH-24-768-A (du=9,dv=5,8 blk)", 9, 5, 984, 8),
    ("LEECH-24-768-B (du=9,dv=5,10 blk)", 9, 5, 1014, 10),
    ("v0.2.0 A (du=9,dv=4,10 blk)", 9, 4, 984, 10),
]

if __name__ == "__main__":
    r_pack_q8 = (Q / 8.0) * math.sqrt(32.0) / 2.0
    print(f"=== LEECH-24-768 Analytical DFR Estimator (q = {Q}, r_pack(q/8) = {r_pack_q8:.2f}) ===")
    print("Model estimates only, assuming independent coefficients. No validated failure bounds.\n")
    print(f"{'Variant':<34} | {'ct (B)':>6} | {'sigma':>6} | {'packing radius':>14} | {'minimal vectors':>15}")
    print("-" * 87)
    dists = {}
    for name, du, dv, ct, blocks in ROWS:
        d_1d = dists.setdefault((du, dv), coefficient_dist(du, dv))
        if blocks == 0:
            union = f"2^{baseline_bit_log2(d_1d):>7.1f}"
            packing = "n/a"
        else:
            extra = math.log2(blocks)
            union = f"2^{minimal_vector_union_log2(d_1d) + extra:>7.1f}"
            packing = f"2^{packing_radius_log2(d_1d, r_pack_q8) + extra:>7.1f}"
        print(f"{name:<34} | {ct:>6} | {sigma(d_1d):>6.2f} | {packing:>14} | {union:>15}")
