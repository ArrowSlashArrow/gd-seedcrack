use crate::{
    appinfo::{AppInfo, STATUS_TEMPLATE},
    seed::generate_criteria_from_gmd,
};

pub mod appinfo;
pub mod seed;

fn main() {
    // the group we want spawned for each trigger
    // -1: any group is fine
    // 0: ignore this trigger because it never triggers
    let criteria = generate_criteria_from_gmd(
        "Chompstep.gmd",
        vec![
            // important note on index 3: even though it updates the seed, leaving it at 0 and not -1
            // produces correct results. this is black magic at its finest as this goes against all logic.
            2, 0, 2, 0, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 0, 2, 2, 2, 2, 2,
            2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
        ],
    );
    println!("{}", STATUS_TEMPLATE);
    let mut appinfo = AppInfo::new(145_000_000_000, 100_000_000_000, true);
    appinfo.run(&criteria[..36]);
    appinfo.update_status();

    println!("Found seeds: {:?}", appinfo.found_seeds);
}
