//! The file watcher and channel share one ordered, bounded history. Only
//! approved fields cross into the UI, never raw JSON or arbitrary headers.
use crate::discovery::{Error, log_file, private_dir, state_dir};
use observation::{Request, RequestFields, Requests};
use serde_json::Value;
use std::{
    cell::OnceCell,
    collections::{HashMap, HashSet, VecDeque},
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    os::unix::fs::MetadataExt,
    path::Path,
    sync::Arc,
};

const INITIAL: usize = 5000;
const CAP: usize = 50_000;
const MAX_LINE: u64 = 64 * 1024;
const FILE: &str = "gateway-access.log";
type FileId = (u64, u64);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Position {
    boot: u64,
    seq: u64,
}

fn position(id: &str) -> Option<Position> {
    let (boot, seq) = id.split_once('-')?;
    if boot.len() != 16
        || !boot
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return None;
    }
    let seq = seq.parse::<u64>().ok()?;
    if seq == 0 {
        return None;
    }
    Some(Position {
        boot: u64::from_str_radix(boot, 16).ok()?,
        seq,
    })
}

#[derive(Debug)]
pub struct Row {
    request: Arc<Request>,
    pos: Option<Position>,
}

impl Row {
    fn parse(value: &Value, legacy: Option<String>) -> Option<Self> {
        if value["v"] != 1 {
            return None;
        }
        let (id, pos) = match value.get("id") {
            Some(id) => {
                let id = id.as_str()?;
                (id.to_owned(), Some(position(id)?))
            }
            None => (legacy?, None),
        };
        let field = |key: &str| value[key].as_str().map(str::to_owned);
        Some(Self {
            pos,
            request: RequestFields {
                id,
                time: field("time"),
                protocol: field("protocol"),
                method: field("method"),
                path: field("path"),
                status: value["status"].as_u64(),
                admitted_as: field("admitted_as"),
                outcome: field("outcome"),
                dropped_before: value["dropped_before"].as_u64().filter(|n| *n > 0),
                sequence_gap: None,
            }
            .into_shared(),
        })
    }
}

#[derive(Default)]
pub struct History {
    pub context: observation::AccessContext,
    rows: VecDeque<Row>,
    published: OnceCell<Requests>,
    ids: HashSet<String>,
    offsets: HashMap<FileId, u64>,
    started: bool,
    file_end: Option<Position>,
    first_live: Option<Position>,
    overlap: bool,
}

