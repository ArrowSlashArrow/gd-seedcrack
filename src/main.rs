use gdlib::{
    gdlevel::Level,
    gdobj::{
        GDObject, GDValue, Group,
        ids::{objects::TRIGGER_ADVANCED_RANDOM, properties::RANDOM_PROBABILITIES_LIST},
    },
    rand::{fast_rand_bits_norm, next_seed, next_seed_mut},
};

struct Criterion {
    // probabilities list
    plist: GDValue,
    // if none, any gruop is considered valid
    target_group: Option<Group>,
}

fn check_seed_advanced_random(seed: u64, probabilities: &GDValue) -> Option<Group> {
    let prob_list;
    if let GDValue::ProbabilitiesList(probs) = probabilities {
        prob_list = probs;
    } else {
        // Skip evaluation of an irrelevant value.
        return None;
    }

    // There are no probabilities to choose from.
    if prob_list.is_empty() {
        return None;
    }

    // If only one group can be triggered, then only that group may be activated.
    if prob_list.len() == 1 {
        return Some(Group::Regular(prob_list[0].0));
    }

    // Get total chance and threshold
    let total_chance: i32 = prob_list.iter().map(|(_, chance)| chance).sum();
    // threshold is in the range \[0, total_chance]
    let threshold = fast_rand_bits_norm(next_seed(seed)) * total_chance as f64;

    let mut cumulative_chance = 0;
    let mut chosen_group = prob_list.last().unwrap().0;

    // Iterate through all groups until the threshold is reached.
    // If the threshold is never reached, the last group is activated.
    for (group, chance) in prob_list.iter() {
        cumulative_chance += chance;
        if cumulative_chance as f64 >= threshold {
            chosen_group = *group;
            break;
        }
    }

    Some(Group::Regular(chosen_group))
}

fn main() {
    let level = Level::from_gmd("Chompstep.gmd").unwrap();
    // find adv random trigger
    let data = level.get_decrypted_data().unwrap();
    let mut adv_rands = data
        .objects
        .iter()
        .filter(|o| o.id == TRIGGER_ADVANCED_RANDOM)
        .collect::<Vec<&GDObject>>();

    // since seeds are modified by random triggers that are irrelevenant too,
    // we must take all triggers into account and sort them by their x-position.
    adv_rands.sort_by(|a, b| a.config.pos.0.partial_cmp(&b.config.pos.0).unwrap());

    println!("Found advrands:");
    for rand in adv_rands {
        let probabilities = rand.get_property(RANDOM_PROBABILITIES_LIST).unwrap();
        println!("{:?}: {probabilities:?}", rand.config.pos);
    }

    let criteria = vec![
        Criterion {
            plist: GDValue::from_prob_list(vec![(139, 10), (140, 10), (141, 10), (143, 10)]),
            target_group: None,
        },
        Criterion {
            plist: GDValue::from_prob_list(vec![(2, 50), (3, 50)]),
            target_group: Some(Group::from(3)),
        },
        Criterion {
            plist: GDValue::from_prob_list(vec![(121, 50), (123, 50)]),
            target_group: None,
        },
        Criterion {
            plist: GDValue::from_prob_list(vec![(2, 50), (5, 50)]),
            target_group: Some(Group::from(2)),
        },
    ];
    let mut seed = 5007;
    let mut clone = seed;

    loop {
        let mut success = true;
        clone = seed;
        for c in criteria.iter() {
            // println!(
            //     "Trying to fit criterion with target group {:?}",
            //     c.target_group
            // );
            let res = check_seed_advanced_random(clone, &c.plist).unwrap();
            next_seed_mut(&mut clone);
            // println!("Got {res:?} from {:?}", c.plist);

            if let Some(g) = c.target_group
                && g != res
            {
                success = false;
                break;
            }
        }

        if success {
            println!("Found seed: {seed}");
            break;
        }

        seed += 1;
    }
}
