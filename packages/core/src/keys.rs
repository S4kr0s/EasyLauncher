//! Key-by-key merge for `key:value` files such as Minecraft's `options.txt`.
use std::collections::{BTreeMap, HashSet};

pub fn merge(existing: &str, sep: &str, defaults: &BTreeMap<String, String>, force: &BTreeMap<String, String>) -> String {
    let (mut seen, mut out) = (HashSet::new(), Vec::new());
    for line in existing.lines() {
        match line.split_once(sep) {
            Some((k, _)) if !k.is_empty() => {
                seen.insert(k.to_string());
                out.push(force.get(k).map_or_else(|| line.to_string(), |v| format!("{k}{sep}{v}")));
            }
            _ => out.push(line.to_string()),
        }
    }
    for (k, v) in force.iter().chain(defaults) {
        if seen.insert(k.clone()) {
            out.push(format!("{k}{sep}{v}"));
        }
    }
    out.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merges() {
        let d: BTreeMap<_, _> = [("key_jump".into(), "key.keyboard.space".into()), ("guiScale".into(), "2".into())].into();
        let f: BTreeMap<_, _> = [("resourcePacks".into(), "[\"vanilla\",\"file/pack\"]".into())].into();
        let got = merge("version:3465\nguiScale:4\nresourcePacks:[]\n", ":", &d, &f);
        assert_eq!(got, "version:3465\nguiScale:4\nresourcePacks:[\"vanilla\",\"file/pack\"]\nkey_jump:key.keyboard.space\n");
    }
}
