use criterion::{Criterion, criterion_group, criterion_main};
use fumi_core::{fingerprint, sort_natural};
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

    // A 50 MB book.
    let book: Vec<u8> = (0..50_000_000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    c.bench_function("fingerprint 50 MB", |b| {
        b.iter(|| fingerprint(black_box(&book)))
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
