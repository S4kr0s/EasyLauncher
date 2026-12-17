//! The regional format (numbers, decimal comma) can differ from the display language:
//! English menus with German formats is common. sys-locale gives the display language,
//! so the format locale is read separately, without new dependencies.

/// BCP 47 tag of the system's regional format, e.g. "de-DE"; None when it cannot be read.
#[cfg(target_os = "macos")]
pub fn format_locale() -> Option<String> {
    let out = std::process::Command::new("/usr/bin/defaults").args(["read", "-g", "AppleLocale"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    apple_locale(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(windows)]
fn international() -> Option<&'static str> {
    static DATA: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(read_international).as_deref()
}

#[cfg(windows)]
fn read_international() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("reg").args(["query", r"HKCU\Control Panel\International"]).creation_flags(CREATE_NO_WINDOW).output().ok()?;
    // reg.exe writes redirected output in the OEM code page (437, 850, 866 …), not UTF-8.
    out.status.success().then(|| oem_text(&out.stdout)).flatten()
}

#[cfg(windows)]
fn oem_text(bytes: &[u8]) -> Option<String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetOEMCP() -> u32;
    }
    decode_code_page(unsafe { GetOEMCP() }, bytes)
}

/// Text in a Windows code page, decoded with MultiByteToWideChar.
#[cfg(windows)]
fn decode_code_page(code_page: u32, bytes: &[u8]) -> Option<String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn MultiByteToWideChar(cp: u32, flags: u32, src: *const u8, src_len: i32, dst: *mut u16, dst_len: i32) -> i32;
    }
    if bytes.is_empty() {
        return Some(String::new());
    }
    let len = i32::try_from(bytes.len()).ok()?;
    // SAFETY: src is valid for len bytes; the first call only sizes, the second writes at most n units.
    let n = unsafe { MultiByteToWideChar(code_page, 0, bytes.as_ptr(), len, std::ptr::null_mut(), 0) };
    if n <= 0 {
        return None;
    }
    let mut wide = vec![0u16; n as usize];
    let n = unsafe { MultiByteToWideChar(code_page, 0, bytes.as_ptr(), len, wide.as_mut_ptr(), n) };
    (n > 0).then(|| String::from_utf16_lossy(&wide))
}

#[cfg(windows)]
pub fn format_locale() -> Option<String> {
    reg_locale(international()?)
}

/// The user's own decimal and grouping symbols, which can differ from the format locale's
/// (Windows "Additional settings", macOS Language & Region > Number format).
#[cfg(windows)]
pub fn number_symbols() -> Option<NumberSymbols> {
    let out = international()?;
    symbols(reg_value(out, "sDecimal")?, reg_group(out)?)
}

/// The grouping separator, or none when digit grouping is off ("Digit grouping: 123456789" sets sGrouping to 0).
#[allow(dead_code)]
fn reg_group(s: &str) -> Option<String> {
    if reg_value(s, "sGrouping").is_some_and(|g| g.trim() == "0") {
        return Some(String::new());
    }
    reg_value(s, "sThousand")
}

