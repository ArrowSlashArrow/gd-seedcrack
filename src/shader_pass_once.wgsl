@group(0) @binding(0) var<storage, read> criteria: array<Criterion>;
@group(0) @binding(1) var<storage, read_write> output: array<i32>;
@group(0) @binding(2) var<storage, read> params: array<U64>;
@group(0) @binding(3) var<storage, read_write> found_count: atomic<u32>;

const LCG_MULTIPLIER = U64(0, 214013);
const LCG_CONSTANT = U64(0, 2531011);

struct Prob {
    group: i32,
    chance: i32}

struct Criterion {
    plist: array<Prob, 4>,
    plist_len: u32,
    target_group: i32,
}

struct U64 {
    hi: u32,
    lo: u32,
}

fn add_u64(a: U64, b: U64) -> U64 {
    let lo = a.lo + b.lo;
    let carry = select(0u, 1u, lo < a.lo);
    let hi = a.hi + b.hi + carry;
    return U64(hi, lo);
}

fn mul32x32_64(a: u32, b: u32) -> U64 {
    let a_lo = a & 0xFFFFu;
    let a_hi = a >> 16u;
    let b_lo = b & 0xFFFFu;
    let b_hi = b >> 16u;

    let lo_lo = a_lo * b_lo;
    let lo_hi = a_lo * b_hi;
    let hi_lo = a_hi * b_lo;
    let hi_hi = a_hi * b_hi;

    let mid = lo_hi + hi_lo + (lo_lo >> 16u);
    let lo = (lo_lo & 0xFFFFu) | (mid << 16u);
    let hi = hi_hi + (mid >> 16u);

    return U64(hi, lo);
}

fn mul_u64(a: U64, b: U64) -> U64 {
    let ll = mul32x32_64(a.lo, b.lo);   // full 64-bit product of low words
    let cross = a.hi * b.lo + a.lo * b.hi;   // only the low 32 bits of this matter

    let hi = ll.hi + cross;
    return U64(hi, ll.lo);
}

fn crack_seed(seed: U64) -> bool {
    var seed_clone = seed;

    var index = 0u;
    while index < arrayLength(&criteria) {
        seed_clone = next_seed(seed_clone);
        if criteria[index].target_group != -1
            && !check_object(seed_clone, index) {
            return false;
        }

        index = index + 1;
    }
    return true;
}

fn next_seed(seed: U64) -> U64 {
    return add_u64(mul_u64(seed, LCG_MULTIPLIER), LCG_CONSTANT);
}

fn check_object(seed: U64, criterion_index: u32) -> bool {
    let g = check_seed_advanced_random(seed, criterion_index);
    return g == criteria[criterion_index].target_group;
}

fn check_seed_advanced_random(seed: U64, c_index: u32) -> i32 {
    let prob_list = criteria[c_index].plist;
    if criteria[c_index].plist_len == 0 {
        return -1;
    }
    var total_chance: i32 = 0;
    var index: u32 = 0u;
    while index < criteria[c_index].plist_len {
        total_chance += prob_list[index].chance;
        index += 1;
    }

    let accumulated_chance_threshold = i32(fast_rand_bits_norm(seed) * f32(total_chance));
    var buf_ptr = 0;

    var accumulated_chance = prob_list[buf_ptr].chance;

    while !(accumulated_chance_threshold <= accumulated_chance) {
        buf_ptr += 1;
        accumulated_chance = accumulated_chance + prob_list[buf_ptr].chance;
    }
    return prob_list[buf_ptr].group;
}

fn fast_rand_bits_norm(seed: U64) -> f32 {
    let bits = (seed.lo >> 16u) & 0x7fffu;
    return f32(bits) / 32767.0;
}

@compute @workgroup_size(256)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    // seed is base + id.x
    let seed = add_u64(params[0], U64(0, i));
    if crack_seed(next_seed(seed)) {
        let slot = atomicAdd(&found_count, 1u);
        output[slot] = i32(id.x);
    }
}