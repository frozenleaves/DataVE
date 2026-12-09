use datave_lib::core::ParquetDocument;

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "sample.parquet".to_string());
    let mut document = ParquetDocument::open(&path).unwrap();
    let info = document.info("peek".to_string());
    println!("columns={:?}", info.columns);
    println!("row_groups={:?}", info.row_groups);
    println!(
        "rows={:?}",
        document.rows("peek".to_string(), 1, 3, None).unwrap().rows
    );
}
