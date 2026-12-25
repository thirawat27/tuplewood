//! CSV in and out, JSON out, and bytes from and to files.

use std::borrow::Cow;
use std::path::Path;

use rusqlite::types::{Value, ValueRef};

use crate::build::{Table, quote};
use crate::schema::together;
use crate::store::{MAX_BYTES, Store, csv_line, new_part, plain, put_in_place, put_text};
use crate::{DbError, Result, bail};

/// How a program that does not guess UTF-8 (Excel) is told of it.
const BOM: &[u8] = b"\xEF\xBB\xBF";

const HEX: &[u8; 16] = b"0123456789abcdef";

fn read_file(path: &Path, max: u64) -> Result<Vec<u8>> {
    let cannot = |e: std::io::Error| DbError::new(format!("cannot read {}: {e}", path.display()));
    let about = std::fs::metadata(path).map_err(cannot)?;
    if !about.is_file() {
        bail!("cannot read {}: it is not a file", path.display());
    }
    if about.len() > max {
        bail!("{} is too large: {} bytes, and {max} are possible", path.display(), about.len());
    }
    std::fs::read(path).map_err(cannot)
}

/// Writes a file that is complete or, when that fails, is as it was.
fn write_file(path: &Path, parts: &[&[u8]]) -> Result<()> {
    use std::io::Write;
    if path.as_os_str().is_empty() {
        bail!("the file to write needs a name");
    }
    let part = new_part(path);
    let written = std::fs::File::create(&part).and_then(|mut f| parts.iter().try_for_each(|p| f.write_all(p)));
    let done = written.map_err(|e| DbError::new(format!("cannot write {}: {e}", path.display()))).and_then(|()| put_in_place(&part, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

// ------------------------------------------------------------ reading CSV

struct Field<'a> {
    text: Cow<'a, [u8]>,
    quoted: bool,
}

/// The lines of a CSV text (RFC 4180), with any line ends; empty lines are left out.
struct Lines<'a> {
    rest: &'a [u8],
    comma: u8,
    line: usize,
}

impl<'a> Lines<'a> {
    /// Puts the next line that is not empty in `fields`, and gives its number; nothing at the end.
    fn next(&mut self, fields: &mut Vec<Field<'a>>) -> Result<Option<usize>> {
        while !self.rest.is_empty() {
            let line = self.line;
            fields.clear();
            while self.field(fields)? {}
            if fields.len() > 1 || fields.iter().any(|f| f.quoted || !f.text.is_empty()) {
                return Ok(Some(line));
            }
        }
        Ok(None)
    }

    /// Reads one field and what ends it; true when another follows on the same line.
    fn field(&mut self, out: &mut Vec<Field<'a>>) -> Result<bool> {
        let (mut text, start) = (Cow::Borrowed(&b""[..]), self.line);
        let quoted = self.rest.first() == Some(&b'"');
        if quoted {
            self.rest = &self.rest[1..];
            loop {
                let Some(end) = self.rest.iter().position(|&b| b == b'"') else {
                    bail!("line {start}: a field starts with a quote and never ends");
                };
                // two quotes are one of the text: it goes along with what stands before it
                let two = self.rest.get(end + 1) == Some(&b'"');
                let part = &self.rest[..end + usize::from(two)];
                self.line += part.iter().filter(|&&b| b == b'\n').count();
                self.rest = &self.rest[part.len() + 1..];
                if text.is_empty() {
                    text = Cow::Borrowed(part);
                } else {
                    text.to_mut().extend_from_slice(part);
                }
                if !two {
                    break;
                }
            }
        }
        let end = self.rest.iter().position(|&b| b == self.comma || b == b'\n' || b == b'\r').unwrap_or(self.rest.len());
        if quoted && end > 0 {
            bail!("line {}: there is text behind the quote that ends a field", self.line);
        }
        if !quoted {
            text = Cow::Borrowed(&self.rest[..end]);
        }
        self.rest = &self.rest[end..];
        out.push(Field { text, quoted });
        let Some(&by) = self.rest.first() else { return Ok(false) };
        self.rest = &self.rest[1..];
        if by == self.comma {
            return Ok(true);
        }
        if by == b'\r' && self.rest.first() == Some(&b'\n') {
            self.rest = &self.rest[1..];
        }
        self.line += 1;
        Ok(false)
    }
}

/// What the texts of a column are, from the narrowest: a code such as 007 is not a number.
fn kind_of(text: &str) -> &'static str {
    if text.parse::<i64>().is_ok_and(|n| n.to_string() == text) {
        return "INTEGER";
    }
    let (whole, part) = text.strip_prefix('-').unwrap_or(text).split_once('.').unwrap_or(("", ""));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if digits(whole) && digits(part) && (whole == "0" || !whole.starts_with('0')) && text.len() <= 17 { "REAL" } else { "TEXT" }
}

