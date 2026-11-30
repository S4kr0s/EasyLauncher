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
pub fn format_locale() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("reg")
        .args(["query", r"HKCU\Control Panel\International", "/v", "LocaleName"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    reg_locale(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn format_locale() -> Option<String> {
    None
}

/// "en_DE@rg=dezzzz\n" -> "en-DE".
#[allow(dead_code)]
fn apple_locale(s: &str) -> Option<String> {
    let tag = s.trim().split('@').next()?.replace('_', "-");
    valid(tag)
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

    #[test]
    fn reads_the_format_locale() {
        assert_eq!(apple_locale("en_DE\n").as_deref(), Some("en-DE"));
        assert_eq!(apple_locale("en_US@rg=dezzzz\n").as_deref(), Some("en-US"));
        assert_eq!(apple_locale(""), None);
        let reg = "\r\nHKEY_CURRENT_USER\\Control Panel\\International\r\n    LocaleName    REG_SZ    de-DE\r\n\r\n";
        assert_eq!(reg_locale(reg).as_deref(), Some("de-DE"));
        assert_eq!(reg_locale("ERROR: nothing"), None);
        assert_eq!(apple_locale("x y;z"), None);
    }
}
