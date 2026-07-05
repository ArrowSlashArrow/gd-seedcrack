use std::{
    fmt::Write,
    time::{Duration, Instant},
};

use gdlib::core::rand::next_seed;

use crate::seed::{Criterion, crack_seed};

// \x1b[0K is there to clear anything left on the right of that line
pub const STATUS_TEMPLATE: &str = "
Checked seeds: [0] / [0.5] ([1]%)      \x1b[0K
Current seed:  [2]               \x1b[0K
Found seeds:   [2.4]             \x1b[0K
Seeds / sec:   [2.5]             \x1b[0K
Time spent checking: [3]         \x1b[0K
Estimated time left: [4]         \x1b[0K";

pub const FRAME_TIME: Duration = Duration::from_millis(30);

#[derive(Debug, Clone)]
pub struct AppInfo {
    pub curr_seed: u64,
    pub seed_count: u64,
    pub total_seed_count: u64,
    pub end_seed: u64,
    pub found_seeds: Vec<u64>,
    pub terminate_on_find: bool,
    pub start_time: Instant,
}

impl AppInfo {
    pub fn new(start_seed: u64, seed_count: u64, terminate_on_find: bool) -> Self {
        Self {
            curr_seed: start_seed,
            seed_count: 0,
            total_seed_count: seed_count,
            end_seed: start_seed + seed_count,
            found_seeds: vec![],
            terminate_on_find,
            start_time: Instant::now(),
        }
    }
    /// Run the seed checker on the CPU
    pub fn run_cpu(&mut self, criteria: &[Criterion], pass_once: bool) {
        // print it to make enough space on the tty to do so
        // otherwise the status will be written on top of previous text
        print!("{}", STATUS_TEMPLATE);
        let mut previous_status_update = Instant::now();

        // then try all of the seeds
        while self.curr_seed <= self.end_seed {
            if crack_seed(
                match pass_once {
                    false => self.curr_seed,
                    true => next_seed(self.curr_seed),
                },
                criteria,
            ) {
                self.found_seeds.push(self.curr_seed);
                if self.terminate_on_find {
                    return;
                }
            }

            self.curr_seed += 1;
            self.seed_count += 1;
            if previous_status_update.elapsed() > FRAME_TIME {
                previous_status_update = Instant::now();
                self.update_status();
            }
        }
    }

    pub fn update_status(&mut self) {
        // reset cursor to the top left of the status area
        let mut chars = STATUS_TEMPLATE.chars().collect::<Vec<_>>();
        chars.retain(|c| *c == '\n');

        let elapsed_time = self.start_time.elapsed().as_millis() as f64 / 1_000.0;
        let seed_progress = self.seed_count as f64 / self.total_seed_count as f64;

        print!("\x1b[{}F", chars.len());
        print!(
            "{}",
            STATUS_TEMPLATE
                .replace("[0]", &int_commas(self.seed_count))
                .replace("[0.5]", &int_commas(self.total_seed_count))
                .replace("[1]", &format!("{:.2}", seed_progress as f64 * 100.0))
                .replace("[2]", &self.curr_seed.to_string())
                .replace("[2.4]", &self.found_seeds.len().to_string())
                .replace(
                    "[2.5]",
                    &int_commas((self.seed_count as f64 / elapsed_time) as u64)
                )
                .replace("[3]", &display_time(elapsed_time))
                .replace(
                    "[4]",
                    &display_time(f64::max(0.0, (elapsed_time / seed_progress) - elapsed_time))
                )
        );
    }
}

fn display_time(secs: f64) -> String {
    let mut time_str = String::with_capacity(32);

    let ms = (secs * 1000.0 % 1000.0).floor() as i32;
    let seconds = secs as i32 % 60;
    let minutes = (secs / 60.0).floor() as i32 % 60;
    let hours = (secs / 3600.0).floor() as i32 % 24;
    let days = (secs / 86400.0).floor() as i32;

    if days > 0 {
        write!(time_str, "{days:0>2}:").unwrap();
    }

    if hours > 0 || days > 0 {
        write!(time_str, "{hours:0>2}:").unwrap();
    }

    write!(time_str, "{minutes:0>2}:{seconds:0>2}.{ms:0>3}").unwrap();

    time_str
}

fn int_commas(i: u64) -> String {
    i.to_string()
        .as_bytes()
        .rchunks(3)
        .rev()
        .map(std::str::from_utf8)
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
        .join(",")
}
