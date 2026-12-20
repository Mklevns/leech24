#!/usr/bin/env python3
"""
Experimental model-based Decryption Failure Rate (DFR) Estimator for LEECH-24-768
(ML-KEM-768: k=3, n=256, q=3329, eta1=eta2=2).

Convolves the exact discrete distributions of CBD_2 and (d_u, d_v) rounding errors,
then computes the Chernoff / Cramer tail bound on Pr[||n_e||_2 >= r_pack] across
10 Leech blocks (union bound: +log2(10) bits).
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

def estimate_dfr(du, dv, r_pack):
    cbd = cbd2_dist()
    cu = compress_error_dist(du)
    cv = compress_error_dist(dv)

    p_cbd_cbd = prod_dist(cbd, cbd)
    p_cbd_cu = prod_dist(cbd, cu)

    def var(dist):
        return sum(k * k * p for k, p in dist.items())

    total_var = 1536 * var(p_cbd_cbd) + var(cbd) + var(cv) + 768 * var(p_cbd_cu)
    sigma = math.sqrt(total_var)

    d_term1 = pow_conv(p_cbd_cbd, 1536)
    d_term2 = pow_conv(p_cbd_cu, 768)
    d_1d = conv_dist(conv_dist(d_term1, d_term2), conv_dist(cbd, cv))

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

    return sigma, best_log2_p, best_log2_p + math.log2(10.0)

if __name__ == "__main__":
    r_pack_q8 = (Q / 8.0) * math.sqrt(32.0) / 2.0
    print(f"=== LEECH-24-768 Analytical DFR Estimator (q = {Q}, r_pack(q/8) = {r_pack_q8:.2f}) ===")
    print("Model estimates only. No validated implementation failure bounds.\n")
    print(f"{'Variant':<26} | {'ct (B)':>6} | {'sigma':>6} | {'E[||n||]':>8} | {'1-block':>10} | {'10-block KEM':>12}")
    print("-" * 84)
    for name, du, dv, ct in [
        ("LEECH-24-768 (du=10,dv=4)", 10, 4, 1080),
        ("LEECH-24-768-A (du=9,dv=4)", 9, 4, 984),
        ("LEECH-24-768-B (du=9,dv=5)", 9, 5, 1014),
    ]:
        sig, b_log2, k_log2 = estimate_dfr(du, dv, r_pack_q8)
        print(f"{name:<26} | {ct:>6} | {sig:>6.2f} | {math.sqrt(24)*sig:>8.1f} | 2^{b_log2:>7.1f} | 2^{k_log2:>9.1f}")
