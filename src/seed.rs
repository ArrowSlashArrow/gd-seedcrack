use std::iter::zip;

use gdlib::{
    cclocallevels::{
        gdlevel::GDLevel,
        gdobj::{
            ids::{objects::TRIGGER_ADVANCED_RANDOM, properties::RANDOM_PROBABILITIES_LIST},
            structs::{GDValue, Group},
        },
    },
    core::rand::{fast_rand_bits_norm, next_seed_mut},
};

#[repr(C)]
#[derive(Clone)]
pub struct Criterion {
    // probabilities list
    pub plist: Vec<(i16, i32)>,
    // if -1, any group is considered valid
    pub target_group: i16,
}

pub fn generate_criteria_from_gmd(gmd: &str, expected_groups: Vec<i16>) -> Vec<Criterion> {
    let level = GDLevel::from_gmd(gmd).expect("Unable to read level.");
    let mut objects = level.get_decrypted_data().unwrap().objects;

    // filter out all objects that are not advanced random triggers
    objects.retain(|o| o.id == TRIGGER_ADVANCED_RANDOM && o.config.pos.0 > 0.0);
    objects.sort_by(|a, b| a.config.pos.0.total_cmp(&b.config.pos.0));

    let criteria = zip(objects, expected_groups)
        .into_iter()
        .filter_map(|(obj, g)| match g {
            0 => None,
            n => Some(Criterion {
                plist: match obj.get_property(RANDOM_PROBABILITIES_LIST).unwrap() {
                    GDValue::ProbabilitiesList(p) => {
                        p.iter().map(|p| p.clone()).collect::<Vec<_>>()
                    }
                    _ => panic!("bad probabilities for object at {:?}", obj.config.pos),
                },
                target_group: n,
            }),
        })
        .collect::<Vec<_>>();

    criteria
}

pub fn crack_seed(seed: u64, criteria: &[Criterion]) -> bool {
    let mut seed_clone = seed;

    for criterion in criteria {
        if criterion.target_group != -1
            && !check_object(seed_clone, &criterion.plist, criterion.target_group)
        {
            return false;
        }

        next_seed_mut(&mut seed_clone);
    }

    true
}

fn check_object(seed: u64, probabilities: &Vec<(i16, i32)>, expected_group: i16) -> bool {
    match check_seed_advanced_random(seed, &probabilities) {
        Some(Group::Regular(g)) => g == expected_group,
        _ => false, // this should never be hit since all of the triggers have set groups
    }
}

// use check_seed_advanced_random from gdlib
pub fn check_seed_advanced_random(seed: u64, prob_list: &Vec<(i16, i32)>) -> Option<Group> {
    let total_chance: i32 = prob_list.iter().map(|(_, chance)| chance).sum();
    let accumulated_chance_threshold =
        (fast_rand_bits_norm(seed) as f32 * total_chance as f32) as i32;
    let mut buf_ptr = 0;

    if !prob_list.is_empty() {
        let mut accumulated_chance = prob_list[buf_ptr].1; // chance

        while !(accumulated_chance_threshold <= accumulated_chance) {
            buf_ptr += 1;
            accumulated_chance = accumulated_chance + prob_list[buf_ptr].1;
        }
        Some(Group::Regular(prob_list[buf_ptr].0))
    } else {
        None
    }
}
