use std::{fs, path::Path};

use crate::{appinfo::AppInfo, seed::generate_criteria_from_gmd};

use clap::Parser;
use gdlib::cclocallevels::{
    gdlevel::GDLevel,
    gdobj::{
        ids::{objects::TRIGGER_ADVANCED_RANDOM, properties::RANDOM_PROBABILITIES_LIST},
        structs::GDValue,
    },
};
use serde::Deserialize;

pub mod appinfo;
pub mod gpu;
pub mod seed;

#[derive(Parser, Debug)]
#[command(version, about)]
/// A program to crack the seed for a GD Level.
struct Args {
    /// Path to the level config file which contains the path to the level .gmd and the criteria
    level_cfg: String,

    #[arg(short, long, default_value_t = 0)]
    /// Starting seed to check.
    start_seed: u64,

    #[arg(short, long, default_value_t = 1000000)]
    /// How many seeds to check in total.
    check_seeds: u64,

    #[arg(short, long, default_value_t = false)]
    /// Immediately returns a seed when one is found. Otherwise, all seeds are checked.
    terminate_on_find: bool,

    #[arg(short, long, default_value_t = false)]
    /// Uses the GPU for faster seed cracking.
    gpu: bool,

    #[arg(short, long, default_value_t = false)]
    /// Display info about the level. Useful for finding seed cracking criteria.
    info: bool,

    #[arg(short, long, default_value_t = -1)]
    /// Number of criteria to use for the search. When -1, all criteria will be used.
    /// When greater than -1, criteria up to the index of this value will be used.
    num_criteria: i32,

    #[arg(short, long, default_value_t = 0)]
    /// Number of workgroups to use in GPU mode. Defaults to using the GPU's upper limit.
    workgroups: u32,

    #[arg(short, long, default_value_t = false)]
    /// Pass seed through LCG once before sending to seed cracker
    pass_once: bool,
}

#[derive(Deserialize)]
struct LevelConfig {
    criteria: Vec<i16>,
    level: String,
}

fn main() {
    let args = Args::parse();
    let cfg: LevelConfig = serde_json::from_slice(&fs::read(&args.level_cfg).unwrap()[..]).unwrap();

    if args.info {
        print_level_info(&cfg.level);
        return;
    }

    let level_path = Path::new(&args.level_cfg)
        .parent()
        .unwrap()
        .join(&Path::new(&cfg.level));

    // println!("level path: {level_path:?}");

    let criteria = generate_criteria_from_gmd(&level_path.to_string_lossy(), cfg.criteria);

    let mut appinfo = AppInfo::new(args.start_seed, args.check_seeds, args.terminate_on_find);
    let criteria_slice = match args.num_criteria {
        -1 => &criteria[..],
        n if n > -1 && (n as usize) < criteria.len() => &criteria[..(n as usize + 1)],
        _ => panic!("Invalid number of criteria!"),
    };

    if args.gpu {
        if let Err(e) = appinfo.run_gpu(criteria_slice, args.workgroups, args.pass_once) {
            println!("{e}");
            return;
        }
    } else {
        appinfo.run_cpu(criteria_slice, args.pass_once);
    }

    appinfo.update_status();

    println!("Found seeds: {:?}", appinfo.found_seeds);
}

fn print_level_info(level: &String) {
    let level = GDLevel::from_gmd(level);
    if let Err(e) = level {
        println!("Couldn't read level! {e}");
        return;
    }
    let mut l = level.unwrap();
    l.decrypt_level_data().unwrap();

    let objs = l.get_objects_mut().unwrap();
    objs.retain(|o| o.id == TRIGGER_ADVANCED_RANDOM && o.config.pos.0 > 0.0);
    objs.sort_by(|a, b| a.config.pos.0.total_cmp(&b.config.pos.0));

    for obj in objs {
        let plist = match obj.get_property(RANDOM_PROBABILITIES_LIST) {
            Some(GDValue::ProbabilitiesList(p)) => p
                .iter()
                .map(|(g, c)| format!("group {g} with {c} chance"))
                .collect::<Vec<_>>()
                .join(", "),
            _ => "[None]".to_string(),
        };
        println!(
            "Found adv rand trigger @ {:?} with chances: {plist}",
            obj.config.pos,
        )
    }
}