fn utf8(b: &[u8], line: usize) -> Result<&str> {
    match std::str::from_utf8(b) {
        Ok(s) => Ok(s),
        Err(_) => bail!("line {line}: the text is not UTF-8; save the file as CSV UTF-8"),
    }
}

impl Store {
    pub fn load_csv(&self, db: i32, table: &str, file: &Path, comma: &str) -> Result<i64> {
        let text = read_file(file, 1 << 31)?;
        self.import_csv(db, table, &text, comma, None).map_err(|e| DbError(format!("{}: {}", file.display(), e.0), e.1))
    }

    /// Adds the lines of a CSV text to a table, all or none; how many there were. The first line
    /// has the names of the columns. A table that is not there is made. An empty field is NULL,
    /// and "" an empty text.
    ///
    /// `frame` is for the CSV of a dataframe: a letter for each column, T where a new table gets
    /// a TEXT and N where a number. There "" is NULL too: a frame knows no empty text.
    pub fn import_csv(&self, db: i32, table: &str, text: &[u8], comma: &str, frame: Option<&str>) -> Result<i64> {
        let &[comma] = comma.as_bytes() else { bail!("the separator of CSV is one character, such as , or ; or a tab") };
        if matches!(comma, b'"' | b'\r' | b'\n') || !comma.is_ascii() {
            bail!("the separator of CSV cannot be a quote or a line end");
        }
        let conn = &self.db(db)?.conn;
        let t = Table::read(conn, table)?;
        let mut lines = Lines { rest: text.strip_prefix(BOM).unwrap_or(text), comma, line: 1 };
        let (mut head, mut fields) = (Vec::new(), Vec::new());
        let Some(line) = lines.next(&mut head)? else { bail!("the CSV is empty: its first line must have the names of the columns") };
        let mut names: Vec<&str> = Vec::new();
        for f in &head {
            let name = utf8(&f.text, line)?.trim();
            if name.is_empty() {
                bail!("line {line}: column {} has no name", names.len() + 1);
            }
            if names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                bail!("line {line}: two columns have the name '{name}'");
            }
            names.push(name);
        }
        let cols = names.iter().map(|n| quote(n)).collect::<Result<Vec<_>>>()?;
        let is_new = t.columns(conn).is_err();
        together(conn, |conn| {
            if is_new {
                let kinds = match frame {
                    // NUMERIC keeps 20 as a whole number and 0.5 as a fraction
                    Some(f) => f.chars().map(|c| if c == 'T' { "TEXT" } else { "NUMERIC" }).collect(),
                    None => kinds(Lines { ..lines }, names.len())?,
                };
                if kinds.len() != cols.len() {
                    bail!("the frame has {} columns, and its types are of {}", cols.len(), kinds.len());
                }
                let made: Vec<String> = cols.iter().zip(kinds).map(|(c, k)| format!("{c} {k}")).collect();
                conn.execute(&format!("CREATE TABLE {} ({})", t.sql()?, made.join(", ")), [])?;
            }
            let marks = vec!["?"; cols.len()].join(", ");
            let mut st = conn.prepare(&format!("INSERT INTO {} ({}) VALUES ({marks})", t.sql()?, cols.join(", ")))?;
            let mut count = 0;
            while let Some(line) = lines.next(&mut fields)? {
                if fields.len() != cols.len() {
                    bail!("line {line} has {} fields, and the first line {}", fields.len(), cols.len());
                }
                for (i, f) in fields.iter().enumerate() {
                    let v = if f.text.is_empty() && (frame.is_some() || !f.quoted) { None } else { Some(utf8(&f.text, line)?) };
                    st.raw_bind_parameter(i + 1, v)?;
                }
                st.raw_execute().map_err(|e| {
                    let e = DbError::from(e);
                    DbError(format!("line {line}: {}", e.0), e.1)
                })?;
                count += 1;
            }
            Ok(count)
        })
    }

    // -------------------------------------------------------- writing

    /// What a reader of the CSV that finds the types of the columns itself (dataframe) has to
    /// know: T for each column that has a text, so that a code such as 007 stays one, and N for
    /// the others; then a line end and the line with the names.
    pub fn frame_head(&mut self, query: i32) -> Result<Vec<u8>> {
        let q = self.ready(query)?;
        if q.names.is_empty() {
            bail!("the statement gives no columns, so there is no frame");
        }
        let mut out = vec![b'N'; q.names.len()];
        for row in q.cells.rows(q.names.len()) {
            for (kind, v) in out.iter_mut().zip(row) {
                if matches!(v, ValueRef::Text(_) | ValueRef::Blob(_)) {
                    *kind = b'T';
                }
            }
        }
        out.push(b'\n');
        csv_line(&mut out, q.names.iter().map(|n| ValueRef::Text(n.as_bytes())));
        Ok(out)
    }

    pub fn save_csv(&mut self, query: i32, file: &Path, bom: bool) -> Result<()> {
        let text = self.csv(query)?;
        write_file(file, &[if bom { BOM } else { b"" }, &text])
    }

    pub fn save_json(&mut self, query: i32, file: &Path) -> Result<()> {
        let text = self.json(query)?;
        write_file(file, &[&text])
    }

    /// The whole result as a JSON array with an object for each row. Bytes are written in hex.
    pub fn json(&mut self, query: i32) -> Result<Vec<u8>> {
        let q = self.ready(query)?;
        // what stands before each value: {"name": and ,"price":
        let mut before: Vec<Vec<u8>> = Vec::new();
        for n in &q.names {
            let mut s = vec![if before.is_empty() { b'{' } else { b',' }];
            json_text(&mut s, n.as_bytes());
            s.push(b':');
            before.push(s);
        }
        let mut out = b"[".to_vec();
        for (r, row) in q.cells.rows(before.len()).enumerate() {
            out.extend_from_slice(if r == 0 { b"\n" } else { b",\n" });
            for (before, v) in before.iter().zip(row) {
                out.extend_from_slice(before);
                match v {
                    ValueRef::Null => out.extend_from_slice(b"null"),
                    ValueRef::Real(f) if !f.is_finite() => out.extend_from_slice(b"null"),
                    ValueRef::Integer(_) | ValueRef::Real(_) => put_text(&mut out, v),
                    ValueRef::Text(s) => json_text(&mut out, s),
                    ValueRef::Blob(b) => {
                        out.push(b'"');
                        out.extend(b.iter().flat_map(|b| [HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]]));
                        out.push(b'"');
                    }
                }
            }
            out.push(b'}');
        }
        out.extend_from_slice(if q.cells.is_empty() { b"]\n" } else { b"\n]\n" });
        Ok(out)
    }

    /// Sets a value to the bytes of a file.
    pub fn set_file(&mut self, query: i32, name: &str, file: &Path) -> Result<()> {
        let bytes = read_file(file, MAX_BYTES as u64)?;
        self.set(query, name, Value::Blob(bytes))
    }

    /// Writes a value of this row to a file, as it is.
    pub fn save_file(&self, query: i32, name: &str, file: &Path) -> Result<()> {
        let v = self.cell(query, name)?;
        if v == ValueRef::Null {
            bail!("'{name}' has no value in this row, so there is nothing to write");
        }
        write_file(file, &[plain(v, &mut Vec::new())])
    }

    /// Only one page of the rows, from page 1; a size of 0 is all of them.
    pub fn page(&mut self, query: i32, number: i64, size: i64) -> Result<()> {
        if number < 1 || size < 0 {
            bail!("Page needs a number from 1 and a size from 0, not {number} and {size}");
        }
        let q = self.query_mut(query)?;
        q.page = (size > 0).then(|| (size, (number - 1).saturating_mul(size)));
        q.ran = false;
        Ok(())
    }
}

