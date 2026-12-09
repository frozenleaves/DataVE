use crate::core::fs_util::atomic_replace;
use crate::core::protocol::{FileInfo, ParquetColumn, ParquetRowGroup, ParquetRows, SaveResult};
use arrow::array::{Array, ArrayRef, StringArray};
use arrow::compute::cast;
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;
use arrow::util::display::{ArrayFormatter, FormatOptions};
use parquet::arrow::ArrowWriter;
use parquet::arrow::ProjectionMask;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::file::metadata::ParquetMetaData;
use parquet::file::properties::WriterProperties;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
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
    #[error("invalid cell value: {0}")]
    InvalidCell(String),
}

const ROW_GROUP_CACHE_BUDGET: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    row_group: usize,
    columns: Option<Vec<usize>>,
}

struct CacheEntry {
    batches: Arc<Vec<RecordBatch>>,
    bytes: usize,
}

struct RowGroupCache {
    entries: HashMap<CacheKey, CacheEntry>,
    order: VecDeque<CacheKey>,
    bytes: usize,
    budget: usize,
}

impl RowGroupCache {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            budget: ROW_GROUP_CACHE_BUDGET,
        }
    }

    fn get(&mut self, key: &CacheKey) -> Option<Arc<Vec<RecordBatch>>> {
        let batches = self.entries.get(key)?.batches.clone();
        self.touch(key);
        Some(batches)
    }

    fn put(&mut self, key: CacheKey, batches: Arc<Vec<RecordBatch>>, bytes: usize) {
        if bytes > self.budget {
            return;
        }

        if let Some(previous) = self.entries.remove(&key) {
            self.bytes = self.bytes.saturating_sub(previous.bytes);
            self.order.retain(|item| item != &key);
        }

        while self.bytes.saturating_add(bytes) > self.budget {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(entry) = self.entries.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(entry.bytes);
            }
        }

        self.bytes = self.bytes.saturating_add(bytes);
        self.entries
            .insert(key.clone(), CacheEntry { batches, bytes });
        self.order.push_back(key);
    }

    fn touch(&mut self, key: &CacheKey) {
        self.order.retain(|item| item != key);
        self.order.push_back(key.clone());
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
        self.bytes = 0;
    }

    fn memory_bytes(&self) -> usize {
        self.bytes
    }
}

#[derive(Debug, Clone)]
struct ParquetEdit {
    row: u64,
    column: usize,
    previous: Option<Option<String>>,
    next: Option<String>,
}

