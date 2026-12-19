// Reproducible workload examples, not a throughput guarantee.
use note_core::{Limits, Profile, decode, encode};
use note_interop::{from_aeon, from_film, to_film};
use std::hint::black_box;
use std::time::{Duration, Instant};

fn micros<T>(mut load: impl FnMut() -> T) -> f64 {
    drop(black_box(load()));
    let mut samples = [0.0; 7];
    for sample in &mut samples {
        let start = Instant::now();
        let mut count = 0;
        loop {
            drop(black_box(load()));
            count += 1;
            if start.elapsed() >= Duration::from_millis(25) {
                break;
            }
        }
        *sample = start.elapsed().as_secs_f64() * 1e6 / f64::from(count);
    }
    samples.sort_by(f64::total_cmp);
    samples[3]
}

fn measure(name: &str, source: &str) {
    let limits = Limits::default();
    let root = from_aeon(source, limits).unwrap();
    let fast = encode(&root, Profile::Performance, limits).unwrap();
    let small = encode(&root, Profile::Compact, limits).unwrap();
    let film = to_film(&root, limits).unwrap();
    assert_eq!(from_film(&film, limits).unwrap(), root);
    for file in [&fast, &small] {
        assert_eq!(decode(file, limits).unwrap().root, root);
    }
    let compile = micros(|| {
        let output = aeon_core::compile(black_box(source), Default::default());
        assert!(output.errors.is_empty());
        output
    });
    let import = micros(|| from_aeon(black_box(source), limits).unwrap());
    let read = |bytes: &[u8]| micros(|| decode(black_box(bytes), limits).unwrap());
    println!(
        "{name},{},{},{},{},{compile:.2},{import:.2},{:.2},{:.2}",
        source.len(),
        fast.len(),
        small.len(),
        film.len(),
        read(&fast),
        read(&small)
    );
}

fn main() {
    println!(
        "case,aeon_bytes,performance_bytes,compact_bytes,film_bytes,compile_us,import_us,performance_us,compact_us"
    );
    measure("scalar", "answer=42");
    for n in [1, 10, 100, 500] {
        let records = (0..n)
            .map(|i| format!(r#"{{id={i},city="Melbourne",active=true}}"#))
            .collect::<Vec<_>>()
            .join(",");
        measure(&format!("rows-{n}"), &format!("items=[{records}]"));
    }
    let numbers = (0..1000)
        .map(|i| (i * 7919 % 1000003).to_string())
        .collect::<Vec<_>>()
        .join(",");
    measure("numbers-1000", &format!("values=[{numbers}]"));
}
