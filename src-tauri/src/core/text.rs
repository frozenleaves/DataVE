use crate::core::fs_util::atomic_replace;
use crate::core::protocol::{FileInfo, SaveResult};
use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

const MAX_TEXT_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum TextCoreError {
    #[error("cannot access text file: {0}")]
    Io(#[from] std::io::Error),
    #[error("file is not valid UTF-8 text")]
    InvalidUtf8,
    #[error("file appears to be binary")]
    Binary,
    #[error("text file is too large ({0} bytes); the editor limit is 32 MiB")]
    TooLarge(u64),
}

pub struct TextDocument {
    path: PathBuf,
    content: String,
    file_size: u64,
    version: u64,
    dirty: bool,
}

impl TextDocument {
    pub fn open(path: PathBuf) -> Result<Self, TextCoreError> {
        let metadata = fs::metadata(&path)?;
        let size = metadata.len();
        if size > MAX_TEXT_BYTES {
            return Err(TextCoreError::TooLarge(size));
        }

        let bytes = fs::read(&path)?;
        if bytes.iter().take(8 * 1024).any(|byte| *byte == 0) {
            return Err(TextCoreError::Binary);
        }
        let content = String::from_utf8(bytes).map_err(|_| TextCoreError::InvalidUtf8)?;
        let file_size = content.len() as u64;

        Ok(Self {
            path,
            content,
            file_size,
            version: 1,
            dirty: false,
        })
    }

    pub fn create(path: PathBuf, content: String) -> Result<Self, TextCoreError> {
        if content.len() as u64 > MAX_TEXT_BYTES {
            return Err(TextCoreError::TooLarge(content.len() as u64));
        }

        let mut document = Self {
            path: PathBuf::new(),
            file_size: content.len() as u64,
            content,
            version: 1,
            dirty: true,
        };
        document.save(Some(path))?;
        Ok(document)
    }

    pub fn info(&self, session_id: String) -> FileInfo {
        let lines = self.content.lines().count() as u64;
        FileInfo {
            session_id,
            path: self.path.to_string_lossy().into_owned(),
            format: "text".to_string(),
            file_size: self.file_size,
            version: self.version,
            indexed_lines: lines,
            total_lines: Some(lines),
            visual_lines: lines,
            folds_ready: true,
            index_complete: true,
            index_progress: 1.0,
            dirty: self.dirty,
            undo_depth: 0,
            redo_depth: 0,
            cache_bytes: 0,
            columns: None,
            row_groups: None,
        }
    }

    pub fn content(&self) -> String {
        self.content.clone()
    }

    pub fn set_content(&mut self, content: String) {
        self.content = content;
        self.file_size = self.content.len() as u64;
        self.version = self.version.saturating_add(1);
        self.dirty = true;
    }

    pub fn save(&mut self, target_path: Option<PathBuf>) -> Result<SaveResult, TextCoreError> {
        let target = target_path.unwrap_or_else(|| self.path.clone());
        let parent = target.parent().ok_or_else(|| {
            TextCoreError::Io(std::io::Error::new(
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
            ".{}.datave-{}-{}.tmp",
            file_name,
            std::process::id(),
            nonce
        ));

        let temp_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        let mut writer = BufWriter::with_capacity(1024 * 1024, temp_file);
        writer.write_all(self.content.as_bytes())?;
        writer.flush()?;
        writer.get_ref().sync_all()?;
        drop(writer);

        if let Err(error) = replace_with_retry(&temp_path, &target) {
            let _ = fs::remove_file(&temp_path);
            return Err(error);
        }

        self.path = target.clone();
        self.file_size = self.content.len() as u64;
        self.dirty = false;
        self.version = self.version.saturating_add(1);

        Ok(SaveResult {
            session_id: String::new(),
            path: target.to_string_lossy().into_owned(),
            file_size: self.file_size,
            version: self.version,
        })
    }
}

fn replace_with_retry(temp_path: &Path, target: &Path) -> Result<(), TextCoreError> {
    let mut last_error = None;
    for attempt in 0..5 {
        match atomic_replace(temp_path, target) {
            Ok(()) => return Ok(()),
            Err(error) if matches!(error.raw_os_error(), Some(32) | Some(33)) && attempt < 4 => {
                last_error = Some(error);
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(error) => return Err(TextCoreError::Io(error)),
        }
    }
    Err(TextCoreError::Io(
        last_error.expect("retry loop records an error"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_edits_and_saves_plain_text() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("main.py");
        fs::write(&path, "def main():\n    print('hello')\n").unwrap();

        let mut document = TextDocument::open(path.clone()).unwrap();
        let info = document.info("text-1".into());
        assert_eq!(info.format, "text");
        assert_eq!(info.total_lines, Some(2));
        assert!(!info.dirty);

        document.set_content("print('updated')\n".to_string());
        let result = document.save(None).unwrap();
        assert_eq!(result.path, path.to_string_lossy());
        assert_eq!(fs::read_to_string(&path).unwrap(), "print('updated')\n");
        assert!(!document.info("text-1".into()).dirty);
    }

    #[test]
    fn creates_a_new_text_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.txt");
        let document = TextDocument::create(path.clone(), "new file\n".to_string()).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new file\n");
        let info = document.info("plain-1".into());
        assert_eq!(info.path, path.to_string_lossy());
        assert!(!info.dirty);
    }

    #[test]
    fn rejects_binary_and_invalid_utf8() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("binary.txt");
        fs::write(&binary, b"hello\0world").unwrap();
        assert!(matches!(
            TextDocument::open(binary),
            Err(TextCoreError::Binary)
        ));

        let invalid = dir.path().join("invalid.txt");
        fs::write(&invalid, [0xff, 0xfe, 0x00, 0x01]).unwrap();
        assert!(matches!(
            TextDocument::open(invalid),
            Err(TextCoreError::Binary | TextCoreError::InvalidUtf8)
        ));
    }
}