pub struct ParquetDocument {
    path: PathBuf,
    file_size: u64,
    schema: Arc<Schema>,
    metadata: Arc<ParquetMetaData>,
    row_group_starts: Vec<u64>,
    cache: RowGroupCache,
    overlay: BTreeMap<u64, BTreeMap<usize, Option<String>>>,
    undo: Vec<ParquetEdit>,
    redo: Vec<ParquetEdit>,
    version: u64,
    dirty: bool,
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
            cache: RowGroupCache::new(),
            overlay: BTreeMap::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            version: 0,
            dirty: false,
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
            version: self.version,
            indexed_lines: total_rows,
            total_lines: Some(total_rows),
            visual_lines: total_rows,
            folds_ready: false,
            index_complete: true,
            index_progress: 1.0,
            dirty: self.dirty,
            undo_depth: self.undo.len() as u64,
            redo_depth: self.redo.len() as u64,
            cache_bytes: self.cache.memory_bytes() as u64,
            columns: Some(columns),
            row_groups: Some(row_groups),
        }
    }

    pub fn rows(
        &mut self,
        session_id: String,
        start_row: u64,
        count: u64,
        columns: Option<Vec<usize>>,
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
                cache_bytes: self.cache.memory_bytes() as u64,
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
            let batches = self.load_row_group(row_group_index, columns.as_deref())?;
            let group_start = self.row_group_starts[row_group_index];

            let mut row_in_group = 0u64;
            for batch in batches.iter() {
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

                    let global_row = group_start + row_in_group;
                    let mut cells = Vec::with_capacity(batch.num_columns());
                    for (column_index, (column, formatter)) in
                        batch.columns().iter().zip(&formatters).enumerate()
                    {
                        let global_column = columns
                            .as_ref()
                            .and_then(|selected| selected.get(column_index).copied())
                            .unwrap_or(column_index);
                        if let Some(value) = self
                            .overlay
                            .get(&global_row)
                            .and_then(|row| row.get(&global_column))
                        {
                            cells.push(value.clone());
                        } else if column.is_null(row_index) {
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
            cache_bytes: self.cache.memory_bytes() as u64,
            rows,
        })
    }

    fn load_row_group(
        &mut self,
        row_group_index: usize,
        columns: Option<&[usize]>,
    ) -> Result<Arc<Vec<RecordBatch>>, ParquetCoreError> {
        let key = CacheKey {
            row_group: row_group_index,
            columns: columns.map(ToOwned::to_owned),
        };
        if let Some(batches) = self.cache.get(&key) {
            return Ok(batches);
        }

        let file = File::open(&self.path)?;
        let mut builder = ParquetRecordBatchReaderBuilder::try_new(file)?
            .with_row_groups(vec![row_group_index])
            .with_batch_size(256);
        if let Some(columns) = columns {
            let mask = ProjectionMask::roots(builder.parquet_schema(), columns.iter().copied());
            builder = builder.with_projection(mask);
        }
        let reader = builder.build()?;
        let batches = reader.collect::<Result<Vec<_>, _>>()?;
        let bytes = batches
            .iter()
            .flat_map(|batch| batch.columns())
            .map(|column| column.get_array_memory_size())
            .sum();
        let batches = Arc::new(batches);
        self.cache.put(key, batches.clone(), bytes);
        Ok(batches)
    }

    pub fn set_cell(
        &mut self,
        row_number: u64,
        column: usize,
        value: Option<String>,
    ) -> Result<(), ParquetCoreError> {
        let total_rows = self.total_rows();
        if row_number == 0 || row_number > total_rows {
            return Err(ParquetCoreError::RowOutOfRange(row_number));
        }
        let data_type = self
            .schema
            .fields()
            .get(column)
            .ok_or_else(|| ParquetCoreError::InvalidCell(format!("column {column} out of range")))?
            .data_type()
            .clone();
        validate_cell_value(&data_type, value.as_deref())?;

        let row = row_number - 1;
        let previous = self
            .overlay
            .get(&row)
            .and_then(|cells| cells.get(&column))
            .cloned();
        let next = value.clone();
        self.overlay.entry(row).or_default().insert(column, value);
        self.undo.push(ParquetEdit {
            row,
            column,
            previous,
            next,
        });
        self.redo.clear();
        self.version = self.version.saturating_add(1);
        self.dirty = true;
        Ok(())
    }

    pub fn undo(&mut self) -> Result<u64, ParquetCoreError> {
        let edit = self
            .undo
            .pop()
            .ok_or_else(|| ParquetCoreError::InvalidCell("nothing to undo".to_string()))?;
        match &edit.previous {
            Some(previous) => {
                self.overlay
                    .entry(edit.row)
                    .or_default()
                    .insert(edit.column, previous.clone());
            }
            None => {
                if let Some(cells) = self.overlay.get_mut(&edit.row) {
                    cells.remove(&edit.column);
                    if cells.is_empty() {
                        self.overlay.remove(&edit.row);
                    }
                }
            }
        }
        self.redo.push(edit);
        self.version = self.version.saturating_add(1);
        self.dirty = !self.overlay.is_empty();
        Ok(self.version)
    }

    pub fn redo(&mut self) -> Result<u64, ParquetCoreError> {
        let edit = self
            .redo
            .pop()
            .ok_or_else(|| ParquetCoreError::InvalidCell("nothing to redo".to_string()))?;
        self.overlay
            .entry(edit.row)
            .or_default()
            .insert(edit.column, edit.next.clone());
        self.undo.push(edit);
        self.version = self.version.saturating_add(1);
        self.dirty = true;
        Ok(self.version)
    }

    pub fn save(&mut self, target: Option<PathBuf>) -> Result<SaveResult, ParquetCoreError> {
        let target = target.unwrap_or_else(|| self.path.clone());
        let parent = target.parent().ok_or_else(|| {
            ParquetCoreError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "target path has no parent directory",
            ))
        })?;
        let file_name = target
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("datave");
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let temp_path = parent.join(format!(
            ".{}.datave-{}-{}.parquet.tmp",
            file_name,
            std::process::id(),
            nonce
        ));

        if let Err(error) = self.rewrite_to(&temp_path) {
            let _ = std::fs::remove_file(&temp_path);
            return Err(error);
        }

        OpenOptions::new()
            .read(true)
            .write(true)
            .open(&temp_path)?
            .sync_all()?;
        atomic_replace(&temp_path, &target)?;

        let reopened = ParquetDocument::open(&target)?;
        self.path = target.clone();
        self.file_size = reopened.file_size;
        self.schema = reopened.schema;
        self.metadata = reopened.metadata;
        self.row_group_starts = reopened.row_group_starts;
        self.cache.clear();
        self.overlay.clear();
        self.undo.clear();
        self.redo.clear();
        self.dirty = false;

        Ok(SaveResult {
            session_id: String::new(),
            path: target.to_string_lossy().into_owned(),
            file_size: self.file_size,
            version: self.version,
        })
    }

    fn rewrite_to(&self, temp_path: &Path) -> Result<(), ParquetCoreError> {
        let source = File::open(&self.path)?;
        let builder = ParquetRecordBatchReaderBuilder::try_new(source)?.with_batch_size(4_096);
        let reader = builder.build()?;

        let compression = self
            .metadata
            .row_groups()
            .first()
            .and_then(|row_group| row_group.columns().first())
            .map(|column| column.compression())
            .unwrap_or(parquet::basic::Compression::SNAPPY);
        let row_group_rows = self
            .metadata
            .row_groups()
            .first()
            .map(|row_group| row_group.num_rows() as usize)
            .filter(|rows| *rows > 0);
        let mut properties = WriterProperties::builder().set_compression(compression);
        if let Some(rows) = row_group_rows {
            properties = properties.set_max_row_group_row_count(Some(rows));
        }
        let properties = properties.build();
        let temp_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(temp_path)?;
        let mut writer = ArrowWriter::try_new(temp_file, self.schema.clone(), Some(properties))?;

        let mut global_row = 0u64;
        for batch in reader {
            let batch = batch?;
            let row_count = batch.num_rows() as u64;
            let mut arrays: Vec<ArrayRef> = batch.columns().to_vec();

            for (column_index, array) in arrays.iter_mut().enumerate() {
                let has_edits = self
                    .overlay
                    .range(global_row..global_row + row_count)
                    .any(|(_, cells)| cells.contains_key(&column_index));
                if !has_edits {
                    continue;
                }

                let original_type = self.schema.field(column_index).data_type().clone();
                let strings = cast(array.as_ref(), &DataType::Utf8)?;
                let strings = strings
                    .as_any()
                    .downcast_ref::<StringArray>()
                    .ok_or_else(|| {
                        ParquetCoreError::InvalidCell(format!(
                            "column {column_index} cannot be edited as text"
                        ))
                    })?;
                let mut values: Vec<Option<String>> = strings
                    .iter()
                    .map(|value| value.map(str::to_string))
                    .collect();

                for (row_offset, value_slot) in values.iter_mut().enumerate().take(batch.num_rows())
                {
                    let row = global_row + row_offset as u64;
                    if let Some(value) = self
                        .overlay
                        .get(&row)
                        .and_then(|cells| cells.get(&column_index))
                    {
                        *value_slot = value.clone();
                    }
                }

                let rewritten = StringArray::from(values);
                *array = cast(&rewritten, &original_type)?;
            }

            let rewritten_batch = RecordBatch::try_new(self.schema.clone(), arrays)?;
            writer.write(&rewritten_batch)?;
            global_row += row_count;
        }

        writer.close()?;
        Ok(())
    }
}

