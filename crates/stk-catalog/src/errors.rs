//! Fehler- und Warnungscodes, erzeugt aus `register/errors.toml`. Es gibt keine anderen.

stk_catalog_macros::register_errors!();

impl ErrorCode {
    /// Register-Spalte «retryable» als Wahrheitswert (nur «ja» zählt).
    pub fn retryable(self) -> bool {
        self.retryable_text().trim_start().starts_with("ja")
    }
}
