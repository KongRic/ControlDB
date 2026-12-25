use std::fs::{self, File};
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{DbmError, DbmResult};
use crate::model::{CellValue, DatabaseKind, QueryResult};

fn build_export_path(prefix: &str, ext: &str) -> DbmResult<PathBuf> {
    let dir = dirs::download_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| DbmError::Storage("Cannot determine Downloads directory".into()))?;
    fs::create_dir_all(&dir)
        .map_err(|e| DbmError::Storage(format!("Failed to create export dir: {e}")))?;

    let safe_prefix: String = prefix
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe_prefix = if safe_prefix.trim_matches('_').is_empty() {
        "query".to_string()
    } else {
        safe_prefix
    };
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Ok(dir.join(format!("dbm_{safe_prefix}_{ts}.{ext}")))
}

/// Stream a tabular `QueryResult` directly to disk as a JSON array of objects
/// without buffering the entire serialized JSON payload in memory.
pub fn export_query_result_json(prefix: &str, result: &QueryResult) -> DbmResult<PathBuf> {
    let path = build_export_path(prefix, "json")?;
    let file = File::create(&path)
        .map_err(|e| DbmError::Storage(format!("Failed to create {}: {e}", path.display())))?;
    let mut writer = BufWriter::with_capacity(64 * 1024, file);
    let map_io = |e: std::io::Error| {
        DbmError::Storage(format!("Failed to write {}: {e}", path.display()))
    };

    writer.write_all(b"[\n").map_err(&map_io)?;
    let total = result.rows.len();
    for (row_idx, row) in result.rows.iter().enumerate() {
        writer.write_all(b"  ").map_err(&map_io)?;
        let mut obj = serde_json::Map::with_capacity(result.columns.len());
        for (idx, col) in result.columns.iter().enumerate() {
            let val = match row.get(idx) {
                None | Some(CellValue::Null) => serde_json::Value::Null,
                Some(CellValue::Bool(b)) => serde_json::Value::Bool(*b),
                Some(CellValue::Int(v)) => serde_json::Value::Number((*v).into()),
                Some(CellValue::UInt(v)) => serde_json::Value::Number((*v).into()),
                Some(CellValue::Float(v)) => serde_json::Number::from_f64(*v)
                    .map(serde_json::Value::Number)
                    .unwrap_or_else(|| serde_json::Value::String(v.to_string())),
                Some(cell) => serde_json::Value::String(cell.display_text()),
            };
            obj.insert(col.name.clone(), val);
        }
        serde_json::to_writer(&mut writer, &serde_json::Value::Object(obj))
            .map_err(|e| DbmError::Storage(format!("Failed to serialize JSON row: {e}")))?;
        if row_idx + 1 < total {
            writer.write_all(b",\n").map_err(&map_io)?;
        } else {
            writer.write_all(b"\n").map_err(&map_io)?;
        }
    }
    writer.write_all(b"]\n").map_err(&map_io)?;
    writer.flush().map_err(&map_io)?;
    Ok(path)
}