/// The types of the columns of a table made from the lines.
fn kinds(mut lines: Lines<'_>, count: usize) -> Result<Vec<&'static str>> {
    let mut found: Vec<Option<&'static str>> = vec![None; count];
    let mut fields = Vec::new();
    while let Some(line) = lines.next(&mut fields)? {
        for (kind, f) in found.iter_mut().zip(&fields) {
            if f.text.is_empty() || *kind == Some("TEXT") {
                continue;
            }
            let this = kind_of(utf8(&f.text, line)?);
            *kind = Some(match *kind {
                Some(before) if before != this => {
                    if this == "TEXT" {
                        "TEXT"
                    } else {
                        "REAL"
                    }
                }
                _ => this,
            });
        }
    }
    Ok(found.into_iter().map(|k| k.unwrap_or("TEXT")).collect())
}

/// Adds a text with its quotes.
fn json_text(out: &mut Vec<u8>, s: &[u8]) {
    out.push(b'"');
    let mut rest = s;
    while let Some(i) = rest.iter().position(|&b| b < b' ' || b == b'"' || b == b'\\') {
        out.extend_from_slice(&rest[..i]);
        match rest[i] {
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\t' => out.extend_from_slice(b"\\t"),
            b if b < b' ' => out.extend_from_slice(&[b'\\', b'u', b'0', b'0', HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]]),
            b => out.extend_from_slice(&[b'\\', b]),
        }
        rest = &rest[i + 1..];
    }
    out.extend_from_slice(rest);
    out.push(b'"');
}
