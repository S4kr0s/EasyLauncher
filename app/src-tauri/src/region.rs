//! Regional number format (BCP 47 tag + decimal/grouping symbol overrides).

#[cfg(target_os = "macos")]
fn defaults(key: &str) -> Option<String> {
    let out = std::process::Command::new("/usr/bin/defaults").args(["read", "-g", key]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}
#[cfg(target_os = "macos")]
pub fn format_locale() -> Option<String> { apple_locale(&defaults("AppleLocale")?) }
#[cfg(target_os = "macos")]
pub fn number_symbols() -> Option<NumberSymbols> { let t = defaults("AppleICUNumberSymbols")?; symbols(icu_symbol(&t, 0)?, icu_symbol(&t, 1)?) }

#[cfg(windows)]
fn international() -> Option<&'static str> {
    static DATA: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("reg").args(["query", r"HKCU\Control Panel\International"]).creation_flags(0x0800_0000).output().ok()?;
        out.status.success().then(|| oem_text(&out.stdout)).flatten()
    }).as_deref()
}
#[cfg(windows)]
fn oem_text(bytes: &[u8]) -> Option<String> {
    #[link(name = "kernel32")] extern "system" { fn GetOEMCP() -> u32; }
    decode_code_page(unsafe { GetOEMCP() }, bytes)
}
#[cfg(windows)]
fn decode_code_page(cp: u32, bytes: &[u8]) -> Option<String> {
    #[link(name = "kernel32")] extern "system" { fn MultiByteToWideChar(cp: u32, flags: u32, src: *const u8, src_len: i32, dst: *mut u16, dst_len: i32) -> i32; }
    if bytes.is_empty() { return Some(String::new()); }
    let len = i32::try_from(bytes.len()).ok()?;
    let n = unsafe { MultiByteToWideChar(cp, 0, bytes.as_ptr(), len, std::ptr::null_mut(), 0) };
    if n <= 0 { return None; }
    let mut wide = vec![0u16; n as usize];
    (unsafe { MultiByteToWideChar(cp, 0, bytes.as_ptr(), len, wide.as_mut_ptr(), n) } > 0).then(|| String::from_utf16_lossy(&wide))
}
#[cfg(windows)] pub fn format_locale() -> Option<String> { reg_locale(international()?) }
#[cfg(windows)] pub fn number_symbols() -> Option<NumberSymbols> { let o = international()?; symbols(reg_value(o, "sDecimal")?, reg_group(o)?) }
#[cfg(not(any(target_os = "macos", windows)))] pub fn format_locale() -> Option<String> { None }
#[cfg(not(any(target_os = "macos", windows)))] pub fn number_symbols() -> Option<NumberSymbols> { None }

#[derive(Clone, serde::Serialize, Debug, PartialEq)]
pub struct NumberSymbols { pub decimal: String, pub group: String }

