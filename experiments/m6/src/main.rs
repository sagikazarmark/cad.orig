use m6::{campaign::*, document::read};
use std::{env, fs, path::Path};
fn main() {
    let args: Vec<_> = env::args().collect();
    let load = |s: &str| fs::read_to_string(s).unwrap();
    match args[1].as_str() {
        "probe" => println!("{}", m6::probes()),
        "cold" => println!("{}", m6::cold().len()),
        "reopen" => fs::write(&args[3], first(&load(&args[2]))).unwrap(),
        "check" => match read(&load(&args[2])) {
            Ok(d) => println!("{}", serde_json::to_string_pretty(&d).unwrap()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        },
        "bench" => {
            let d = read(&load(&args[2])).unwrap();
            let dir = Path::new(&args[3]);
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("base.json"), serde_json::to_vec(&d).unwrap()).unwrap();
            fs::write(dir.join("edited.json"), saved(&d)).unwrap();
            let rows = samples(&d, args[4].parse().unwrap(), |name, data| {
                fs::write(dir.join(name), data).unwrap()
            });
            let status = load("/proc/self/status");
            let mem: Vec<_> = status
                .lines()
                .filter(|s| s.starts_with("VmRSS:") || s.starts_with("VmHWM:"))
                .collect();
            println!("{}", serde_json::json!({"rows":rows,"memory":mem}));
        }
        _ => panic!("expected probe|cold|check FILE|reopen FILE STL|bench FILE DIR N"),
    }
}
