//! `cargo run --release -p grafium-handwriting --example page -- <model dir> <page.png>`
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (dir, image) = (&args[1], &args[2]);
    let t = Instant::now();
    let (manifest, mut model) = grafium_handwriting::load(std::path::Path::new(dir)).unwrap();
    eprintln!("loaded {} in {:?}", manifest.name, t.elapsed());
    let page = grafium_handwriting::GrayImage::from_png(&std::fs::read(image).unwrap()).unwrap();
    let t = Instant::now();
    let lines = grafium_handwriting::recognize_page(&mut *model, &page, |d, n| { eprintln!("  {d}/{n} {:?}", t.elapsed()); true }).unwrap();
    for l in lines {
        println!("{}", l.text);
    }
}