/// Stream a tabular `QueryResult` directly to disk as executable SQL `INSERT INTO ... VALUES ...;`
/// statements (O(1) memory overhead even for large result sets).
pub fn export_query_result_sql_inserts(
    prefix: &str,
    kind: DatabaseKind,
    table_ref: &str,
    result: &QueryResult,
) -> DbmResult<PathBuf> {
    let path = build_export_path(prefix, "sql")?;
    let file = File::create(&path)
        .map_err(|e| DbmError::Storage(format!("Failed to create {}: {e}", path.display())))?;
    let mut writer = BufWriter::with_capacity(64 * 1024, file);
    let map_io = |e: std::io::Error| {
        DbmError::Storage(format!("Failed to write {}: {e}", path.display()))
    };

    let cols_sql = result
        .columns
        .iter()
        .map(|c| kind.quote_ident(&c.name))
        .collect::<Vec<_>>()
        .join(", ");

    writeln!(
        writer,
        "-- Exported by ControlDB ({} rows)\n",
        result.rows.len()
    )
    .map_err(&map_io)?;

    for row in &result.rows {
        write!(writer, "INSERT INTO {table_ref} ({cols_sql}) VALUES (").map_err(&map_io)?;
        for idx in 0..result.columns.len() {
            if idx > 0 {
                writer.write_all(b", ").map_err(&map_io)?;
            }
            match row.get(idx) {
                None | Some(CellValue::Null) => writer.write_all(b"NULL").map_err(&map_io)?,
                Some(CellValue::Bool(b)) => writer
                    .write_all(if *b { b"TRUE" } else { b"FALSE" })
                    .map_err(&map_io)?,
                Some(CellValue::Int(v)) => write!(writer, "{v}").map_err(&map_io)?,
                Some(CellValue::UInt(v)) => write!(writer, "{v}").map_err(&map_io)?,
                Some(CellValue::Float(v)) => write!(writer, "{v}").map_err(&map_io)?,
                Some(cell) => {
                    writer.write_all(b"'").map_err(&map_io)?;
                    write_sql_escaped(&mut writer, &cell.display_text()).map_err(&map_io)?;
                    writer.write_all(b"'").map_err(&map_io)?;
                }
            }
        }
        writer.write_all(b");\n").map_err(&map_io)?;
    }

    writer.flush().map_err(&map_io)?;
    Ok(path)
}

fn write_sql_escaped<W: Write>(out: &mut W, value: &str) -> std::io::Result<()> {
    for ch in value.chars() {
        if ch == '\'' {
            out.write_all(b"''")?;
        } else {
            let mut buf = [0u8; 4];
            out.write_all(ch.encode_utf8(&mut buf).as_bytes())?;
        }
    }
    Ok(())
}

/// Stream a tabular `QueryResult` directly to disk as an Excel `.xlsx` file using a streaming
/// stored-ZIP writer with incremental CRC32 and header back-patching (zero full-sheet buffering).
pub fn export_query_result_xlsx(prefix: &str, result: &QueryResult) -> DbmResult<PathBuf> {
    let path = build_export_path(prefix, "xlsx")?;

    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
</Types>"#;

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

    let workbook_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
    <sheet name="QueryResult" sheetId="1" r:id="rId1"/>
  </sheets>
</workbook>"#;

    let workbook_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
</Relationships>"#;

    let file = File::create(&path)
        .map_err(|e| DbmError::Storage(format!("Failed to create {}: {e}", path.display())))?;
    let mut zip = StreamingStoredZip::new(BufWriter::with_capacity(64 * 1024, file));
    let map_io = |e: std::io::Error| {
        DbmError::Storage(format!("Failed to write {}: {e}", path.display()))
    };

    zip.write_static_entry("[Content_Types].xml", content_types.as_bytes())
        .map_err(&map_io)?;
    zip.write_static_entry("_rels/.rels", root_rels.as_bytes())
        .map_err(&map_io)?;
    zip.write_static_entry("xl/workbook.xml", workbook_xml.as_bytes())
        .map_err(&map_io)?;
    zip.write_static_entry("xl/_rels/workbook.xml.rels", workbook_rels.as_bytes())
        .map_err(&map_io)?;

    zip.write_streaming_entry("xl/worksheets/sheet1.xml", |sheet| {
        sheet.write_all(
            br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
"#,
        )?;

        let col_letters: Vec<String> = (0..result.columns.len()).map(excel_col_name).collect();

        // Header row (row 1)
        sheet.write_all(b"    <row r=\"1\">")?;
        for (col_idx, col) in result.columns.iter().enumerate() {
            write!(
                sheet,
                "<c r=\"{}1\" t=\"inlineStr\"><is><t>",
                col_letters[col_idx]
            )?;
            write_xml_escaped(sheet, &col.name)?;
            sheet.write_all(b"</t></is></c>")?;
        }
        sheet.write_all(b"</row>\n")?;

        // Data rows (row 2+)
        for (row_idx, row) in result.rows.iter().enumerate() {
            let r = row_idx + 2;
            write!(sheet, "    <row r=\"{r}\">")?;
            for (col_idx, cell) in row.iter().enumerate() {
                let col_let = col_letters
                    .get(col_idx)
                    .map(String::as_str)
                    .unwrap_or("A");
                match cell {
                    CellValue::Null => {}
                    CellValue::Int(v) => {
                        write!(sheet, "<c r=\"{col_let}{r}\" t=\"n\"><v>{v}</v></c>")?;
                    }
                    CellValue::UInt(v) => {
                        write!(sheet, "<c r=\"{col_let}{r}\" t=\"n\"><v>{v}</v></c>")?;
                    }
                    CellValue::Float(v) if v.is_finite() => {
                        write!(sheet, "<c r=\"{col_let}{r}\" t=\"n\"><v>{v}</v></c>")?;
                    }
                    CellValue::Bool(b) => {
                        let v = if *b { 1 } else { 0 };
                        write!(sheet, "<c r=\"{col_let}{r}\" t=\"b\"><v>{v}</v></c>")?;
                    }
                    other => {
                        write!(sheet, "<c r=\"{col_let}{r}\" t=\"inlineStr\"><is><t>")?;
                        write_xml_escaped(sheet, &other.display_text())?;
                        sheet.write_all(b"</t></is></c>")?;
                    }
                }
            }
            sheet.write_all(b"</row>\n")?;
        }

        sheet.write_all(b"  </sheetData>\n</worksheet>")
    })
    .map_err(&map_io)?;

    zip.finish().map_err(&map_io)?;
    Ok(path)
}

