//! Adds the pack's servers to `servers.dat` (uncompressed NBT) without touching player servers.
use crate::{fs_util, manifest::Server};
use anyhow::{bail, ensure, Context, Result};
use fastnbt::Value;
use std::collections::{HashMap, HashSet};
use std::io::{ErrorKind, Read};
use std::path::Path;

fn validate_nbt(mut input: &[u8]) -> Result<()> {
    fn read<const N: usize>(d: &mut &[u8]) -> Result<[u8; N]> { let mut b = [0; N]; d.read_exact(&mut b)?; Ok(b) }
    fn skip(d: &mut &[u8], n: usize) -> Result<()> { *d = d.get(n..).context("truncated NBT")?; Ok(()) }
    fn value(d: &mut &[u8], tag: u8, depth: u8) -> Result<()> {
        ensure!(depth < 32, "NBT nesting too deep");
        match tag {
            1 => skip(d, 1), 2 => skip(d, 2), 3 | 5 => skip(d, 4), 4 | 6 => skip(d, 8),
            8 => { let n = u16::from_be_bytes(read(d)?) as usize; skip(d, n) }
            7 | 9 | 11 | 12 => {
                let elem = if tag == 9 { read::<1>(d)?[0] } else { 0 };
                let n = u32::from_be_bytes(read(d)?) as usize;
                ensure!(n <= 1 << 20, "oversized NBT sequence");
                if tag == 9 { for _ in 0..n { value(d, elem, depth + 1)?; } Ok(()) }
                else { skip(d, n * match tag { 11 => 4, 12 => 8, _ => 1 }) }
            }
            10 => loop {
                let next = read::<1>(d)?[0];
                if next == 0 { return Ok(()); }
                value(d, 8, depth + 1)?;
                value(d, next, depth + 1)?;
            },
            _ => bail!("invalid NBT tag {tag}"),
        }
    }
    ensure!(read::<1>(&mut input)? == [10], "invalid servers.dat root");
    value(&mut input, 8, 0)?;
    value(&mut input, 10, 0)?;
    ensure!(input.is_empty(), "unexpected data after servers.dat");
    Ok(())
}

pub fn ensure_servers(game_dir: &Path, servers: &[Server]) -> Result<()> {
    if servers.is_empty() { return Ok(()); }
    let file = game_dir.join("servers.dat");
    crate::paths::reject_link(&file)?;
    let mut root: HashMap<String, Value> = match std::fs::File::open(&file) {
        Ok(f) => {
            let mut bytes = Vec::new();
            f.take((8 << 20) + 1).read_to_end(&mut bytes)?;
            ensure!(bytes.len() <= 8 << 20, "servers.dat too large");
            validate_nbt(&bytes).context("invalid servers.dat")?;
            fastnbt::from_bytes(&bytes)?
        }
        Err(e) if e.kind() == ErrorKind::NotFound => HashMap::new(),
        Err(e) => return Err(e.into()),
    };
    let mut list = match root.remove("servers") { Some(Value::List(l)) => l, None => Vec::new(), Some(_) => bail!("invalid server list") };
    let mut seen = HashSet::new();
    for entry in &list {
        let Value::Compound(fields) = entry else { bail!("invalid server entry") };
        if let Some(Value::String(ip)) = fields.get("ip") { seen.insert(ip.to_ascii_lowercase()); }
    }
    let mut added: Vec<_> = servers.iter().filter(|s| seen.insert(s.address.to_ascii_lowercase()))
        .map(|s| Value::Compound(HashMap::from([("name".into(), Value::String(s.name.clone())), ("ip".into(), Value::String(s.address.clone()))]))).collect();
    if added.is_empty() { return Ok(()); }
    added.append(&mut list);
    root.insert("servers".into(), Value::List(added));
    fs_util::atomic(&file, |out| Ok(fastnbt::to_writer(out, &Value::Compound(root))?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adds_once() {
        let d = tempfile::tempdir().unwrap();
        let s = vec![Server { name: "Gango".into(), address: "mc.example.org".into() }];
        ensure_servers(d.path(), &s).unwrap();
        ensure_servers(d.path(), &s).unwrap();
        let root: HashMap<String, Value> = fastnbt::from_bytes(&std::fs::read(d.path().join("servers.dat")).unwrap()).unwrap();
        match &root["servers"] {
            Value::List(l) => assert_eq!(l.len(), 1),
            _ => panic!(),
        }
    }
}