impl History {
    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter()
    }

    /// The UI uses the snapshot identity to decide whether to refilter.
    /// Duplicate frames and changes to the live label keep the same rows.
    pub fn published_rows(&self) -> Requests {
        self.published
            .get_or_init(|| self.rows().map(|r| r.request.clone()).collect())
            .clone()
    }

    pub fn is_live(&self) -> bool {
        self.overlap
    }
    pub fn disconnected(&mut self) {
        self.first_live = None;
        self.overlap = false;
    }

    fn add(&mut self, row: Row) {
        if !self.ids.insert(row.request.fields().id.clone()) {
            return;
        }
        let mut at = self.rows.len();
        if let Some(pos) = row.pos {
            // File events may fill a gap behind an already delivered batch.
            // Never sort random boot identifiers lexicographically.
            if let Some(last) = self
                .rows
                .iter()
                .rposition(|r| r.pos.is_some_and(|p| p.boot == pos.boot))
                && self.rows[last].pos.is_some_and(|p| p.seq > pos.seq)
            {
                at = last + 1;
                while at > 0
                    && self.rows[at - 1]
                        .pos
                        .is_some_and(|p| p.boot == pos.boot && p.seq > pos.seq)
                {
                    at -= 1;
                }
            }
        }
        if at == 0 && self.rows.len() == CAP {
            self.ids.remove(&row.request.fields().id);
            return;
        }
        self.published.take();
        self.rows.insert(at, row);
        self.gap(at);
        self.gap(at + 1);
        if self.rows.len() > CAP
            && let Some(old) = self.rows.pop_front()
        {
            self.ids.remove(&old.request.fields().id);
        }
    }

    fn gap(&mut self, i: usize) {
        if i == 0 || i >= self.rows.len() {
            return;
        }
        let Some(a) = self.rows[i - 1].pos else {
            return;
        };
        let row = &mut self.rows[i];
        let Some(b) = row.pos else { return };
        let distance = b.seq.saturating_sub(a.seq);
        let gap = (a.boot == b.boot && distance > 1).then(|| distance - 1);
        let fields = row.request.fields();
        if fields.sequence_gap != gap {
            row.request = RequestFields {
                sequence_gap: gap,
                ..fields.clone()
            }
            .into_shared();
        }
    }

    fn check_overlap(&mut self) {
        if let Some(join) = self.first_live {
            self.overlap = join.seq == 1
                || self
                    .file_end
                    .is_some_and(|p| p.boot == join.boot && p.seq.saturating_add(1) >= join.seq);
        }
    }

    pub fn live(&mut self, records: Vec<Value>) {
        for value in records {
            if let Some(row) = Row::parse(&value, None) {
                if self.first_live.is_none() {
                    self.first_live = row.pos;
                    self.check_overlap();
                }
                self.add(row);
            }
        }
    }

    /// Validate every retained rotation before reading any. Record file
    /// offsets by device and inode so renaming never replays legacy rows.
    pub fn follow(&mut self, state: &Path) -> Result<(), Error> {
        let state = state_dir(state)?;
        let logs = match private_dir(&state, "logs") {
            Ok(file) => file,
            Err(Error::Missing) => return Ok(()),
            Err(e) => return Err(e),
        };
        let mut files = Vec::new();
        for name in std::iter::once(FILE.to_owned()).chain((0..5).map(|n| format!("{FILE}.{n}"))) {
            let file = match log_file(&logs, &name) {
                Ok(f) => f,
                Err(Error::Missing) => continue,
                Err(e) => return Err(e),
            };
            let metadata = file.metadata().map_err(|_| Error::Unreadable)?;
            let id = (metadata.dev(), metadata.ino());
            if !files.iter().any(|(prior, _, _)| *prior == id) {
                files.push((id, file, metadata.len()));
            }
        }
        if self.overlap {
            return Ok(());
        }
        let mut remaining = if self.started { CAP } else { INITIAL };
        let mut batches = Vec::new();
        for (id, mut file, size) in files {
            let mut start = self
                .offsets
                .get(&id)
                .copied()
                .filter(|n| *n <= size)
                .unwrap_or(0);
            if !self.started {
                start = tail_start(&mut file, size, remaining).map_err(|_| Error::Unreadable)?;
            }
            let mut rows = VecDeque::new();
            file.seek(SeekFrom::Start(start))
                .map_err(|_| Error::Unreadable)?;
            let mut reader = BufReader::new(file.take(size - start));
            let mut line = Vec::new();
            loop {
                line.clear();
                let bytes = (&mut reader)
                    .take(MAX_LINE + 1)
                    .read_until(b'\n', &mut line)
                    .map_err(|_| Error::Unreadable)?;
                if bytes as u64 > MAX_LINE {
                    return Err(Error::Malformed);
                }
                if line.last() != Some(&b'\n') {
                    break;
                }
                let legacy = format!("file-{}-{}-{start}", id.0, id.1);
                if let Ok(value) = serde_json::from_slice(&line)
                    && let Some(row) = Row::parse(&value, Some(legacy))
                {
                    rows.push_back(row);
                    if rows.len() > remaining {
                        rows.pop_front();
                    }
                }
                start += bytes as u64;
            }
            remaining = remaining.saturating_sub(rows.len());
            batches.push((id, start, rows));
        }
        self.offsets.clear();
        for (id, offset, rows) in batches.into_iter().rev() {
            self.offsets.insert(id, offset);
            for row in rows {
                if row.pos.is_some() {
                    self.file_end = row.pos;
                }
                self.add(row);
            }
        }
        self.started = true;
        self.check_overlap();
        Ok(())
    }
}

// Scan backwards in blocks. The trailing incomplete line counts only after
// the writer appends its newline, including across a rename.
fn tail_start(file: &mut File, mut end: u64, limit: usize) -> std::io::Result<u64> {
    if limit == 0 {
        return Ok(end);
    }
    let mut block = [0u8; 16 * 1024];
    let mut lines = 0;
    while end > 0 {
        let n = end.min(block.len() as u64) as usize;
        end -= n as u64;
        file.seek(SeekFrom::Start(end))?;
        file.read_exact(&mut block[..n])?;
        for i in (0..n).rev() {
            if block[i] == b'\n' {
                lines += 1;
                if lines > limit {
                    return Ok(end + i as u64 + 1);
                }
            }
        }
    }
    Ok(0)
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
