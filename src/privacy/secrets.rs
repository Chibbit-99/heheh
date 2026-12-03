use regex::Regex;
use std::sync::OnceLock;

/// A possible secret found in an added diff line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundSecret {
    pub file: String,
    pub line: usize,
    pub kind: String,
}

fn secret_patterns() -> &'static [(&'static str, Regex)] {
    static PATTERNS: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            (
                "a private key",
                r"-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP |ENCRYPTED )?PRIVATE KEY( BLOCK)?-----",
            ),
            ("an AWS access key", r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b"),
            (
                "a GitHub token",
                r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{60,})\b",
            ),
            (
                "an AI provider key",
                r"\bsk-(?:ant-|proj-)?[A-Za-z0-9_-]{32,}\b",
            ),
            ("a Slack token", r"\bxox[abposr]-[A-Za-z0-9-]{10,}\b"),
            ("a Google API key", r"\bAIza[0-9A-Za-z_-]{35}\b"),
            ("a Stripe live key", r"\b(?:sk|rk)_live_[0-9A-Za-z]{20,}\b"),
            (
                "a password in a connection address",
                r"(?i)\b[a-z][a-z0-9+.-]*://[^\s:/@]+:[^\s:/@]{6,}@[\w.-]+",
            ),
        ]
        .into_iter()
        .map(|(kind, pattern)| (kind, Regex::new(pattern).expect("valid secret pattern")))
        .collect()
    })
}

fn placeholder_pattern() -> &'static Regex {
    static PLACEHOLDER: OnceLock<Regex> = OnceLock::new();
    PLACEHOLDER.get_or_init(|| {
        Regex::new(r"(?i)example|placeholder|your[_-]?(api[_-]?)?key|xxxx|<[a-z_ -]+>")
            .expect("valid placeholder pattern")
    })
}

/// Finds likely secrets in added lines of a unified git diff. Removed lines are ignored.
pub fn find_secrets(diff: &str) -> Vec<FoundSecret> {
    let mut found = Vec::new();
    let mut file = String::new();
    let mut line = 0usize;

    for text in diff.split('\n') {
        if let Some(path) = text.strip_prefix("+++ ") {
            file = path.strip_prefix("b/").unwrap_or(path).trim().to_owned();
            continue;
        }
        if let Some(hunk) = text.strip_prefix("@@ ") {
            if let Some(start) = hunk
                .split_whitespace()
                .nth(1)
                .and_then(|part| part.strip_prefix('+'))
            {
                if let Some(number) = start.split(',').next().and_then(|part| part.parse().ok()) {
                    line = number;
                    continue;
                }
            }
        }
        if let Some(added) = text.strip_prefix('+') {
            if !placeholder_pattern().is_match(added) {
                if let Some((kind, _)) = secret_patterns()
                    .iter()
                    .find(|(_, pattern)| pattern.is_match(added))
                {
                    if found.len() < 20 {
                        found.push(FoundSecret {
                            file: file.clone(),
                            line,
                            kind: (*kind).to_owned(),
                        });
                    }
                }
            }
            line += 1;
        } else if !text.starts_with('-') {
            line += 1;
        }
    }
    found
}

/// Produces the warning shown before committing a diff containing possible secrets.
pub fn secret_warning(found: &[FoundSecret]) -> Option<String> {
    if found.is_empty() {
        return None;
    }
    let where_found = found
        .iter()
        .take(5)
        .map(|one| format!("{}:{} ({})", one.file, one.line, one.kind))
        .collect::<Vec<_>>()
        .join(", ");
    let plural = found.len() != 1;
    let extra = if found.len() > 5 {
        format!(", and {} more", found.len() - 5)
    } else {
        String::new()
    };
    Some(format!(
        "Possible secret{} in what would be committed: {}{}. Take {} out, or commit anyway if {}.",
        if plural { "s" } else { "" },
        where_found,
        extra,
        if plural { "them" } else { "it" },
        if plural {
            "they aren’t"
        } else {
            "it isn’t one"
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_secret_shapes_and_line_numbers() {
        let diff = concat!(
            "diff --git a/.env b/.env\n--- a/.env\n+++ b/.env\n@@ -0,0 +1,4 @@\n",
            "+AWS=AKIA1234567890ABCDEF\n",
            "+GH=ghp_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
            "+SLACK=xoxb-1234567890\n",
            "+DB=postgres://user:supersecret@db.internal.test\n",
        );
        let found = find_secrets(diff);
        assert_eq!(found.len(), 4);
        assert_eq!(found[0].kind, "an AWS access key");
        assert_eq!(found[1].kind, "a GitHub token");
        assert_eq!(found[2].kind, "a Slack token");
        assert_eq!(found[3].kind, "a password in a connection address");
        assert_eq!(found[3].line, 4);
    }

    #[test]
    fn ignores_removed_lines_and_placeholders() {
        let diff = concat!(
            "--- a/file\n+++ b/file\n@@ -1,2 +1,3 @@\n",
            "-AKIA1234567890ABCDEF\n context\n",
            "+token=your_api_key\n",
            "+token=sk-ant-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n",
        );
        let found = find_secrets(diff);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].line, 3);
    }

    #[test]
    fn warning_is_bounded_and_handles_singular_and_plural() {
        let one = vec![FoundSecret {
            file: "a".into(),
            line: 3,
            kind: "a GitHub token".into(),
        }];
        assert_eq!(
            secret_warning(&one).as_deref(),
            Some(
                "Possible secret in what would be committed: a:3 (a GitHub token). Take it out, or commit anyway if it isn’t one."
            )
        );
        assert_eq!(secret_warning(&[]), None);
        let many = (0..7)
            .map(|n| FoundSecret {
                file: "x".into(),
                line: n,
                kind: "kind".into(),
            })
            .collect::<Vec<_>>();
        let warning = secret_warning(&many).unwrap();
        assert!(warning.contains(", and 2 more."));
        assert!(warning.contains("Take them out"));
    }

    #[test]
    fn caps_findings_at_twenty() {
        let diff = format!(
            "--- a/x\n+++ b/x\n@@ -0,0 +1,25 @@\n{}",
            "+AKIA1234567890ABCDEF\n".repeat(25)
        );
        assert_eq!(find_secrets(&diff).len(), 20);
    }
}
