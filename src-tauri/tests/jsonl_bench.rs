use datave_lib::core::JsonlDocument;
use std::time::{Duration, Instant};

#[test]
#[ignore]
fn benchmark_external_jsonl_file() {
    let path =
        std::env::var("DATAVE_BENCH_FILE").expect("set DATAVE_BENCH_FILE to a JSONL fixture path");

    let open_start = Instant::now();
    let document = JsonlDocument::open(&path).unwrap();
    let open_elapsed = open_start.elapsed();

    let first_viewport_start = Instant::now();
    let mut first = document.viewport("bench".into(), 1, 120).unwrap();
    while first.lines.is_empty() && !first.index_complete {
        std::thread::sleep(Duration::from_millis(10));
        first = document.viewport("bench".into(), 1, 120).unwrap();
    }
    let first_viewport_elapsed = first_viewport_start.elapsed();
    assert!(!first.lines.is_empty(), "first viewport stayed empty");

    let index_start = Instant::now();
    loop {
        let info = document.info("bench".into());
        if info.index_complete {
            break;
        }
        assert!(
            index_start.elapsed() < Duration::from_secs(120),
            "indexing did not complete within 120 seconds"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    let index_elapsed = index_start.elapsed();

    let info = document.info("bench".into());
    let line_count = info.total_lines.expect("completed line count");
    let middle_line = (line_count / 2).max(1);
    let last_line = line_count.max(1);

    let middle_start = Instant::now();
    let middle = document.viewport("bench".into(), middle_line, 120).unwrap();
    let middle_elapsed = middle_start.elapsed();
    assert!(!middle.lines.is_empty());

    let last_start = Instant::now();
    let last = document.viewport("bench".into(), last_line, 1).unwrap();
    let last_elapsed = last_start.elapsed();
    assert_eq!(last.lines.len(), 1);

    println!(
        "file={path} bytes={} lines={line_count} open_ms={} first_viewport_ms={} index_ms={} middle_viewport_ms={} last_viewport_ms={}",
        info.file_size,
        open_elapsed.as_millis(),
        first_viewport_elapsed.as_millis(),
        index_elapsed.as_millis(),
        middle_elapsed.as_millis(),
        last_elapsed.as_millis(),
    );
}
