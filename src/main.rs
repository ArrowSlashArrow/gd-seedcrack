use std::time::Instant;

// chance threshold is precomputed here
const CHANCE: u64 = (0.5 * 32767.0) as u64;

#[inline(always)]
fn next_seed(s: u64) -> u64 {
    s.wrapping_mul(214013).wrapping_add(2531011)
}

// true => activates the group for the given seed and chance
fn seed_check_iteration(s: &mut u64) -> bool {
    *s = next_seed(*s);
    let bits = (*s >> 16) & 0x7fff;
    bits < CHANCE // chance is computed as a u64
}

// example application: find a seed that will evaluate to true 10 times in a row.
fn truth_chain(n: i32, start_seed: u64, look_for: usize) -> Vec<u64> {
    // keeps track of original
    let mut seed = start_seed;
    // mutable seed copy for iterations
    let mut clone: u64 = seed;

    let mut found_seeds = Vec::with_capacity(look_for);
    while found_seeds.len() < look_for {
        let mut success = true;

        for _ in 0..n {
            success &= seed_check_iteration(&mut clone);
            if !success {
                break;
            }
        }

        if success {
            println!("Found candidate seed: {seed}");
            found_seeds.push(seed);
        }
        seed += 1;
        clone = seed;
    }

    return found_seeds;
}

fn main() {
    let n = 20;
    let count = 10;
    let start = Instant::now();
    println!("Attempting to find a chain of {n} group 1 activations in a row...");
    let seeds = truth_chain(n, 0, count);
    println!(
        "Found {count} seeds at for length {n} in {:.3}ms:\n{seeds:#?}",
        start.elapsed().as_micros() as f64 / 1000.0
    );
}

/*
 * developer's note
 *
 * there seems to be something weird going on with the advanced random trigger.
 * (the below text assumes an advanced triger setup with two groups with each chances)
 *
 * on certain seed combos, the seed will always produce some result
 * on certain other seed combos, the seed will always cause the trigger to spawn the other group.
 * i don't know why this happens, but this will be a pain in the ass for seed cracking
 * if i don't figure out why this is.
 *
 * after that, i will look into optimizing this code, since it can,
 * for example, use simd or avx512 for performance gains.
 */
