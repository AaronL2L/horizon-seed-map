//! Parseur NBT minimal (emprunte).
// ---------------------------------------------------------------- NBT minimal

#[derive(Debug)]
pub enum V<'a> {
    Int(i64),
    Str(&'a str),
    Raw(&'a [u8]), // tableaux d'octets / int / long, laisses bruts
    List(Vec<V<'a>>),
    Comp(Vec<(&'a str, V<'a>)>),
}

impl<'a> V<'a> {
    pub fn get(&self, k: &str) -> Option<&V<'a>> {
        match self {
            V::Comp(c) => c.iter().find(|(n, _)| *n == k).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&'a str> {
        if let V::Str(s) = self { Some(s) } else { None }
    }
    pub fn int(&self) -> Option<i64> {
        if let V::Int(i) = self { Some(*i) } else { None }
    }
    pub fn list(&self) -> &[V<'a>] {
        if let V::List(l) = self { l } else { &[] }
    }
}

pub struct Rd<'a> {
    pub b: &'a [u8],
    pub p: usize,
}

impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.p..self.p + n)?;
        self.p += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> { Some(self.take(1)?[0]) }
    fn u16(&mut self) -> Option<u16> { Some(u16::from_be_bytes(self.take(2)?.try_into().ok()?)) }
    fn i32(&mut self) -> Option<i32> { Some(i32::from_be_bytes(self.take(4)?.try_into().ok()?)) }
    fn name(&mut self) -> Option<&'a str> {
        let n = self.u16()? as usize;
        Some(std::str::from_utf8(self.take(n)?).unwrap_or(""))
    }
    fn payload(&mut self, t: u8) -> Option<V<'a>> {
        Some(match t {
            1 => V::Int(self.take(1)?[0] as i8 as i64),
            2 => V::Int(i16::from_be_bytes(self.take(2)?.try_into().ok()?) as i64),
            3 => V::Int(self.i32()? as i64),
            4 => V::Int(i64::from_be_bytes(self.take(8)?.try_into().ok()?)),
            5 => { self.take(4)?; V::Int(0) }
            6 => { self.take(8)?; V::Int(0) }
            7 => { let n = self.i32()? as usize; V::Raw(self.take(n)?) }
            8 => V::Str(self.name()?),
            9 => {
                let et = self.u8()?;
                let n = self.i32()?.max(0) as usize;
                let mut v = Vec::with_capacity(n.min(4096));
                for _ in 0..n { v.push(self.payload(et)?); }
                V::List(v)
            }
            10 => {
                let mut c = Vec::new();
                loop {
                    let tt = self.u8()?;
                    if tt == 0 { break; }
                    let n = self.name()?;
                    c.push((n, self.payload(tt)?));
                }
                V::Comp(c)
            }
            11 => { let n = self.i32()? as usize; V::Raw(self.take(n * 4)?) }
            12 => { let n = self.i32()? as usize; V::Raw(self.take(n * 8)?) }
            _ => return None,
        })
    }
}

pub fn parse_nbt(b: &[u8]) -> Option<V<'_>> {
    let mut r = Rd { b, p: 0 };
    let t = r.u8()?;
    r.name()?;
    r.payload(t)
}


pub fn longs(raw: &[u8]) -> impl Iterator<Item = u64> + '_ {
    raw.chunks_exact(8).map(|c| u64::from_be_bytes(c.try_into().unwrap()))
}
