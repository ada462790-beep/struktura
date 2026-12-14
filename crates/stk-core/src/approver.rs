//! Test-Approver nach B-12.11: eine Policy-Datei bestätigt headless (CI, Evals).
//!
//! Entscheid Auftraggeber 14.12.2026: vorerst **unsigniert nur in Test-Builds** (Cargo-Feature
//! `test-approver`). Release-Builds lehnen jede Policy ab, solange die Signaturprüfung fehlt.

use serde::Deserialize;

/// Wem vertraut wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trust {
    /// Test-Build: unsignierte Policies erlaubt.
    TestBuild,
    /// Release-Build: nur signierte Policies aus dem Büro-Trust-Store (noch nicht implementiert).
    Release,
}

impl Trust {
    /// Vertrauen des laufenden Builds.
    pub fn current() -> Self {
        if cfg!(feature = "test-approver") {
            Trust::TestBuild
        } else {
            Trust::Release
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApproverPolicy {
    pub policy_id: String,
    #[serde(default)]
    pub issuer: Option<String>,
    pub valid_until: String,
    #[serde(default)]
    pub scope: Scope,
    pub confirm: Confirm,
    #[serde(default)]
    pub scripted: Vec<Scripted>,
    #[serde(default)]
    pub signature: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Scope {
    #[serde(default)]
    pub projects: Vec<String>,
    #[serde(default)]
    pub variants: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Confirm {
    #[serde(default)]
    pub reasons: Vec<String>,
    #[serde(default)]
    pub only_entity_kinds: Option<Vec<String>>,
    #[serde(default)]
    pub max_deletions: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Scripted {
    #[serde(rename = "match")]
    pub matcher: ScriptMatch,
    pub decision: String,
    #[serde(default)]
    pub comment: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ScriptMatch {
    #[serde(default)]
    pub proposal_comment_contains: Option<String>,
}

/// Ergebnis der Policy für eine Übernahme.
#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    /// Bestätigt; der Text erscheint als Bestätiger im Audit.
    Confirm(String),
    Reject(String),
    /// Policy deckt den Fall nicht ab: Bestätigung durch den Menschen nötig.
    NotCovered,
}

impl ApproverPolicy {
    /// Lädt eine Policy. Ohne gültige Signatur nur im Test-Build.
    pub fn load(text: &str, trust: Trust) -> Result<Self, String> {
        let p: ApproverPolicy =
            serde_json::from_str(text).map_err(|e| format!("Policy unlesbar: {e}"))?;
        match trust {
            Trust::TestBuild => Ok(p),
            Trust::Release => Err(format!(
                "Policy «{}» abgelehnt: Release-Builds akzeptieren nur signierte Policies aus dem Büro-Trust-Store (Signaturprüfung folgt)",
                p.policy_id
            )),
        }
    }

    /// Entscheidet über eine Übernahme, die eine Bestätigung braucht (Z14).
    pub fn decide(
        &self,
        reasons: &[&str],
        categories: &[String],
        deletions: usize,
        reason: Option<&str>,
        now: &str,
    ) -> Decision {
        for s in &self.scripted {
            if let (Some(needle), Some(r)) = (&s.matcher.proposal_comment_contains, reason)
                && r.contains(needle.as_str())
            {
                return match s.decision.as_str() {
                    "reject" => Decision::Reject(s.comment.clone()),
                    _ => Decision::Confirm(format!("policy:{}", self.policy_id)),
                };
            }
        }
        if now > self.valid_until.as_str() {
            return Decision::NotCovered;
        }
        if !self.scope.variants.is_empty() && !self.scope.variants.iter().any(|v| v == "main") {
            return Decision::NotCovered;
        }
        if !reasons
            .iter()
            .all(|r| self.confirm.reasons.iter().any(|c| c == r))
        {
            return Decision::NotCovered;
        }
        if let Some(max) = self.confirm.max_deletions
            && deletions > max
        {
            return Decision::NotCovered;
        }
        if let Some(kinds) = &self.confirm.only_entity_kinds {
            let norm = |s: &str| s.to_lowercase().replace('_', "");
            if !categories
                .iter()
                .all(|c| kinds.iter().any(|k| norm(k) == norm(c)))
            {
                return Decision::NotCovered;
            }
        }
        Decision::Confirm(format!("policy:{}", self.policy_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: &str = r#"{"policy_id": "eval-levels", "issuer": "ci-test", "valid_until": "2027-12-31T23:59:59Z",
        "scope": {"projects": ["fixture:*"], "variants": ["main"]},
        "confirm": {"reasons": ["accept_in_mode_vorschlagen"], "only_entity_kinds": ["level"], "max_deletions": 0},
        "scripted": [{"match": {"proposal_comment_contains": "EV-F-0007"}, "decision": "reject", "comment": "Bitte Brandabschnitt EG beachten"}]}"#;

    #[test]
    fn release_build_rejects_unsigned_policy() {
        let e = ApproverPolicy::load(P, Trust::Release).expect_err("release");
        assert!(e.contains("signierte"));
        assert!(ApproverPolicy::load(P, Trust::TestBuild).is_ok());
    }

    #[test]
    fn decides_within_scope_only() {
        let p = ApproverPolicy::load(P, Trust::TestBuild).expect("load");
        let now = "2026-12-14T00:00:00Z";
        let r = ["accept_in_mode_vorschlagen"];
        assert_eq!(
            p.decide(&r, &["level".into()], 0, None, now),
            Decision::Confirm("policy:eval-levels".into())
        );
        assert_eq!(
            p.decide(&r, &["duct".into()], 0, None, now),
            Decision::NotCovered
        );
        assert_eq!(
            p.decide(&r, &["level".into()], 1, None, now),
            Decision::NotCovered
        );
        assert_eq!(
            p.decide(&["deletions_over_20"], &["level".into()], 0, None, now),
            Decision::NotCovered
        );
        assert_eq!(
            p.decide(&r, &["level".into()], 0, None, "2028-01-01T00:00:00Z"),
            Decision::NotCovered
        );
        assert!(matches!(
            p.decide(&r, &["level".into()], 0, Some("Test EV-F-0007"), now),
            Decision::Reject(_)
        ));
    }
}
