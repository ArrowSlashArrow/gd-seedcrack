use std::iter::zip;

use gdlib::{
    cclocallevels::{
        gdlevel::GDLevel,
        gdobj::{
            ids::{objects::TRIGGER_ADVANCED_RANDOM, properties::RANDOM_PROBABILITIES_LIST},
            structs::{GDValue, Group},
        },
    },
    core::rand::{check_seed_advanced_random, next_seed_mut},
};

pub struct Criterion {
    // probabilities list
    pub plist: GDValue,
    // if none, any group is considered valid
    pub target_group: Option<Group>,
}

pub fn generate_criteria_from_gmd(gmd: &str, expected_groups: Vec<i16>) -> Vec<Criterion> {
    let level = GDLevel::from_gmd(gmd).unwrap();
    let mut objects = level.get_decrypted_data().unwrap().objects;

    // filter out all objects that are not advanced random triggers
    objects.retain(|o| o.id == TRIGGER_ADVANCED_RANDOM && o.config.pos.0 > 0.0);
    objects.sort_by(|a, b| a.config.pos.0.total_cmp(&b.config.pos.0));

    let criteria = zip(objects, expected_groups)
        .into_iter()
        .filter_map(|(obj, g)| match g {
            0 => None,
            n => Some(Criterion {
                plist: obj.get_property(RANDOM_PROBABILITIES_LIST).unwrap(),
                target_group: match n {
                    -1 => None,
                    m => Some(Group::Parent(m)),
                },
            }),
        })
        .collect::<Vec<_>>();

    criteria
}

pub fn crack_seed(seed: u64, criteria: &[Criterion]) -> bool {
    let mut seed_clone = seed;

    for criterion in criteria {
        if let Some(g) = criterion.target_group
            && !check_object(seed_clone, &criterion.plist, g.id())
        {
            return false;
        }

        next_seed_mut(&mut seed_clone);
    }

    true
}

fn check_object(seed: u64, probabilities: &GDValue, expected_group: i16) -> bool {
    match check_seed_advanced_random(seed, &probabilities) {
        Some(Group::Regular(g)) => g == expected_group,
        _ => false, // this should never be hit since all of the triggers have set groups
    }
}
