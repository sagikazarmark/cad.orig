use packing55::*;
fn main() {
    #[cfg(feature = "portfolio")]
    if cfg!(feature = "portfolio") {
        portfolio::campaign();
        return;
    }
    if cfg!(feature = "trace") {
        assert_eq!(replay(), 68);
        return;
    }
    println!("case\tmethod\tmedian_us\tp95_us\tplates\tmissing\tmm2\tbounds_mm");
    for c in cases() {
        for m in methods() {
            let a = run(&c, m, true);
            let mut times = [0.; 50];
            for t in &mut times {
                let start = std::time::Instant::now();
                let b = run(&c, m, false);
                *t = start.elapsed().as_secs_f64() * 1e6;
                assert_eq!(a, b);
            }
            times.sort_by(f64::total_cmp);
            println!(
                "{}\t{m:?}\t{:.2}\t{:.2}\t{}",
                c.name,
                (times[24] + times[25]) / 2.,
                times[47],
                describe(&c, &a)
            );
        }
    }
}
