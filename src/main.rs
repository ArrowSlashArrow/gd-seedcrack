fn next_seed(s: u64) -> u64 {
    s.wrapping_mul(214013).wrapping_add(2531011)
}

// true => activates the group for the given seed and chance
fn seed_check_iteration(s: &mut u64, chance: f64) -> bool {
    *s = next_seed(*s);
    let bits = (*s >> 16) & 0x7fff;

    // compute using integers to mitigate edge cases caused by float implementation differences
    // let coef = bits as f32 / 32767.0f32;
    // coef < chance
    bits < (chance * 32767.0) as u64
}

// example application: find a seed that will evaluate to true 10 times in a row.
fn truth_chain(n: i32, start_seed: u64) -> u64 {
    // mutable seed copy
    let mut seed: u64 = start_seed;
    // keeps track of original
    let mut clone = seed;
    let ch = 0.5;

    // while clone < 20_000_000 {
    loop {
        let mut success = true;

        for _ in 0..n {
            // bitwise and used for branchless code
            // very fast since we are doing simple arithmetic in each iteration
            success &= seed_check_iteration(&mut seed, ch);
        }

        if success {
            // println!("Found candidate seed: {clone}");
            break;
        }
        clone += 1;
        seed = clone;
    }

    return clone;
}

fn main() {
    let n = 20;
    println!("Attempting to find a chain of {n} group 1 activations in a row...");
    let seed = truth_chain(n, 0);
    println!("Found one at seed {seed}.")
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