#[cfg(target_os = "macos")]
pub fn number_symbols() -> Option<NumberSymbols> {
    let out = std::process::Command::new("/usr/bin/defaults").args(["read", "-g", "AppleICUNumberSymbols"]).output().ok()?;
    if !out.status.success() {
        return None; // no override: the format locale's own symbols apply
    }
    let text = String::from_utf8_lossy(&out.stdout);
    symbols(icu_symbol(&text, 0)?, icu_symbol(&text, 1)?)
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn format_locale() -> Option<String> {
    None
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn number_symbols() -> Option<NumberSymbols> {
    None
}

#[derive(Clone, serde::Serialize, Debug, PartialEq)]
pub struct NumberSymbols {
    pub decimal: String,
    pub group: String,
}

#[allow(dead_code)]
fn symbols(decimal: String, group: String) -> Option<NumberSymbols> {
    let ok = |s: &str| (1..=3).contains(&s.chars().count()) && !s.chars().any(|c| c.is_ascii_digit() || c.is_control());
    // An empty group means no grouping at all.
    (ok(&decimal) && (group.is_empty() || ok(&group)) && decimal != group).then_some(NumberSymbols { decimal, group })
}

/// A REG_SZ value of `reg query`: "    sDecimal    REG_SZ    ," -> ",". The value may be a space.
#[allow(dead_code)]
fn reg_value(s: &str, name: &str) -> Option<String> {
    let line = s.lines().find(|l| l.split_whitespace().next() == Some(name))?;
    let v = line.split_once("REG_SZ")?.1.trim_end_matches(['\r', '\n']);
    Some(v.strip_prefix("    ").unwrap_or(v.trim_start()).to_string())
}

/// An entry of `defaults read -g AppleICUNumberSymbols`: `    0 = ",";` (0 decimal, 1 grouping).
/// Foundation writes characters outside ASCII as `\U202f` (a narrow no-break space).
#[allow(dead_code)]
fn icu_symbol(s: &str, key: u32) -> Option<String> {
    s.lines().find_map(|l| {
        let (k, v) = l.trim().split_once(" = ")?;
        (k.trim().parse::<u32>().ok()? == key).then(|| unescape(v.trim_end_matches(';').trim_matches('"')))?
    })
}

/// `\U202f` -> U+202F; anything else stays as it is. None for a broken escape.
#[allow(dead_code)]
fn unescape(v: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = v;
    while let Some((head, tail)) = rest.split_once("\\U") {
        out.push_str(head);
        let (hex, next) = tail.split_at_checked(4)?;
        out.push(char::from_u32(u32::from_str_radix(hex, 16).ok()?)?);
        rest = next;
    }
    out.push_str(rest);
    Some(out)
}

/// "en_DE\n" -> "en-DE"; the region override in "en_US@rg=dezzzz" wins: "en-DE".
#[allow(dead_code)]
fn apple_locale(s: &str) -> Option<String> {
    let (base, ext) = s.trim().split_once('@').unwrap_or((s.trim(), ""));
    let mut parts: Vec<String> = base.split('_').map(str::to_string).collect();
    let rg = ext.split(';').find_map(|kv| kv.strip_prefix("rg="));
    if let Some(region) = rg.and_then(|r| r.get(..2)).filter(|r| r.chars().all(|c| c.is_ascii_alphabetic())) {
        let region = region.to_ascii_uppercase();
        match parts.last() {
            Some(last) if parts.len() > 1 && last.len() == 2 && last.chars().all(|c| c.is_ascii_alphabetic()) => *parts.last_mut()? = region,
            _ => parts.push(region),
        }
    }
    valid(parts.join("-"))
}

/// The LocaleName line of `reg query`: "    LocaleName    REG_SZ    de-DE" -> "de-DE".
#[allow(dead_code)]
fn reg_locale(s: &str) -> Option<String> {
    let line = s.lines().find(|l| l.trim_start().starts_with("LocaleName"))?;
    valid(line.split_whitespace().last()?.to_string())
}

#[allow(dead_code)]
fn valid(tag: String) -> Option<String> {
    let ok = !tag.is_empty() && tag.len() <= 85 && tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ok.then_some(tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// reg.exe output on a US-English (code page 437) Windows with "·" as the decimal symbol
    /// and a no-break space (0xFF) as the grouping symbol.
    #[cfg(windows)]
    #[test]
    fn decodes_reg_output_in_the_oem_code_page() {
        let raw = b"\r\nHKEY_CURRENT_USER\\Control Panel\\International\r\n    sDecimal    REG_SZ    \xFA\r\n    sThousand    REG_SZ    \xFF\r\n";
        let text = decode_code_page(437, raw).unwrap();
        assert_eq!(symbols(reg_value(&text, "sDecimal").unwrap(), reg_group(&text).unwrap()),
            Some(NumberSymbols { decimal: "\u{b7}".into(), group: "\u{a0}".into() }));
        // The old UTF-8 decoding turned both into U+FFFD.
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
