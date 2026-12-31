//! Reads a RocksDB folder read-only and describes its keys and values.
//! Usage: ai-data-probe <db-dir> <log-dir> [keys.tsv]
use rocksdb::{IteratorMode, Options, DB};
use std::collections::BTreeMap;
use std::io::Write;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn printable(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| if b.is_ascii_graphic() { b as char } else { '.' }).collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let (dir, log_dir) = (&args[1], &args[2]);
    let mut opts = Options::default();
    opts.create_if_missing(false);
    if log_dir != "-" { opts.set_db_log_dir(log_dir); }

    println!("column families: {:?}", DB::list_cf(&opts, dir)?);
    let db = DB::open_for_read_only(&opts, dir, false)?;
    let mut out = match args.get(3) {
        Some(p) => Some(std::io::BufWriter::new(std::fs::File::create(p)?)),
        None => None,
    };

    // shape of key -> (count, value bytes); start of value -> (count, value bytes)
    let mut keys: BTreeMap<(usize, String), (u64, u64)> = BTreeMap::new();
    let mut magics: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let (mut n, mut total) = (0u64, 0u64);
    for item in db.iterator(IteratorMode::Start) {
        let (k, v) = item?;
        let len = v.len() as u64;
        n += 1;
        total += len;
        let shape: String = printable(&k)
            .chars()
            .map(|c| if c.is_ascii_hexdigit() { 'h' } else { c })
            .collect();
        let e = keys.entry((k.len(), shape)).or_default();
        *e = (e.0 + 1, e.1 + len);
        let head = &v[..v.len().min(8)];
        let m = magics.entry(format!("{} {}", hex(head), printable(head))).or_default();
        *m = (m.0 + 1, m.1 + len);
        if let Some(f) = out.as_mut() {
            writeln!(f, "{}\t{}\t{}\t{}", printable(&k), hex(&k), len, hex(head))?;
        }
    }
    println!("entries: {n}, value MB: {:.1}", total as f64 / 1048576.0);

    let top = |title: &str, rows: Vec<(String, u64, u64)>| {
        let mut rows = rows;
        rows.sort_by_key(|r| std::cmp::Reverse(r.2));
        println!("--- {title} ({} distinct; largest 15)", rows.len());
        for (name, count, bytes) in rows.into_iter().take(15) {
            println!("{count:>8} {:>10.1} MB  {name}", bytes as f64 / 1048576.0);
        }
    };
    top("key shapes (length, h = hex digit)", keys.into_iter().map(|((l, s), v)| (format!("{l} {s}"), v.0, v.1)).collect());
    top("value starts", magics.into_iter().map(|(k, v)| (k, v.0, v.1)).collect());
    Ok(())
}
