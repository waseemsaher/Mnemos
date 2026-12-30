//! Reproducible end-to-end synthetic workload. No access to any existing vault.
use anyhow::{Result, ensure};
use mnemos_core::Vault;
use serde_json::{Value, json};
use std::{
    env,
    fs::{self, File},
    io::{BufWriter, Write},
    time::Instant,
};

fn kib(name: &str) -> Option<u64> {
    fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find(|l| l.starts_with(name))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

fn times(mut op: impl FnMut(usize) -> Result<Value>, n: usize) -> Result<Value> {
    let mut values = Vec::with_capacity(n);
    for i in 0..n {
        let start = Instant::now();
        let result = op(i)?;
        values.push(start.elapsed().as_micros());
        ensure!(
            !result.as_array().is_some_and(Vec::is_empty) && result["text"] != "",
            "Benchmark query missed"
        );
    }
    values.sort_unstable();
    let pct = |p: usize| values[(n * p).div_ceil(100) - 1];
    Ok(json!({"p50":pct(50),"p95":pct(95),"p99":pct(99),"samples":n}))
}

fn main() -> Result<()> {
    let n = env::args()
        .nth(1)
        .unwrap_or("1000".into())
        .parse::<usize>()?;
    ensure!(
        (1000..=1_000_000).contains(&n) && n.is_multiple_of(100),
        "Use multiples of 100 from 1k to 1M"
    );
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("bench.vault");
    let input = tmp.path().join("synthetic.jsonl");
    let mut out = BufWriter::new(File::create(&input)?);
    for thread in 0..n / 100 {
        let messages=(thread*100..(thread+1)*100).map(|id|json!({
            "role":if id%2==0{"user"}else{"assistant"},
            "content":format!("Trail waypoint{id:07} is in sector{:04}. Decision: log elevation in SQLite. تجربة ميدانية",id%1000),
            "timestamp":1_735_776_000+id,
        })).collect::<Vec<_>>();
        serde_json::to_writer(
            &mut out,
            &json!({"title":format!("Trail {thread}"),"source":"Synthetic","messages":messages}),
        )?;
        writeln!(out)?;
    }
    out.flush()?;
    drop(out);
    let key = "fictional performance fixture";
    let mut v = Vault::create(&path, key)?;
    v.execute(json!({"op":"project","name":"Trail"}))?;
    let now = Instant::now();
    let imported =
        v.execute(json!({"op":"import_file","project":1,"path":input,"format":"jsonl"}))?;
    let import_ms = now.elapsed().as_millis();
    ensure!(imported["imported"] == n / 100, "Incomplete import");
    drop(v);
    let now = Instant::now();
    let mut v = Vault::open(&path, key)?;
    let unlock_us = now.elapsed().as_micros();
    let stats = v.execute(json!({"op":"stats"}))?;
    ensure!(stats["messages"] == n, "Mismatched message count");
    let idle = kib("VmRSS:");
    let now = Instant::now();
    let first = v.execute(json!({"op":"search","query":"waypoint0000000","limit":10}))?;
    let first_search_us = now.elapsed().as_micros();
    ensure!(first[0]["id"] == 1, "First query missed");
    let search = times(
        |i| {
            v.execute(json!({"op":"search","query":format!("waypoint{:07}",(i*3187)%n),"limit":10}))
        },
        100,
    )?;
    let sector = times(
        |i| v.execute(json!({"op":"search","query":format!("sector{:04}",(i*17)%1000),"limit":10})),
        100,
    )?;
    let common = times(
        |_| v.execute(json!({"op":"search","query":"SQLite","limit":10})),
        100,
    )?;
    let context = times(
        |_| v.execute(json!({"op":"context","project":1,"budget":500})),
        100,
    )?;
    let scoped = times(
        |_| {
            v.execute_as(
                "browser",
                json!({"op":"search","project":1,"query":"SQLite","limit":10}),
            )
        },
        100,
    )?;
    println!(
        "{}",
        json!({
            "messages":n,"import_ms":import_ms,"unlock_us":unlock_us,"jsonl_bytes":input.metadata()?.len(),
            "db_bytes":stats["bytes"],"rss_after_unlock_kib":idle,"peak_rss_kib":kib("VmHWM:"),
            "first_search_us":first_search_us,"scoped_common_search_us":scoped,
            "unique_search_us":search,"sector_search_us":sector,"common_search_us":common,"context_us":context
        })
    );
    Ok(())
}
