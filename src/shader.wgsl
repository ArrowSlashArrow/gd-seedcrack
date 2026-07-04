struct Prob {
    group: i32,
    chance: i32
}

struct Criterion {
    plist: array<Prob, 4>,
    plist_len: u32,
    target_group: i32,
}

struct Params {
    start_seed_hi: u32,
    start_seed_lo: u32,
}

@group(0) @binding(0) var<storage, read> input: array<Criterion>;
@group(0) @binding(1) var<storage, read_write> output: array<u32>;
@group(0) @binding(2) var<storage, read> params: array<Params>;

@compute @workgroup_size(256)
fn check_seed(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;

    if (i == 500) {
        output[i] = i;
    } else {
        output[i] = 0;
    }
}