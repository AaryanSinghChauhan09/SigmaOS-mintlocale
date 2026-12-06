//! `/etc/locale.gen` parsing and locale generation — the SigmaOS
//! equivalent of Debian's `locale-gen`.
//!
//! Format: one locale per line, `<locale> <codeset>` (e.g.
//! `en_US.UTF-8 UTF-8`); `#` comments mark unsupported locales that
//! may be enabled by uncommenting. Generation delegates to the system
//! `localedef` per enabled entry, like `locale-gen` does.

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One line of `locale.gen`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleEntry {
    /// Locale name, e.g. `en_US.UTF-8` or `en_US`.
    pub locale: String,
    /// Codeset, e.g. `UTF-8`.
    pub codeset: String,
    /// Whether the line is active (uncommented).
    pub enabled: bool,
}

impl LocaleEntry {
    /// Output directory name localedef produces: `<locale>.<codeset>`
    /// when the locale lacks a codeset suffix, else `<locale>`.
    pub fn output_name(&self) -> String {
        if self.locale.contains('.') {
            self.locale.clone()
        } else {
            format!("{}.{}", self.locale, self.codeset)
        }
    }
}

/// Errors parsing or generating locales.
#[derive(Debug)]
pub enum LocaleError {
    /// Line has content but isn't `<locale> <codeset>`.
    Malformed {
        line: usize,
        text: String,
    },
    Io(std::io::Error),
    /// `localedef` exited non-zero for a locale.
    Localedef {
        locale: String,
        status: String,
    },
    /// `localedef` binary not found.
    NoLocaledef,
}

impl fmt::Display for LocaleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LocaleError::Malformed { line, text } => {
                write!(
                    f,
                    "locale.gen line {line}: expected '<locale> <codeset>', got {text:?}"
                )
            }
            LocaleError::Io(e) => write!(f, "i/o error: {e}"),
            LocaleError::Localedef { locale, status } => {
                write!(f, "localedef failed for {locale}: {status}")
            }
            LocaleError::NoLocaledef => write!(f, "localedef not found in PATH"),
        }
    }
}
impl std::error::Error for LocaleError {}
impl From<std::io::Error> for LocaleError {
    fn from(e: std::io::Error) -> Self {
        LocaleError::Io(e)
    }
}

/// Parse `locale.gen` text. Comments (`#`) produce disabled entries so
/// callers can offer "available but not enabled" listings.
pub fn parse(text: &str) -> Result<Vec<LocaleEntry>, LocaleError> {
    let mut out = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let (enabled, body) = match line.strip_prefix('#') {
            Some(rest) => (false, rest.trim()),
            None => (true, line),
        };
        if body.is_empty() {
            continue;
        }
        let fields: Vec<&str> = body.split_whitespace().collect();
        // Commented lines that don't look like locale entries are just
        // prose comments — skip them; enabled lines must be well-formed.
        if fields.len() != 2 {
            if !enabled {
                continue;
            }
            return Err(LocaleError::Malformed {
                line: idx + 1,
                text: line.to_string(),
            });
        }
        out.push(LocaleEntry {
            locale: fields[0].to_string(),
            codeset: fields[1].to_string(),
            enabled,
        });
    }
    Ok(out)
}

/// Load and parse a `locale.gen` file.
pub fn load(path: &Path) -> Result<Vec<LocaleEntry>, LocaleError> {
    parse(&std::fs::read_to_string(path)?)
}

/// Generate all enabled locales into `target` via `localedef`.
/// Returns the list of output directory names produced.
pub fn generate(entries: &[LocaleEntry], target: &Path) -> Result<Vec<String>, LocaleError> {
    std::fs::create_dir_all(target)?;
    let mut produced = Vec::new();
    for e in entries.iter().filter(|e| e.enabled) {
        let name = e.output_name();
        let dest = target.join(&name);
        let status = Command::new("localedef")
            .arg("-i")
            .arg(e.locale.split(['.', '@']).next().unwrap_or(&e.locale))
            .arg("-f")
            .arg(&e.codeset)
            .arg(&dest)
            .status()
            .map_err(|err| {
                if err.kind() == std::io::ErrorKind::NotFound {
                    LocaleError::NoLocaledef
                } else {
                    LocaleError::Io(err)
                }
            })?;
        if !status.success() {
            return Err(LocaleError::Localedef {
                locale: e.output_name(),
                status: status.to_string(),
            });
        }
        produced.push(name);
    }
    Ok(produced)
}

/// Which enabled locales are missing from `target`.
pub fn missing(entries: &[LocaleEntry], target: &Path) -> Vec<String> {
    entries
        .iter()
        .filter(|e| e.enabled)
        .map(|e| e.output_name())
        .filter(|name| !target.join(name).exists())
        .collect()
}

/// Path of the generated locale archive (informational).
pub fn archive_path(target: &Path) -> PathBuf {
    target.join("locale-archive")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_enabled_and_commented_aaa() {
        // Arrange
        let text = "# en_US.UTF-8 UTF-8\nen_US.UTF-8 UTF-8\n# comment\n\nfr_FR ISO-8859-1\n";
        // Act
        let v = parse(text).unwrap();
        // Assert
        assert_eq!(v.len(), 3);
        assert!(v[0].locale == "en_US.UTF-8" && !v[0].enabled);
        assert!(v[1].enabled);
        assert_eq!(v[2].locale, "fr_FR");
        assert_eq!(v[2].codeset, "ISO-8859-1");
    }

    #[test]
    fn output_name_adds_codeset_aaa() {
        // Arrange / Act / Assert
        assert_eq!(
            LocaleEntry {
                locale: "en_US".into(),
                codeset: "UTF-8".into(),
                enabled: true
            }
            .output_name(),
            "en_US.UTF-8"
        );
        assert_eq!(
            LocaleEntry {
                locale: "en_US.UTF-8".into(),
                codeset: "UTF-8".into(),
                enabled: true
            }
            .output_name(),
            "en_US.UTF-8"
        );
    }

    #[test]
    fn malformed_line_fails_aaa() {
        // Arrange / Act / Assert
        assert!(matches!(
            parse("en_US.UTF-8\n"),
            Err(LocaleError::Malformed { .. })
        ));
    }

    #[test]
    fn missing_reports_absent_locales_aaa() {
        // Arrange
        let entries = parse("en_US.UTF-8 UTF-8\nfr_FR UTF-8\n").unwrap();
        let tmp = std::env::temp_dir().join(format!("mintlocale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("en_US.UTF-8")).unwrap();
        // Act
        let miss = missing(&entries, &tmp);
        // Assert
        assert_eq!(miss, vec!["fr_FR.UTF-8".to_string()]);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn generate_runs_localedef_aaa() {
        // Arrange — requires localedef on the host
        if Command::new("localedef").arg("--version").output().is_err() {
            return;
        }
        let entries = parse("C UTF-8\n").unwrap();
        let tmp = std::env::temp_dir().join(format!("mintlocale-gen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        // Act
        let produced = generate(&entries, &tmp).unwrap();
        // Assert
        assert_eq!(produced, vec!["C.UTF-8".to_string()]);
        assert!(tmp.join("C.UTF-8").is_dir());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
