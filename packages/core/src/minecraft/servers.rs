//! Adds the pack's servers to `servers.dat` (uncompressed NBT) without
//! touching servers the player added.

use crate::fs_util;
use crate::manifest::Server;
use anyhow::{bail, ensure, Context, Result};
use fastnbt::Value;
use std::collections::{HashMap, HashSet};
use std::io::{ErrorKind, Read};
use std::path::Path;

// fastnbt limits sequence lengths but not recursion. Check structure before
// handing it a player-owned file, including arrays, lists and unknown fields.
fn validate_nbt(mut input: &[u8]) -> Result<()> {
    fn read<const N: usize>(data: &mut &[u8]) -> Result<[u8; N]> {
        let mut bytes = [0; N];
        data.read_exact(&mut bytes)?;
        Ok(bytes)
    }
    fn skip(data: &mut &[u8], n: usize) -> Result<()> {
        *data = data.get(n..).context("truncated NBT")?;
        Ok(())
    }
    fn value(data: &mut &[u8], tag: u8, depth: u8) -> Result<()> {
        ensure!(depth < 32, "NBT nesting too deep");
        match tag {
            1 => skip(data, 1),
            2 => skip(data, 2),
            3 | 5 => skip(data, 4),
            4 | 6 => skip(data, 8),
            8 => {
                let n = u16::from_be_bytes(read(data)?);
                skip(data, n as usize)
            }
            7 | 9 | 11 | 12 => {
                let element = if tag == 9 { u8::from_be_bytes(read(data)?) } else { 0 };
                let n = u32::from_be_bytes(read(data)?) as usize;
                ensure!(n <= 1 << 20, "oversized NBT sequence");
                if tag == 9 {
                    for _ in 0..n {
                        value(data, element, depth + 1)?;
                    }
                    Ok(())
                } else {
                    skip(
                        data,
                        n * match tag {
                            11 => 4,
                            12 => 8,
                            _ => 1,
                        },
                    )
                }
            }
            10 => loop {
                let next = u8::from_be_bytes(read(data)?);
                if next == 0 {
                    return Ok(());
                }
                value(data, 8, depth + 1)?;
                value(data, next, depth + 1)?;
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
    if servers.is_empty() {
        return Ok(());
    }
    let file = game_dir.join("servers.dat");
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
    let mut list = match root.remove("servers") {
        Some(Value::List(l)) => l,
        None => Vec::new(),
        Some(_) => bail!("invalid server list"),
    };
    let mut seen = HashSet::new();
    for entry in &list {
        let Value::Compound(fields) = entry else { bail!("invalid server entry") };
        if let Some(Value::String(ip)) = fields.get("ip") {
            seen.insert(ip.to_ascii_lowercase());
        }
    }
    let mut added = Vec::new();
    for s in servers.iter().rev() {
        if seen.insert(s.address.to_ascii_lowercase()) {
            added.push(Value::Compound(HashMap::from([("name".into(), Value::String(s.name.clone())), ("ip".into(), Value::String(s.address.clone()))])));
        }
    }
    if added.is_empty() {
        return Ok(());
    }
    added.reverse();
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
