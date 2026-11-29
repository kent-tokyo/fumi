use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use std::hint::black_box;

fn bench(c: &mut Criterion) {
    // ~1 MB of typical Aozora markup (a long novel is 0.5–2 MB).
    let para = "　｜吾輩《わがはい》は猫である。名前はまだ無い。どこで生れたかとんと見当《けんとう》がつかぬ［＃「見当」に傍点］。\n";
    let mut text = String::from("吾輩は猫である\n夏目漱石\n\n");
    while text.len() < 1 << 20 {
        text.push_str(para);
        if text.len() % 50_000 < para.len() {
            text.push_str("［＃改ページ］\n［＃「章」は大見出し］\n");
        }
    }
    let mut g = c.benchmark_group("aozora");
    g.throughput(Throughput::Bytes(text.len() as u64));
    g.bench_function("parse_text 1MB", |b| {
        b.iter(|| fumi_aozora::parse_text(black_box(&text)))
    });
    g.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
