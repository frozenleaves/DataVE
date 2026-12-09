use datave_lib::core::ParquetDocument;
use std::time::Instant;

#[test]
#[ignore]
fn benchmark_external_parquet_file() {
    let path = std::env::var("DATAVE_BENCH_PARQUET")
        .expect("set DATAVE_BENCH_PARQUET to a Parquet fixture path");

    let open_start = Instant::now();
    let mut document = ParquetDocument::open(&path).unwrap();
    let open_elapsed = open_start.elapsed();

    let info = document.info("parquet-bench".to_string());
    let total_rows = info.total_lines.expect("row count");
    let row_groups = info
        .row_groups
        .as_ref()
        .map(|groups| groups.len())
        .unwrap_or(0);

    let first_start = Instant::now();
    let first = document
        .rows("parquet-bench".to_string(), 1, 120, None)
        .unwrap();
    let first_elapsed = first_start.elapsed();
    assert!(!first.rows.is_empty());

    let middle_row = (total_rows / 2).max(1);
    let middle_start = Instant::now();
    let middle = document
        .rows(
            "parquet-bench".to_string(),
            middle_row,
            120,
            Some(vec![0, 1, 2, 4]),
        )
        .unwrap();
    let middle_elapsed = middle_start.elapsed();
    assert!(!middle.rows.is_empty());

    let repeated_start = Instant::now();
    let repeated = document
        .rows(
            "parquet-bench".to_string(),
            middle_row,
            120,
            Some(vec![0, 1, 2, 4]),
        )
        .unwrap();
    let repeated_elapsed = repeated_start.elapsed();
    assert_eq!(middle.rows.len(), repeated.rows.len());

    let last_start_row = total_rows.saturating_sub(119).max(1);
    let last_start = Instant::now();
    let last = document
        .rows("parquet-bench".to_string(), last_start_row, 120, None)
        .unwrap();
    let last_elapsed = last_start.elapsed();
    assert!(!last.rows.is_empty());

    println!(
        "file={path} bytes={} rows={total_rows} row_groups={row_groups} open_ms={} first_ms={} middle_ms={} repeated_middle_ms={} last_ms={} cache_bytes={}",
        info.file_size,
        open_elapsed.as_millis(),
        first_elapsed.as_millis(),
        middle_elapsed.as_millis(),
        repeated_elapsed.as_millis(),
        last_elapsed.as_millis(),
        document.info("parquet-bench".to_string()).cache_bytes,
    );
}