fn validate_cell_value(data_type: &DataType, value: Option<&str>) -> Result<(), ParquetCoreError> {
    let Some(value) = value else {
        return Ok(());
    };
    let array = StringArray::from(vec![Some(value)]);
    let casted = cast(&array, data_type)
        .map_err(|error| ParquetCoreError::InvalidCell(error.to_string()))?;
    if casted.is_null(0) {
        return Err(ParquetCoreError::InvalidCell(format!(
            "{value:?} is not valid for {data_type:?}"
        )));
    }
    Ok(())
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
    fn edits_cells_undo_redo_and_save_rewrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("editable.parquet");
        write_fixture(&path);

        let mut document = ParquetDocument::open(&path).unwrap();
        assert!(
            document
                .set_cell(2, 0, Some("not-a-number".to_string()))
                .is_err()
        );

        document
            .set_cell(1, 1, Some("changed".to_string()))
            .unwrap();
        document.set_cell(2, 0, Some("42".to_string())).unwrap();
        assert!(document.info("parquet".into()).dirty);

        let rows = document.rows("parquet".into(), 1, 2, None).unwrap();
        assert_eq!(rows.rows[0][1].as_deref(), Some("changed"));
        assert_eq!(rows.rows[1][0].as_deref(), Some("42"));

        document.undo().unwrap();
        let rows = document.rows("parquet".into(), 1, 2, None).unwrap();
        assert_eq!(rows.rows[1][0].as_deref(), Some("2"));
        document.redo().unwrap();

        let output = dir.path().join("rewritten.parquet");
        document.save(Some(output.clone())).unwrap();
        assert!(!document.info("parquet".into()).dirty);

        let mut reopened = ParquetDocument::open(&output).unwrap();
        assert_eq!(
            reopened
                .info("parquet".into())
                .row_groups
                .expect("row groups")
                .len(),
            2
        );
        let rows = reopened.rows("parquet".into(), 1, 2, None).unwrap();
        assert_eq!(rows.rows[0][1].as_deref(), Some("changed"));
        assert_eq!(rows.rows[1][0].as_deref(), Some("42"));
    }

    #[test]
    fn reads_metadata_and_rows_across_row_groups() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.parquet");
        write_fixture(&path);

        let mut document = ParquetDocument::open(&path).unwrap();
        let info = document.info("parquet".into());
        assert_eq!(info.format, "parquet");
        assert_eq!(info.total_lines, Some(4));
        assert_eq!(info.columns.as_ref().unwrap().len(), 4);
        assert_eq!(info.row_groups.as_ref().unwrap().len(), 2);

        let rows = document.rows("parquet".into(), 1, 3, None).unwrap();
        assert_eq!(rows.rows.len(), 3);
        assert_eq!(rows.rows[0][0].as_deref(), Some("1"));
        assert_eq!(rows.rows[0][1].as_deref(), Some("a"));
        assert_eq!(rows.rows[1][1], None);
        let cache_bytes = document.cache.memory_bytes();
        assert!(cache_bytes > 0);
        let _ = document.rows("parquet".into(), 1, 3, None).unwrap();
        assert_eq!(document.cache.memory_bytes(), cache_bytes);

        let rows = document.rows("parquet".into(), 2, 3, None).unwrap();
        assert_eq!(rows.rows.len(), 3);
        assert_eq!(rows.rows[0][0].as_deref(), Some("2"));
        assert_eq!(rows.rows[2][0].as_deref(), Some("4"));

        let projected = document
            .rows("parquet".into(), 1, 2, Some(vec![0, 2]))
            .unwrap();
        assert_eq!(projected.rows[0].len(), 2);
        assert_eq!(projected.rows[0][0].as_deref(), Some("1"));
        assert_eq!(projected.rows[0][1].as_deref(), Some("true"));
    }
}
