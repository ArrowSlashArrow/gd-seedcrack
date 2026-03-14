fn next_seed(s: u64) -> u64 {
    s.wrapping_mul(214013).wrapping_add(2531011)
}

fn will_rand_activate_group1(s: &mut u64, chance: f64) -> bool {
    *s = next_seed(*s);
    let bits = (*s >> 16) & 0x7fff;
    let coef = bits as f64 / 32767.0;

    coef < chance
}

fn log_res(res: bool, seed: u64, chance: f64, long: bool) {
    if long {
        println!(
            "Seed {seed} will {}activate the group with a chance of {:.2}%.",
            if res { "" } else { "not " },
            chance * 100.0
        )
    } else {
        if res { println!("yes") } else { println!("no") }
    }
}

fn main() {
    let mut seed: u64 = 1;
    let chance = 0.5;

    for _ in 0..20 {
        let act = will_rand_activate_group1(&mut seed, chance);
        log_res(act, seed, chance, false);
    }
}