fn excel_col_name(mut index: usize) -> String {
    let mut name = String::new();
    loop {
        let rem = index % 26;
        name.push((b'A' + rem as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name.chars().rev().collect()
}

fn write_xml_escaped<W: Write + ?Sized>(out: &mut W, input: &str) -> std::io::Result<()> {
    for ch in input.chars() {
        match ch {
            '&' => out.write_all(b"&amp;")?,
            '<' => out.write_all(b"&lt;")?,
            '>' => out.write_all(b"&gt;")?,
            '"' => out.write_all(b"&quot;")?,
            '\'' => out.write_all(b"&apos;")?,
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' && c != '\r' => {}
            c => {
                let mut buf = [0u8; 4];
                out.write_all(c.encode_utf8(&mut buf).as_bytes())?;
            }
        }
    }
    Ok(())
}

struct Crc32Writer<'a, W: Write> {
    inner: &'a mut W,
    crc: u32,
    bytes_written: u32,
}

impl<'a, W: Write> Crc32Writer<'a, W> {
    fn new(inner: &'a mut W) -> Self {
        Self {
            inner,
            crc: 0xFFFF_FFFF,
            bytes_written: 0,
        }
    }

    fn finalize(self) -> (u32, u32) {
        (!self.crc, self.bytes_written)
    }
}

impl<W: Write> Write for Crc32Writer<'_, W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        for &byte in &buf[..n] {
            self.crc ^= byte as u32;
            for _ in 0..8 {
                if self.crc & 1 != 0 {
                    self.crc = (self.crc >> 1) ^ 0xEDB8_8320;
                } else {
                    self.crc >>= 1;
                }
            }
        }
        self.bytes_written = self.bytes_written.wrapping_add(n as u32);
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

struct ZipCentralEntry {
    name: Vec<u8>,
    crc: u32,
    size: u32,
    offset: u32,
}

struct StreamingStoredZip<W: Write + Seek> {
    writer: W,
    entries: Vec<ZipCentralEntry>,
}

impl<W: Write + Seek> StreamingStoredZip<W> {
    fn new(writer: W) -> Self {
        Self {
            writer,
            entries: Vec::new(),
        }
    }

    fn write_static_entry(&mut self, name: &str, data: &[u8]) -> std::io::Result<()> {
        self.write_streaming_entry(name, |w| w.write_all(data))
    }

    fn write_streaming_entry<F>(&mut self, name: &str, write_body: F) -> std::io::Result<()>
    where
        F: FnOnce(&mut dyn Write) -> std::io::Result<()>,
    {
        let name_bytes = name.as_bytes();
        let offset = self.writer.stream_position()? as u32;

        // Local file header with placeholder CRC + sizes (patched right after streaming body)
        self.writer.write_all(&0x0403_4b50u32.to_le_bytes())?;
        self.writer.write_all(&20u16.to_le_bytes())?; // version needed
        self.writer.write_all(&0u16.to_le_bytes())?; // flags
        self.writer.write_all(&0u16.to_le_bytes())?; // compression: stored
        self.writer.write_all(&0u16.to_le_bytes())?; // mod time
        self.writer.write_all(&0u16.to_le_bytes())?; // mod date
        let crc_pos = self.writer.stream_position()?;
        self.writer.write_all(&0u32.to_le_bytes())?; // crc placeholder
        self.writer.write_all(&0u32.to_le_bytes())?; // compressed size placeholder
        self.writer.write_all(&0u32.to_le_bytes())?; // uncompressed size placeholder
        self.writer
            .write_all(&(name_bytes.len() as u16).to_le_bytes())?;
        self.writer.write_all(&0u16.to_le_bytes())?; // extra len
        self.writer.write_all(name_bytes)?;

        let (crc, size) = {
            let mut crc_writer = Crc32Writer::new(&mut self.writer);
            write_body(&mut crc_writer)?;
            crc_writer.finalize()
        };

        let end_pos = self.writer.stream_position()?;
        self.writer.seek(SeekFrom::Start(crc_pos))?;
        self.writer.write_all(&crc.to_le_bytes())?;
        self.writer.write_all(&size.to_le_bytes())?;
        self.writer.write_all(&size.to_le_bytes())?;
        self.writer.seek(SeekFrom::Start(end_pos))?;

        self.entries.push(ZipCentralEntry {
            name: name_bytes.to_vec(),
            crc,
            size,
            offset,
        });
        Ok(())
    }

    fn finish(mut self) -> std::io::Result<()> {
        let central_offset = self.writer.stream_position()? as u32;
        for entry in &self.entries {
            self.writer.write_all(&0x0201_4b50u32.to_le_bytes())?;
            self.writer.write_all(&20u16.to_le_bytes())?; // version made by
            self.writer.write_all(&20u16.to_le_bytes())?; // version needed
            self.writer.write_all(&0u16.to_le_bytes())?; // flags
            self.writer.write_all(&0u16.to_le_bytes())?; // compression: stored
            self.writer.write_all(&0u16.to_le_bytes())?; // mod time
            self.writer.write_all(&0u16.to_le_bytes())?; // mod date
            self.writer.write_all(&entry.crc.to_le_bytes())?;
            self.writer.write_all(&entry.size.to_le_bytes())?;
            self.writer.write_all(&entry.size.to_le_bytes())?;
            self.writer
                .write_all(&(entry.name.len() as u16).to_le_bytes())?;
            self.writer.write_all(&0u16.to_le_bytes())?; // extra len
            self.writer.write_all(&0u16.to_le_bytes())?; // comment len
            self.writer.write_all(&0u16.to_le_bytes())?; // disk start
            self.writer.write_all(&0u16.to_le_bytes())?; // internal attrs
            self.writer.write_all(&0u32.to_le_bytes())?; // external attrs
            self.writer.write_all(&entry.offset.to_le_bytes())?;
            self.writer.write_all(&entry.name)?;
        }
        let central_end = self.writer.stream_position()? as u32;
        let central_size = central_end.wrapping_sub(central_offset);

        // End of central directory record
        self.writer.write_all(&0x0605_4b50u32.to_le_bytes())?;
        self.writer.write_all(&0u16.to_le_bytes())?;
        self.writer.write_all(&0u16.to_le_bytes())?;
        self.writer
            .write_all(&(self.entries.len() as u16).to_le_bytes())?;
        self.writer
            .write_all(&(self.entries.len() as u16).to_le_bytes())?;
        self.writer.write_all(&central_size.to_le_bytes())?;
        self.writer.write_all(&central_offset.to_le_bytes())?;
        self.writer.write_all(&0u16.to_le_bytes())?;
        self.writer.flush()
    }
}

/// Parse an RFC-4180 CSV file (stripping optional UTF-8 BOM) into `(columns, rows)` for table import.
pub fn parse_csv_for_import(content: &str) -> DbmResult<(Vec<String>, Vec<Vec<Option<String>>>)> {
    let text = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    let mut records: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
        } else {
            match ch {
                '"' if field.is_empty() => in_quotes = true,
                ',' => {
                    row.push(std::mem::take(&mut field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    if !(row.len() == 1 && row[0].is_empty()) {
                        records.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    if !(row.len() == 1 && row[0].is_empty()) {
                        records.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                other => field.push(other),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if !(row.len() == 1 && row[0].is_empty()) {
            records.push(row);
        }
    }

    if records.is_empty() {
        return Err(DbmError::Storage("CSV file is empty".into()));
    }
    let columns: Vec<String> = records[0]
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if columns.is_empty() {
        return Err(DbmError::Storage("CSV header row has no column names".into()));
    }
    let data_rows = records[1..]
        .iter()
        .map(|r| {
            (0..columns.len())
                .map(|i| {
                    let v = r.get(i).cloned().unwrap_or_default();
                    if v.is_empty() || v.eq_ignore_ascii_case("NULL") {
                        None
                    } else {
                        Some(v)
                    }
                })
                .collect()
        })
        .collect();
    Ok((columns, data_rows))
}

/// Parse a JSON array of objects into `(columns, rows)` for table import.
pub fn parse_json_for_import(content: &str) -> DbmResult<(Vec<String>, Vec<Vec<Option<String>>>)> {
    let val: serde_json::Value = serde_json::from_str(content)
        .map_err(|e| DbmError::Storage(format!("Invalid JSON: {e}")))?;
    let arr = val
        .as_array()
        .ok_or_else(|| DbmError::Storage("JSON import expects a top-level array of objects".into()))?;
    if arr.is_empty() {
        return Err(DbmError::Storage("JSON array is empty".into()));
    }
    let mut columns: Vec<String> = Vec::new();
    for item in arr {
        if let Some(obj) = item.as_object() {
            for k in obj.keys() {
                if !columns.contains(k) {
                    columns.push(k.clone());
                }
            }
        }
    }
    if columns.is_empty() {
        return Err(DbmError::Storage("No object fields found in JSON array".into()));
    }
    let mut rows = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let row = columns
            .iter()
            .map(|col| match obj.get(col) {
                None | Some(serde_json::Value::Null) => None,
                Some(serde_json::Value::String(s)) => Some(s.clone()),
                Some(other) => Some(other.to_string()),
            })
            .collect();
        rows.push(row);
    }
    Ok((columns, rows))
}

/// Build batched `INSERT INTO ... VALUES (...), (...);` statements from imported rows.
pub fn build_batch_insert_statements(
    kind: DatabaseKind,
    qualified_table: &str,
    columns: &[String],
    rows: &[Vec<Option<String>>],
    batch_size: usize,
) -> Vec<String> {
    if columns.is_empty() || rows.is_empty() {
        return Vec::new();
    }
    let cols_sql = columns
        .iter()
        .map(|c| kind.quote_ident(c))
        .collect::<Vec<_>>()
        .join(", ");
    let step = batch_size.max(1);
    let mut stmts = Vec::new();

    for chunk in rows.chunks(step) {
        let tuples = chunk
            .iter()
            .map(|r| {
                let vals = (0..columns.len())
                    .map(|idx| match r.get(idx).and_then(|v| v.as_deref()) {
                        None => "NULL".to_string(),
                        Some(v) => format!("'{}'", v.replace('\'', "''")),
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("({vals})")
            })
            .collect::<Vec<_>>()
            .join(", ");
        stmts.push(format!(
            "INSERT INTO {qualified_table} ({cols_sql}) VALUES {tuples};"
        ));
    }
    stmts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_csv_handles_bom_quotes_escaped_quotes_and_nulls() {
        let csv = "\u{FEFF}id,name,note\r\n1,\"Alice, \"\"A\"\"\",NULL\r\n2,Bob,\r\n";
        let (cols, rows) = parse_csv_for_import(csv).expect("valid csv");
        assert_eq!(cols, vec!["id", "name", "note"]);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            vec![
                Some("1".to_string()),
                Some("Alice, \"A\"".to_string()),
                None
            ]
        );
        assert_eq!(
            rows[1],
            vec![Some("2".to_string()), Some("Bob".to_string()), None]
        );
    }

    #[test]
    fn parse_csv_rejects_empty_input() {
        assert!(parse_csv_for_import("").is_err());
        assert!(parse_csv_for_import("\n\r\n").is_err());
    }

    #[test]
    fn parse_json_merges_sparse_keys_and_handles_types() {
        let json = r#"[
            {"id": 1, "name": "Alice", "active": true},
            {"id": 2, "name": null, "extra": "x"}
        ]"#;
        let (cols, rows) = parse_json_for_import(json).expect("valid json");
        assert_eq!(cols, vec!["id", "name", "active", "extra"]);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            vec![
                Some("1".to_string()),
                Some("Alice".to_string()),
                Some("true".to_string()),
                None
            ]
        );
        assert_eq!(
            rows[1],
            vec![
                Some("2".to_string()),
                None,
                None,
                Some("x".to_string())
            ]
        );
    }

    #[test]
    fn build_batch_insert_escapes_and_batches_by_dialect() {
        let cols = vec!["id".to_string(), "name".to_string()];
        let rows = vec![
            vec![Some("1".to_string()), Some("O'Brien".to_string())],
            vec![Some("2".to_string()), None],
            vec![Some("3".to_string()), Some("Carol".to_string())],
        ];

        let mysql_stmts =
            build_batch_insert_statements(DatabaseKind::MySql, "`app`.`users`", &cols, &rows, 2);
        assert_eq!(mysql_stmts.len(), 2);
        assert_eq!(
            mysql_stmts[0],
            "INSERT INTO `app`.`users` (`id`, `name`) VALUES ('1', 'O''Brien'), ('2', NULL);"
        );
        assert_eq!(
            mysql_stmts[1],
            "INSERT INTO `app`.`users` (`id`, `name`) VALUES ('3', 'Carol');"
        );

        let pg_stmts = build_batch_insert_statements(
            DatabaseKind::PostgreSql,
            "\"public\".\"users\"",
            &cols,
            &rows[..1],
            10,
        );
        assert_eq!(
            pg_stmts,
            vec!["INSERT INTO \"public\".\"users\" (\"id\", \"name\") VALUES ('1', 'O''Brien');"]
        );
    }

    #[test]
    fn excel_col_name_handles_single_and_multi_letter_columns() {
        assert_eq!(excel_col_name(0), "A");
        assert_eq!(excel_col_name(25), "Z");
        assert_eq!(excel_col_name(26), "AA");
        assert_eq!(excel_col_name(27), "AB");
        assert_eq!(excel_col_name(701), "ZZ");
        assert_eq!(excel_col_name(702), "AAA");
    }
}

