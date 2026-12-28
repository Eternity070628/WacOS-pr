use std::io::Write;
use std::sync::OnceLock;
use std::sync::atomic::{Ordering, AtomicU64};
fn agora_ft() -> u64 {
    116444736000000000 + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64 / 100
}
fn main() {
    let path = std::env::args().nth(1).unwrap();
    FILE.set(path.clone()).unwrap();
    let root = std::env::args().nth(2).unwrap();
    let mut ix = Index::default();
    add_node(&mut ix, ROOT, &root, true, agora_ft());
    add_node(&mut ix, 0, "qa1504.txt", false, agora_ft());
    for i in 0..900000 {
        add_node(&mut ix, 0, &format!("sample{i:06}.txt"), false, agora_ft());
    }
    ULTIMA_COMPLETA.store(agora_ft(), Ordering::Relaxed);
    save(&ix);
    grava_vivo();
    println!("B73 fixture {} nodes, {} bytes", ix.nodes.len(), std::fs::metadata(path).unwrap().len());
}