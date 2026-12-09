use arrow::array::{BooleanArray, Float64Array, Int64Array, StringArray};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use parquet::arrow::ArrowWriter;
use parquet::file::properties::WriterProperties;
use std::fs::File;
use std::sync::Arc;

fn main() {
    let output = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "sample.parquet".to_string());
    let total_rows: usize = std::env::args()
        .nth(2)
        .and_then(|value| value.parse().ok())
        .unwrap_or(100_000);
    let row_group_rows: usize = std::env::args()
        .nth(3)
        .and_then(|value| value.parse().ok())
        .unwrap_or(4_096);

    let schema = Arc::new(Schema::new(vec![
        Field::new("id", DataType::Int64, false),
        Field::new("name", DataType::Utf8, false),
        Field::new("category", DataType::Utf8, false),
        Field::new("active", DataType::Boolean, false),
        Field::new("score", DataType::Float64, true),
        Field::new("region", DataType::Utf8, false),
        Field::new("tags", DataType::Utf8, false),
        Field::new("payload", DataType::Utf8, false),
    ]));

    let file = File::create(&output).unwrap();
    let properties = WriterProperties::builder()
        .set_max_row_group_row_count(Some(row_group_rows))
        .build();
    let mut writer = ArrowWriter::try_new(file, schema.clone(), Some(properties)).unwrap();

    let batch_rows = row_group_rows.clamp(1, 4_096);
    let mut written = 0usize;
    while written < total_rows {
        let count = (total_rows - written).min(batch_rows);
        let ids: Vec<i64> = (0..count).map(|i| (written + i) as i64 + 1).collect();
        let names: Vec<String> = (0..count)
            .map(|i| format!("record-{:09}", written + i + 1))
            .collect();
        let categories: Vec<String> = (0..count)
            .map(|i| format!("category-{}", (written + i) % 12))
            .collect();
        let active: Vec<bool> = (0..count)
            .map(|i| !(written + i).is_multiple_of(3))
            .collect();
        let scores: Vec<Option<f64>> = (0..count)
            .map(|i| {
                if (written + i).is_multiple_of(17) {
                    None
                } else {
                    Some(((written + i) % 10_000) as f64 / 37.0)
                }
            })
            .collect();
        let regions: Vec<String> = (0..count)
            .map(|i| format!("region-{}", (written + i) % 8))
            .collect();
        let tags: Vec<String> = (0..count)
            .map(|i| format!("alpha,beta,group-{}", (written + i) % 23))
            .collect();
        let payloads: Vec<String> = (0..count)
            .map(|i| {
                format!(
                    "{{\"row\":{},\"values\":[{},{},{}]}}",
                    written + i + 1,
                    written + i,
                    written + i + 1,
                    written + i + 2
                )
            })
            .collect();

        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(Int64Array::from(ids)),
                Arc::new(StringArray::from(names)),
                Arc::new(StringArray::from(categories)),
                Arc::new(BooleanArray::from(active)),
                Arc::new(Float64Array::from(scores)),
                Arc::new(StringArray::from(regions)),
                Arc::new(StringArray::from(tags)),
                Arc::new(StringArray::from(payloads)),
            ],
        )
        .unwrap();

        writer.write(&batch).unwrap();
        written += count;
    }

    writer.close().unwrap();
    println!("wrote {total_rows} rows to {output}");
}
