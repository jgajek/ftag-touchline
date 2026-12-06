//! The game's version 14/15 GameData2 stream. Untouched records are copied verbatim.
use std::{collections::BTreeMap, ops::Range};
pub type Result<T> = std::result::Result<T, String>;
#[derive(Debug, Clone)]
pub enum Value {
    Empty,
    Number(f32),
    Bytes(u8, Range<usize>),
    Map(Vec<u32>, Vec<String>),
    Packed(u32, Range<usize>),
    Ref(u32),
    Sparse(usize, Range<usize>),
    Other,
}
#[derive(Debug, Clone)]
pub struct Record {
    pub span: Range<usize>,
    pub value: Value,
}
#[derive(Debug, Clone)]
pub struct Schema {
    pub keys: Vec<String>,
    pub children: Vec<Schema>,
}
pub struct Save {
    pub bytes: Vec<u8>,
    pub version: u32,
    pub payload: usize,
    pub count_pos: usize,
    pub records_start: usize,
    pub records: Vec<Record>,
    pub roots: BTreeMap<String, u32>,
    pub schemas: Vec<Schema>,
}
pub struct Reader<'a> {
    pub b: &'a [u8],
    pub p: usize,
}
impl<'a> Reader<'a> {
    pub fn take(&mut self, n: usize) -> Result<Range<usize>> {
        let end = self
            .p
            .checked_add(n)
            .filter(|&x| x <= self.b.len())
            .ok_or("Truncated or invalid save data")?;
        let r = self.p..end;
        self.p = end;
        Ok(r)
    }
    pub fn byte(&mut self) -> Result<u8> {
        let r = self.take(1)?;
        Ok(self.b[r.start])
    }
    pub fn u(&mut self) -> Result<u32> {
        let r = self.take(4)?;
        Ok(u32::from_le_bytes(self.b[r].try_into().unwrap()))
    }
    pub fn count(&mut self) -> Result<usize> {
        let n = self.u()? as usize;
        if n > 16_000_000 {
            return Err("Save collection exceeds supported limits".into());
        }
        Ok(n)
    }
    pub fn compact(&mut self) -> Result<usize> {
        match self.byte()? {
            254 => {
                let r = self.take(2)?;
                Ok(u16::from_le_bytes(self.b[r].try_into().unwrap()) as usize)
            }
            255 => Ok(self.u()? as usize),
            n => Ok(n as usize),
        }
    }
    pub fn blob(&mut self) -> Result<Range<usize>> {
        let n = self.count()?;
        self.take(n)
    }
    pub fn cb(&mut self) -> Result<Range<usize>> {
        let n = self.compact()?;
        self.take(n)
    }
    pub fn text(&mut self, compact: bool) -> Result<String> {
        let r = if compact { self.cb()? } else { self.blob()? };
        String::from_utf8(self.b[r].to_vec()).map_err(|_| "Invalid UTF-8 field name".into())
    }
    fn strings(&mut self) -> Result<Vec<String>> {
        let n = self.count()?;
        (0..n).map(|_| self.text(false)).collect()
    }
    fn schema(&mut self, depth: usize) -> Result<Schema> {
        if depth > 64 {
            return Err("Schema nesting limit exceeded".into());
        }
        let mut s = Schema {
            keys: vec![],
            children: vec![],
        };
        match self.u()? {
            0 => {
                s.keys = self.strings()?;
                for _ in &s.keys {
                    s.children.push(self.schema(depth + 1)?);
                }
            }
            2 => {
                self.take(4)?;
            }
            4 | 8 | 64 | 16384 => {
                self.blob()?;
            }
            t => return Err(format!("Unsupported schema node {t}")),
        };
        Ok(s)
    }
    fn record(&mut self) -> Result<Record> {
        let start = self.p;
        let t = self.byte()?;
        let value = match t {
            0 => Value::Empty,
            1 => Value::Number(f32::from_bits(self.u()?)),
            2 | 3 | 4 | 6 => Value::Bytes(t, self.cb()?),
            5 => {
                let n = match self.byte()? {
                    255 => self.count()?,
                    n => n as usize,
                };
                let ids = (0..n).map(|_| self.u()).collect::<Result<Vec<_>>>()?;
                let keys = (0..n)
                    .map(|_| self.text(true))
                    .collect::<Result<Vec<_>>>()?;
                Value::Map(ids, keys)
            }
            7 | 8 => {
                let schema = self.compact()? as u32;
                Value::Packed(schema, self.cb()?)
            }
            9 => {
                self.take(5)?;
                Value::Other
            }
            10 => Value::Ref(self.u()?),
            22 => {
                let n = self.compact()?;
                Value::Sparse(n, self.cb()?)
            }
            31..=255 => Value::Number(t as f32 - 143.),
            _ => return Err(format!("Unsupported value tag {t} at byte {start}")),
        };
        Ok(Record {
            span: start..self.p,
            value,
        })
    }
}
impl Save {
    pub fn parse(bytes: Vec<u8>) -> Result<Self> {
        if bytes.len() > 512 * 1024 * 1024 {
            return Err("Save is larger than 512 MiB".into());
        }
        let mut r = Reader { b: &bytes, p: 0 };
        let version = r.u()?;
        if ![14, 15].contains(&version) {
            return Err(format!(
                "Save version {version} is unsupported (expected 14 or 15)"
            ));
        }
        let crc = r.u()?;
        let size = r.u()? as usize;
        r.take(4)?;
        if version == 15 {
            let n = r.count()?;
            r.take(n)?;
        }
        let payload = r.p;
        if bytes.len() - payload != size || crc32fast::hash(&bytes[payload..]) != crc {
            return Err("Save size or checksum is invalid. Open an intact game save.".into());
        }
        r.take(24)?;
        r.blob()?;
        r.blob()?;
        r.blob()?;
        r.take(12)?;
        r.strings()?;
        r.strings()?;
        r.take(56)?;
        r.blob()?;
        r.strings()?;
        let n = r.count()?;
        for _ in 0..n {
            r.take(12)?;
            r.blob()?;
            r.take(49)?;
            r.blob()?;
            r.take(16)?;
            let n = r.count()?;
            r.take(n * 16)?;
        }
        if r.count()? != 0 {
            return Err("Saves with external native objects are unsupported".into());
        }
        let n = r.count()?;
        r.take(n * 8)?;
        let n = r.count()?;
        r.take(n * 9)?;
        let mut roots = BTreeMap::new();
        for _ in 0..r.count()? {
            let module = r.text(true)?;
            let n = r.count()?;
            let ids = (0..n).map(|_| r.u()).collect::<Result<Vec<_>>>()?;
            let count = r.count()?;
            if count != n {
                return Err("Invalid module field table".into());
            }
            for id in ids {
                let key = r.text(true)?;
                if module.ends_with("campaign.script") {
                    roots.insert(key, id);
                }
            }
        }
        let n = r.count()?;
        r.take(n * 4)?;
        let names = r.strings()?;
        let schemas = (0..names.len())
            .map(|_| r.schema(0))
            .collect::<Result<Vec<_>>>()?;
        r.take(8)?;
        let count_pos = r.p;
        let count = r.count()?;
        let records_start = r.p;
        let records = (0..count).map(|_| r.record()).collect::<Result<Vec<_>>>()?;
        if r.p != bytes.len() {
            return Err("Unexpected data after record table".into());
        }
        for rec in &records {
            if let Value::Map(ids, _) = &rec.value {
                if ids.iter().any(|&x| x as usize >= records.len()) {
                    return Err("Invalid object reference".into());
                }
            }
        }
        Ok(Self {
            bytes,
            version,
            payload,
            count_pos,
            records_start,
            records,
            roots,
            schemas,
        })
    }
    pub fn value(&self, id: u32) -> Result<&Value> {
        self.records
            .get(id as usize)
            .map(|r| &r.value)
            .ok_or("Invalid record reference".into())
    }
    pub fn field(&self, id: u32, key: &str) -> Result<u32> {
        if let Value::Map(ids, keys) = self.value(id)? {
            keys.iter()
                .position(|x| x == key)
                .map(|i| ids[i])
                .ok_or_else(|| format!("Field '{key}' is unavailable in this save"))
        } else {
            Err(format!("Expected object for '{key}'"))
        }
    }
    pub fn number(&self, id: u32) -> Result<f32> {
        match self.value(id)? {
            Value::Number(n) => Ok(*n),
            Value::Bytes(4, r) if r.len() == 4 => Ok(f32::from_le_bytes(
                self.bytes[r.clone()].try_into().unwrap(),
            )),
            _ => Err("Expected a numeric value".into()),
        }
    }
    pub fn string(&self, id: u32) -> Result<String> {
        match self.value(id)? {
            Value::Bytes(2, r) => Ok(String::from_utf8_lossy(&self.bytes[r.clone()]).into()),
            Value::Bytes(3, r) => Ok(String::from_utf16_lossy(
                &self.bytes[r.clone()]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect::<Vec<_>>(),
            )),
            _ => Err("Expected text value".into()),
        }
    }
    pub fn vector(&self, id: u32) -> Result<Vec<f32>> {
        match self.value(id)? {
            Value::Bytes(4, r) => {
                if r.len() % 4 != 0 {
                    return Err("Invalid float vector".into());
                }
                Ok(self.bytes[r.clone()]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|x| f32::from_le_bytes(*x))
                    .collect())
            }
            Value::Sparse(n, r) => decode_sparse(&self.bytes[r.clone()], *n),
            _ => Err("Expected attribute vector".into()),
        }
    }
    pub fn follow(&self, mut id: u32) -> Result<u32> {
        for _ in 0..32 {
            match self.value(id)? {
                Value::Ref(i) => id = *i,
                _ => return Ok(id),
            }
        }
        Err("Cyclic reference".into())
    }
    pub fn rebuild(
        &self,
        changes: &BTreeMap<u32, Vec<u8>>,
        appended: &[Vec<u8>],
    ) -> Result<Vec<u8>> {
        let mut b = self.bytes[..self.records_start].to_vec();
        for (i, r) in self.records.iter().enumerate() {
            b.extend_from_slice(
                changes
                    .get(&(i as u32))
                    .map(Vec::as_slice)
                    .unwrap_or(&self.bytes[r.span.clone()]),
            );
        }
        for r in appended {
            b.extend_from_slice(r);
        }
        let count = (self.records.len() + appended.len()) as u32;
        b[self.count_pos..self.count_pos + 4].copy_from_slice(&count.to_le_bytes());
        let size = (b.len() - self.payload) as u32;
        b[8..12].copy_from_slice(&size.to_le_bytes());
        let crc = crc32fast::hash(&b[self.payload..]);
        b[4..8].copy_from_slice(&crc.to_le_bytes());
        Ok(b)
    }
}
pub fn compact(n: usize, b: &mut Vec<u8>) {
    if n < 254 {
        b.push(n as u8)
    } else if n <= 65535 {
        b.push(254);
        b.extend_from_slice(&(n as u16).to_le_bytes())
    } else {
        b.push(255);
        b.extend_from_slice(&(n as u32).to_le_bytes())
    }
}
pub fn bytes_value(tag: u8, data: &[u8]) -> Vec<u8> {
    let mut b = vec![tag];
    compact(data.len(), &mut b);
    b.extend_from_slice(data);
    b
}
pub fn number_value(n: f32) -> Vec<u8> {
    let mut b = vec![1];
    b.extend_from_slice(&n.to_le_bytes());
    b
}
pub fn vector_value(v: &[f32]) -> Vec<u8> {
    bytes_value(
        4,
        &v.iter().flat_map(|n| n.to_le_bytes()).collect::<Vec<_>>(),
    )
}
pub fn map_value(ids: &[u32], keys: &[String]) -> Vec<u8> {
    let mut b = vec![5];
    if ids.len() < 255 {
        b.push(ids.len() as u8)
    } else {
        b.push(255);
        b.extend_from_slice(&(ids.len() as u32).to_le_bytes())
    }
    for id in ids {
        b.extend_from_slice(&id.to_le_bytes());
    }
    for key in keys {
        compact(key.len(), &mut b);
        b.extend_from_slice(key.as_bytes());
    }
    b
}
pub fn decode_sparse(b: &[u8], n: usize) -> Result<Vec<f32>> {
    if n > 16_000_000 {
        return Err("Float vector exceeds limits".into());
    }
    let mut bit = 0;
    let mut read = |n: usize| -> Result<u32> {
        if bit + n > b.len() * 8 {
            return Err("Truncated packed attributes".into());
        }
        let mut v = 0;
        for i in 0..n {
            v |= (((b[(bit + i) / 8] >> ((bit + i) % 8)) & 1) as u32) << i;
        }
        bit += n;
        Ok(v)
    };
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let v = if read(1)? == 0 {
            0.
        } else if read(1)? == 0 {
            read(8)? as u8 as i8 as f32
        } else if read(1)? == 0 {
            read(16)? as u16 as i16 as f32
        } else {
            f32::from_bits(read(32)?)
        };
        out.push(v);
    }
    Ok(out)
}
