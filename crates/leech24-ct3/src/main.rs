use dudect_bencher::{ctbench_main, BenchRng, Class, CtRunner};
use leech24_core::codec::LEECH_BASIS_MOD16;
use leech24_core::{decode_l24_torus_16q, MLKEM_Q};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};

const Q: i64 = MLKEM_Q;
const PERIOD: i64 = 16 * Q;

static BATCH_SEED: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

struct LocalRng(u64);
impl LocalRng {
    fn new() -> Self {
        let s = BATCH_SEED.fetch_add(0xBF58_476D_1CE4_E5B9, Ordering::Relaxed);
        Self(s)
    }
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn range(&mut self, bound: i64) -> i64 {
        (self.next_u64() % (bound as u64)) as i64
    }
    fn next_bool(&mut self) -> bool {
        (self.next_u64() & 1) == 1
    }
}

fn random_l24_mod16(rng: &mut LocalRng) -> [i64; 24] {
    let mut u = [0i64; 24];
    for x in u.iter_mut() {
        *x = rng.range(16);
    }
    let mut lam = [0i64; 24];
    for col in 0..24 {
        let mut acc = 0i64;
        for row in 0..24 {
            acc += u[row] * (LEECH_BASIS_MOD16[row][col] as i64);
        }
        lam[col] = acc & 15;
    }
    lam
}

fn gen_random_input(rng: &mut LocalRng) -> [i64; 24] {
    let mut y = [0i64; 24];
    for x in y.iter_mut() {
        *x = rng.range(PERIOD);
    }
    y
}

fn gen_adversarial_tie_input(rng: &mut LocalRng) -> [i64; 24] {
    let mut base = [0i64; 24];
    if rng.next_bool() {
        // Voronoi facet midpoint of minimal vector (4, 4, 0..0): dist^2 = 8*q^2
        base[0] = 2 * Q;
        base[1] = 2 * Q;
    } else {
        // Deep hole of L_24: dist^2 = 16*q^2
        base[0] = 4 * Q;
    }
    let lam = random_l24_mod16(rng);
    let mut y = [0i64; 24];
    for i in 0..24 {
        y[i] = (base[i] + Q * lam[i]).rem_euclid(PERIOD);
    }
    y
}

fn ct3_decode_l24_torus(runner: &mut CtRunner, _rng: &mut BenchRng) {
    const BATCH_SIZE: usize = 2_000;
    let mut rng = LocalRng::new();
    let mut inputs = Vec::with_capacity(BATCH_SIZE);
    let mut classes = Vec::with_capacity(BATCH_SIZE);

    for _ in 0..BATCH_SIZE {
        if rng.next_bool() {
            inputs.push(gen_random_input(&mut rng));
            classes.push(Class::Left);
        } else {
            inputs.push(gen_adversarial_tie_input(&mut rng));
            classes.push(Class::Right);
        }
    }

    for (class, input) in classes.into_iter().zip(inputs.into_iter()) {
        runner.run_one(class, || {
            let res = decode_l24_torus_16q(black_box(&input), black_box(Q));
            black_box(res.dist_sq);
        });
    }
}

ctbench_main!(ct3_decode_l24_torus);