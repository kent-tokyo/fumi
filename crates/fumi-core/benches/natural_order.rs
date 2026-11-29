use criterion::{Criterion, criterion_group, criterion_main};
use fumi_core::sort_natural;
use std::hint::black_box;

fn bench(c: &mut Criterion) {
    // A 1,000-page comic with unpadded names, shuffled deterministically.
    let mut names: Vec<String> = (1..=1000).map(|i| format!("vol01/page{i}.jpg")).collect();
    names.reverse();
    c.bench_function("sort_natural 1000 pages", |b| {
        b.iter(|| {
            let mut v = names.clone();
            sort_natural(black_box(&mut v));
            v
        })
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
