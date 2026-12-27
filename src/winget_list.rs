use std::process::Command;

pub const WINGET_NOT_FOUND: i32 = 0x8A15_0014_u32 as i32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WingetList {
    Installed { version: String },
    NotInstalled,
    Failed { message: String },
}

impl WingetList {
    pub fn summary(&self) -> String {
        match self {
            WingetList::Installed { version } => format!("installed {version}"),
            WingetList::NotInstalled => "not installed".into(),
            WingetList::Failed { message } => format!("failed: {message}"),
        }
    }
}

pub fn query_winget(package_id: &str) -> WingetList {
    let program = std::env::var("CLEVERSHIM_WINGET").unwrap_or_else(|_| "winget".into());
    let output = Command::new(&program)
        .args(["list", "--id", package_id, "--disable-interactivity"])
        .output();
    match output {
        Ok(output) => {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            parse_winget_list(&text, output.status.code(), package_id)
        }
        Err(err) => WingetList::Failed {
            message: format!("could not run {program}: {err}"),
        },
    }
}

pub fn parse_winget_list(output: &str, exit_code: Option<i32>, package_id: &str) -> WingetList {
    // Only APPINSTALLER_CLI_ERROR_NO_APPLICATIONS_FOUND confirms absence.
    // Localized diagnostics and partial results are unsafe grounds for removal.
    if exit_code == Some(WINGET_NOT_FOUND) {
        return WingetList::NotInstalled;
    }
    if exit_code == Some(0) {
        if let Some(version) = version_on_matching_line(output, package_id) {
            return WingetList::Installed { version };
        }
    }
    WingetList::Failed {
        message: one_line(output),
    }
}

fn version_on_matching_line(output: &str, package_id: &str) -> Option<String> {
    for line in output.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(index) = tokens
            .iter()
            .position(|token| token.eq_ignore_ascii_case(package_id))
        else {
            continue;
        };
        let version = tokens.get(index + 1).copied().unwrap_or("unknown");
        if version.eq_ignore_ascii_case("version") {
            continue;
        }
        return Some(version.to_string());
    }
    None
}

fn one_line(output: &str) -> String {
    let text = output.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        "winget exited with an error".into()
    } else if text.chars().nth(400).is_some() {
        format!("{}…", text.chars().take(400).collect::<String>())
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_installed_not_installed_and_failed_query() {
        let table = "Name Id Version Source\nFFmpeg Gyan.FFmpeg 9.0.2 winget\n";
        assert_eq!(
            parse_winget_list(table, Some(0), "Gyan.FFmpeg"),
            WingetList::Installed {
                version: "9.0.2".into()
            }
        );
        assert_eq!(
            parse_winget_list(
                "No installed package found matching input criteria.",
                Some(-1978335212),
                "Gone.Pkg"
            ),
            WingetList::NotInstalled
        );
        assert_eq!(
            parse_winget_list("Failed when opening source", Some(1), "Gyan.FFmpeg"),
            WingetList::Failed {
                message: "Failed when opening source".into()
            }
        );
    }

    #[test]
    fn uncertain_queries_never_confirm_absence() {
        for code in [
            Some(0),
            None,
            Some(0x8A15_0004_u32 as i32),
            Some(0x8A15_0046_u32 as i32),
        ] {
            assert!(matches!(
                parse_winget_list("No installed package found", code, "Demo.Tool"),
                WingetList::Failed { .. }
            ));
        }
        assert!(matches!(
            parse_winget_list("", Some(0), "Demo.Tool"),
            WingetList::Failed { .. }
        ));
    }
}