#[allow(dead_code)]
fn symbols(decimal: String, group: String) -> Option<NumberSymbols> {
    let ok = |s: &str| (1..=3).contains(&s.chars().count()) && !s.chars().any(|c| c.is_ascii_digit() || c.is_control());
    (ok(&decimal) && (group.is_empty() || ok(&group)) && decimal != group).then_some(NumberSymbols { decimal, group })
}
#[allow(dead_code)]
fn reg_group(s: &str) -> Option<String> { if reg_value(s, "sGrouping").is_some_and(|g| g.trim() == "0") { Some(String::new()) } else { reg_value(s, "sThousand") } }
#[allow(dead_code)]
fn reg_value(s: &str, name: &str) -> Option<String> {
    let v = s.lines().find(|l| l.split_whitespace().next() == Some(name))?.split_once("REG_SZ")?.1.trim_end_matches(['\r', '\n']);
    Some(v.strip_prefix("    ").unwrap_or(v.trim_start()).into())
}
#[allow(dead_code)]
fn icu_symbol(s: &str, key: u32) -> Option<String> {
    s.lines().find_map(|l| {
        let (k, v) = l.trim().split_once(" = ")?;
        (k.trim().parse::<u32>().ok()? == key).then(|| unescape(v.trim_end_matches(';').trim_matches('"')))?
    })
}
#[allow(dead_code)]
fn unescape(mut rest: &str) -> Option<String> {
    let mut out = String::new();
    while let Some((head, tail)) = rest.split_once("\\U") {
        out.push_str(head);
        let (hex, next) = tail.split_at_checked(4)?;
        out.push(char::from_u32(u32::from_str_radix(hex, 16).ok()?)?);
        rest = next;
    }
    Some(out + rest)
}
#[allow(dead_code)]
fn apple_locale(s: &str) -> Option<String> {
    let (base, ext) = s.trim().split_once('@').unwrap_or((s.trim(), ""));
    let mut parts: Vec<String> = base.split('_').map(str::to_string).collect();
    if let Some(region) = ext.split(';').find_map(|kv| kv.strip_prefix("rg=")).and_then(|r| r.get(..2)).filter(|r| r.chars().all(|c| c.is_ascii_alphabetic())) {
        let region = region.to_ascii_uppercase();
        match parts.last() {
            Some(last) if parts.len() > 1 && last.len() == 2 && last.chars().all(|c| c.is_ascii_alphabetic()) => *parts.last_mut()? = region,
            _ => parts.push(region),
        }
    }
    valid(parts.join("-"))
}
#[allow(dead_code)]
fn reg_locale(s: &str) -> Option<String> { valid(s.lines().find(|l| l.trim_start().starts_with("LocaleName"))?.split_whitespace().last()?.into()) }
#[allow(dead_code)]
fn valid(tag: String) -> Option<String> { (!tag.is_empty() && tag.len() <= 85 && tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).then_some(tag) }

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn decodes_reg_output_in_the_oem_code_page() {
        let raw = b"\r\nHKEY_CURRENT_USER\\Control Panel\\International\r\n    sDecimal    REG_SZ    \xFA\r\n    sThousand    REG_SZ    \xFF\r\n";
        let text = decode_code_page(437, raw).unwrap();
        assert_eq!(symbols(reg_value(&text, "sDecimal").unwrap(), reg_group(&text).unwrap()),
            Some(NumberSymbols { decimal: "\u{b7}".into(), group: "\u{a0}".into() }));
        assert!(String::from_utf8_lossy(raw).contains('\u{fffd}'));
    }

    #[test]
    fn reads_the_format_locale() {
        assert_eq!(apple_locale("en_DE\n").as_deref(), Some("en-DE"));
        assert_eq!(apple_locale("en_US@rg=dezzzz\n").as_deref(), Some("en-DE"));
        assert_eq!(apple_locale("en@rg=gbzzzz").as_deref(), Some("en-GB"));
        assert_eq!(apple_locale("zh_Hans_CN@rg=twzzzz").as_deref(), Some("zh-Hans-TW"));
        assert_eq!(apple_locale(""), None);
        let reg = "\r\nHKEY_CURRENT_USER\\Control Panel\\International\r\n    LocaleName    REG_SZ    de-DE\r\n\r\n";
        assert_eq!(reg_locale(reg).as_deref(), Some("de-DE"));
        assert_eq!(reg_locale("ERROR: nothing"), None);
        assert_eq!(apple_locale("x y;z"), None);
    }

    #[test]
    fn reads_the_number_symbols() {
        let reg = "HKEY_CURRENT_USER\\Control Panel\\International\r\n    LocaleName    REG_SZ    en-US\r\n    sDecimal    REG_SZ    ,\r\n    sThousand    REG_SZ     \r\n";
        let sym = symbols(reg_value(reg, "sDecimal").unwrap(), reg_value(reg, "sThousand").unwrap());
        assert_eq!(sym, Some(NumberSymbols { decimal: ",".into(), group: " ".into() }));
        assert_eq!(reg_locale(reg).as_deref(), Some("en-US"));
        let icu = "{\n    0 = \",\";\n    1 = \".\";\n    10 = \",\";\n}\n";
        assert_eq!(symbols(icu_symbol(icu, 0).unwrap(), icu_symbol(icu, 1).unwrap()), Some(NumberSymbols { decimal: ",".into(), group: ".".into() }));
        assert_eq!(icu_symbol(icu, 2), None);
        let narrow = "{\n    0 = \",\";\n    1 = \"\\U202f\";\n}\n";
        assert_eq!(symbols(icu_symbol(narrow, 0).unwrap(), icu_symbol(narrow, 1).unwrap()), Some(NumberSymbols { decimal: ",".into(), group: "\u{202f}".into() }));
        assert_eq!(icu_symbol("    1 = \"\\U20\";", 1), None);
        assert_eq!(symbols("1".into(), ".".into()), None);
        assert_eq!(symbols(",".into(), ",".into()), None);
    }

    #[test]
    fn digit_grouping_off_means_no_group_separator() {
        let off = "    sDecimal    REG_SZ    .\r\n    sGrouping    REG_SZ    0\r\n    sThousand    REG_SZ    ,\r\n";
        assert_eq!(symbols(reg_value(off, "sDecimal").unwrap(), reg_group(off).unwrap()), Some(NumberSymbols { decimal: ".".into(), group: "".into() }));
        let on = "    sDecimal    REG_SZ    .\r\n    sGrouping    REG_SZ    3;0\r\n    sThousand    REG_SZ    ,\r\n";
        assert_eq!(reg_group(on).as_deref(), Some(","));
        assert_eq!(symbols("".into(), ",".into()), None);
    }
}
