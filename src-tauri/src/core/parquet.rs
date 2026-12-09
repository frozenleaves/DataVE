use crate::core::protocol::{FileInfo, ParquetColumn, ParquetRowGroup, ParquetRows};
use arrow::array::Array;
use arrow::datatypes::Schema;
use arrow::util::display::{ArrayFormatter, FormatOptions};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::file::metadata::ParquetMetaData;
use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ParquetCoreError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Parquet error: {0}")]
    Parquet(#[from] parquet::errors::ParquetError),
    #[error("Arrow error: {0}")]
    Arrow(#[from] arrow::error::ArrowError),
    #[error("row number out of range: {0}")]
    RowOutOfRange(u64),
}

pub struct ParquetDocument {
    path: PathBuf,
    file_size: u64,
    schema: Arc<Schema>,
    metadata: Arc<ParquetMetaData>,
    row_group_starts: Vec<u64>,
}

impl ParquetDocument {
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, ParquetCoreError> {
        let path = path.into();
        let file = File::open(&path)?;
        let file_size = file.metadata()?.len();
        let builder = ParquetRecordBatchReaderBuilder::try_new(file)?;
        let schema = builder.schema().clone();
        let metadata = builder.metadata().clone();

        let mut row_group_starts = Vec::with_capacity(metadata.row_groups().len() + 1);
        row_group_starts.push(0u64);
        let mut total_rows = 0u64;
        for row_group in metadata.row_groups() {
            total_rows = total_rows.saturating_add(row_group.num_rows() as u64);
            row_group_starts.push(total_rows);
        }

        Ok(Self {
            path,
            file_size,
            schema,
            metadata,
            row_group_starts,
        })
    }

    pub fn total_rows(&self) -> u64 {
        self.row_group_starts.last().copied().unwrap_or(0)
    }

    pub fn info(&self, session_id: String) -> FileInfo {
        let columns = self
            .schema
            .fields()
            .iter()
            .map(|field| ParquetColumn {
                name: field.name().clone(),
                data_type: format!("{:?}", field.data_type()),
                nullable: field.is_nullable(),
            })
            .collect();

        let row_groups = self
            .metadata
            .row_groups()
            .iter()
            .enumerate()
            .map(|(index, row_group)| ParquetRowGroup {
                index,
                rows: row_group.num_rows() as u64,
                compressed_size: row_group.compressed_size() as u64,
                total_byte_size: row_group.total_byte_size() as u64,
            })
            .collect();

        let total_rows = self.total_rows();
        FileInfo {
            session_id,
            path: self.path.to_string_lossy().into_owned(),
            format: "parquet".to_string(),
            file_size: self.file_size,
            version: 0,
            indexed_lines: total_rows,
            total_lines: Some(total_rows),
            visual_lines: total_rows,
            folds_ready: false,
            index_complete: true,
            index_progress: 1.0,
            dirty: false,
            undo_depth: 0,
            redo_depth: 0,
            columns: Some(columns),
            row_groups: Some(row_groups),
        }
    }

    pub fn rows(
        &self,
        session_id: String,
        start_row: u64,
        count: u64,
    ) -> Result<ParquetRows, ParquetCoreError> {
        if start_row == 0 {
            return Err(ParquetCoreError::RowOutOfRange(start_row));
        }

        let count = count.clamp(1, 1_000) as usize;
        let total_rows = self.total_rows();
        if start_row > total_rows {
            return Ok(ParquetRows {
                session_id,
                start_row,
                total_rows,
                rows: Vec::new(),
            });
        }

        let start_index = start_row - 1;
        let mut row_group_index = self
            .row_group_starts
            .partition_point(|&start| start <= start_index)
            .saturating_sub(1);
        let mut skip = start_index - self.row_group_starts[row_group_index];
        let mut rows = Vec::with_capacity(count);

        while rows.len() < count && row_group_index + 1 < self.row_group_starts.len() {
            let file = File::open(&self.path)?;
            let builder = ParquetRecordBatchReaderBuilder::try_new(file)?
                .with_row_groups(vec![row_group_index])
                .with_batch_size(256);
            let reader = builder.build()?;

            let mut row_in_group = 0u64;
            for batch in reader {
                let batch = batch?;
                let formatters = batch
                    .columns()
                    .iter()
                    .map(|column| {
                        ArrayFormatter::try_new(column.as_ref(), &FormatOptions::default())
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                for row_index in 0..batch.num_rows() {
                    if row_in_group < skip {
                        row_in_group += 1;
                        continue;
                    }

                    let mut cells = Vec::with_capacity(batch.num_columns());
                    for (column, formatter) in batch.columns().iter().zip(&formatters) {
                        if column.is_null(row_index) {
                            cells.push(None);
                        } else {
                            cells.push(Some(formatter.value(row_index).to_string()));
                        }
                    }
                    rows.push(cells);
                    row_in_group += 1;

                    if rows.len() >= count {
                        break;
                    }
                }

                if rows.len() >= count {
                    break;
                }
            }

            row_group_index += 1;
            skip = 0;
        }

        Ok(ParquetRows {
            session_id,
            start_row,
            total_rows,
            rows,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::{BooleanArray, Float64Array, Int64Array, StringArray};
    use arrow::datatypes::{DataType, Field};
    use arrow::record_batch::RecordBatch;
    use parquet::arrow::ArrowWriter;
    use parquet::file::properties::WriterProperties;
    use std::path::Path;

    fn write_fixture(path: &Path) {
        let schema = Arc::new(Schema::new(vec![
            Field::new("id", DataType::Int64, false),
            Field::new("name", DataType::Utf8, true),
            Field::new("active", DataType::Boolean, false),
            Field::new("score", DataType::Float64, true),
        ]));

        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(Int64Array::from(vec![1, 2, 3, 4])),
                Arc::new(StringArray::from(vec![
                    Some("a"),
                    None,
                    Some("c"),
                    Some("d"),
                ])),
                Arc::new(BooleanArray::from(vec![true, false, true, false])),
                Arc::new(Float64Array::from(vec![
                    Some(1.5),
                    Some(2.5),
                    None,
                    Some(4.5),
                ])),
            ],
        )
        .unwrap();

        let file = File::create(path).unwrap();
        let properties = WriterProperties::builder()
            .set_max_row_group_row_count(Some(2))
            .build();
        let mut writer = ArrowWriter::try_new(file, schema, Some(properties)).unwrap();
        writer.write(&batch).unwrap();
        writer.close().unwrap();
    }

    #[test]
    fn reads_metadata_and_rows_across_row_groups() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.parquet");
        write_fixture(&path);

        let document = ParquetDocument::open(&path).unwrap();
        let info = document.info("parquet".into());
        assert_eq!(info.format, "parquet");
        assert_eq!(info.total_lines, Some(4));
        assert_eq!(info.columns.as_ref().unwrap().len(), 4);
        assert_eq!(info.row_groups.as_ref().unwrap().len(), 2);

        let rows = document.rows("parquet".into(), 1, 3).unwrap();
        assert_eq!(rows.rows.len(), 3);
        assert_eq!(rows.rows[0][0].as_deref(), Some("1"));
        assert_eq!(rows.rows[0][1].as_deref(), Some("a"));
        assert_eq!(rows.rows[1][1], None);

        let rows = document.rows("parquet".into(), 2, 3).unwrap();
        assert_eq!(rows.rows.len(), 3);
        assert_eq!(rows.rows[0][0].as_deref(), Some("2"));
        assert_eq!(rows.rows[2][0].as_deref(), Some("4"));
    }
}
