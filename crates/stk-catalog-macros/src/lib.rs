//! `#[command]` und `register_errors!` (A02, A28).
//!
//! `#[command(...)]` steht auf dem Eingabe-Struct eines Befehls. Beim Build liest das Makro
//! `register/commands.toml` und vergleicht Name, Stufe, Seiteneffekt, Meilenstein und Profile.
//! Fehlt der Eintrag oder weicht ein Feld ab, ist das ein Compile-Fehler. Der Zweck kommt aus dem
//! Register, nie aus dem Code.

use std::path::{Path, PathBuf};

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::quote;
use serde::Deserialize;
use syn::{DeriveInput, Expr, ExprArray, ExprLit, Lit, LitInt, LitStr, Type, parse_macro_input};

#[derive(Debug, Deserialize)]
struct RegFile {
    command: Vec<RegCommand>,
}

#[derive(Debug, Deserialize, Clone)]
struct RegCommand {
    name: String,
    purpose: String,
    level: String,
    side_effect: String,
    job: bool,
    milestone: String,
    profiles: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ErrFile {
    error: Vec<ErrEntry>,
    #[serde(default)]
    warning: Vec<WarnEntry>,
}

#[derive(Debug, Deserialize)]
struct ErrEntry {
    code: String,
    meaning: String,
    retryable: String,
    hint: String,
}

#[derive(Debug, Deserialize)]
struct WarnEntry {
    code: String,
    meaning: String,
}

/// Sucht `register/` aufwärts ab dem Manifest der übersetzten Crate.
fn register_dir() -> Result<PathBuf, String> {
    let start = std::env::var("CARGO_MANIFEST_DIR").map_err(|e| e.to_string())?;
    let mut dir: &Path = Path::new(&start);
    loop {
        let cand = dir.join("register").join("commands.toml");
        if cand.exists() {
            return Ok(dir.join("register"));
        }
        dir = dir
            .parent()
            .ok_or("register/commands.toml nicht gefunden")?;
    }
}

/// Angaben im Attribut.
#[derive(Default)]
struct Attr {
    name: Option<String>,
    level: Option<String>,
    side_effect: Option<String>,
    milestone: Option<String>,
    profiles: Option<Vec<String>>,
    job: Option<bool>,
    version: Option<u32>,
    output: Option<Type>,
}

/// Vergleicht das Attribut mit dem Register. Rein, damit es ohne Compiler testbar ist.
fn check(
    attr_name: &str,
    level: &str,
    side_effect: &str,
    milestone: &str,
    profiles: &[String],
    job: bool,
    reg: &[RegCommand],
) -> Result<RegCommand, String> {
    let Some(c) = reg.iter().find(|c| c.name == attr_name) else {
        return Err(format!(
            "Befehl «{attr_name}» steht nicht in register/commands.toml. Ein neuer Befehl beginnt mit einem \
             Registereintrag, den der Auftraggeber freigibt (CLAUDE.md «Einen Befehl hinzufügen»)."
        ));
    };
    let mut diffs = Vec::new();
    if c.level != level {
        diffs.push(format!("level: Register «{}», Code «{level}»", c.level));
    }
    if c.side_effect != side_effect {
        diffs.push(format!(
            "side_effect: Register «{}», Code «{side_effect}»",
            c.side_effect
        ));
    }
    if c.milestone != milestone {
        diffs.push(format!(
            "milestone: Register «{}», Code «{milestone}»",
            c.milestone
        ));
    }
    if c.profiles != profiles {
        diffs.push(format!(
            "profiles: Register {:?}, Code {:?}",
            c.profiles, profiles
        ));
    }
    if c.job != job {
        diffs.push(format!("job: Register {}, Code {job}", c.job));
    }
    if diffs.is_empty() {
        Ok(c.clone())
    } else {
        Err(format!(
            "Befehl «{attr_name}» weicht vom Register ab: {}",
            diffs.join("; ")
        ))
    }
}

fn lit_str(e: &Expr) -> syn::Result<String> {
    match e {
        Expr::Lit(ExprLit {
            lit: Lit::Str(s), ..
        }) => Ok(s.value()),
        other => Err(syn::Error::new_spanned(other, "Zeichenkette erwartet")),
    }
}

/// Markiert das Eingabe-Struct eines Befehls und prüft es gegen das Register.
///
/// ```ignore
/// #[command(name = "catalog.search", level = "lesen", side_effect = "keiner",
///           milestone = "I1", profiles = ["core"], output = SearchOutput)]
/// #[derive(Deserialize, JsonSchema)]
/// pub struct CatalogSearch { … }
/// ```
#[proc_macro_attribute]
pub fn command(attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut a = Attr::default();
    let parser = syn::meta::parser(|meta| {
        let key = meta
            .path
            .get_ident()
            .map(|i| i.to_string())
            .unwrap_or_default();
        let value: Expr = meta.value()?.parse()?;
        match key.as_str() {
            "name" => a.name = Some(lit_str(&value)?),
            "level" => a.level = Some(lit_str(&value)?),
            "side_effect" => a.side_effect = Some(lit_str(&value)?),
            "milestone" => a.milestone = Some(lit_str(&value)?),
            "job" => match &value {
                Expr::Lit(ExprLit {
                    lit: Lit::Bool(b), ..
                }) => a.job = Some(b.value),
                other => return Err(syn::Error::new_spanned(other, "true oder false erwartet")),
            },
            "version" => match &value {
                Expr::Lit(ExprLit {
                    lit: Lit::Int(i), ..
                }) => a.version = Some(i.base10_parse()?),
                other => return Err(syn::Error::new_spanned(other, "Ganzzahl erwartet")),
            },
            "profiles" => {
                let arr: ExprArray = syn::parse2(quote!(#value))?;
                a.profiles = Some(arr.elems.iter().map(lit_str).collect::<syn::Result<_>>()?);
            }
            "output" => a.output = Some(syn::parse2(quote!(#value))?),
            _ => return Err(meta.error(format!("unbekanntes Feld «{key}»"))),
        }
        Ok(())
    });
    parse_macro_input!(attr with parser);
    let input = parse_macro_input!(item as DeriveInput);
    match expand(a, &input) {
        Ok(ts) => ts.into(),
        Err(e) => {
            let err = e.to_compile_error();
            quote!(#input #err).into()
        }
    }
}

fn expand(a: Attr, input: &DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let span = Span::call_site();
    let need = |v: Option<String>, f: &str| {
        v.ok_or_else(|| syn::Error::new(span, format!("#[command]: Feld «{f}» fehlt")))
    };
    let name = need(a.name, "name")?;
    let level = need(a.level, "level")?;
    let side_effect = need(a.side_effect, "side_effect")?;
    let milestone = need(a.milestone, "milestone")?;
    let profiles = a
        .profiles
        .ok_or_else(|| syn::Error::new(span, "#[command]: Feld «profiles» fehlt"))?;
    let job = a.job.unwrap_or(false);
    let version = a.version.unwrap_or(1);
    let output = a
        .output
        .ok_or_else(|| syn::Error::new(span, "#[command]: Feld «output» fehlt"))?;

    let dir = register_dir().map_err(|e| syn::Error::new(span, e))?;
    let path = dir.join("commands.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| syn::Error::new(span, e.to_string()))?;
    let reg: RegFile = toml::from_str(&text).map_err(|e| syn::Error::new(span, e.to_string()))?;
    let c = check(
        &name,
        &level,
        &side_effect,
        &milestone,
        &profiles,
        job,
        &reg.command,
    )
    .map_err(|e| syn::Error::new(span, e))?;

    let ident = &input.ident;
    let purpose = LitStr::new(&c.purpose, span);
    let path_lit = LitStr::new(&path.to_string_lossy(), span);
    let version = LitInt::new(&version.to_string(), span);
    let profiles_lits = profiles.iter().map(|p| LitStr::new(p, span));
    // Doku mit Beispielen (Kontrakttests, B-12.2.1), falls vorhanden.
    let doc_path = dir
        .parent()
        .map(|r| r.join("docs").join("commands").join(format!("{name}.md")));
    let doc = match doc_path.filter(|p| p.exists()) {
        Some(p) => {
            let l = LitStr::new(&p.to_string_lossy(), span);
            quote!(::core::option::Option::Some(include_str!(#l)))
        }
        None => quote!(::core::option::Option::None),
    };
    Ok(quote! {
        #input

        impl ::stk_catalog::CommandSpec for #ident {
            const NAME: &'static str = #name;
            const VERSION: u32 = #version;
            const PURPOSE: &'static str = #purpose;
            const LEVEL: &'static str = #level;
            const SIDE_EFFECT: &'static str = #side_effect;
            const JOB: bool = #job;
            const MILESTONE: &'static str = #milestone;
            const PROFILES: &'static [&'static str] = &[#(#profiles_lits),*];
            const DOC: ::core::option::Option<&'static str> = #doc;
            type Output = #output;
        }

        const _: () = {
            // Neu übersetzen, wenn sich das Register ändert.
            const _REGISTER: &[u8] = include_bytes!(#path_lit);
            ::stk_catalog::inventory::submit! {
                ::stk_catalog::CommandEntry::of::<#ident>()
            }
        };
    })
}

/// Erzeugt `ErrorCode` und `WarningCode` aus `register/errors.toml`. Andere Codes gibt es nicht.
#[proc_macro]
pub fn register_errors(_input: TokenStream) -> TokenStream {
    let span = Span::call_site();
    let result = (|| -> Result<proc_macro2::TokenStream, String> {
        let path = register_dir()?.join("errors.toml");
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let f: ErrFile = toml::from_str(&text).map_err(|e| e.to_string())?;
        let path_lit = LitStr::new(&path.to_string_lossy(), span);
        let e_idents: Vec<_> = f
            .error
            .iter()
            .map(|e| syn::Ident::new(&e.code, span))
            .collect();
        let e_codes = f.error.iter().map(|e| LitStr::new(&e.code, span));
        let e_meanings = f.error.iter().map(|e| LitStr::new(&e.meaning, span));
        let e_hints = f.error.iter().map(|e| LitStr::new(&e.hint, span));
        let e_retry = f.error.iter().map(|e| LitStr::new(&e.retryable, span));
        let w_idents: Vec<_> = f
            .warning
            .iter()
            .map(|w| syn::Ident::new(&w.code, span))
            .collect();
        let w_codes = f.warning.iter().map(|w| LitStr::new(&w.code, span));
        let w_meanings = f.warning.iter().map(|w| LitStr::new(&w.meaning, span));
        let e2 = e_idents.clone();
        let e3 = e_idents.clone();
        let e4 = e_idents.clone();
        let w2 = w_idents.clone();
        Ok(quote! {
            const _ERRORS_REGISTER: &[u8] = include_bytes!(#path_lit);

            /// Fehlercodes aus `register/errors.toml` (C §4).
            #[allow(non_camel_case_types)]
            #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub enum ErrorCode { #(#e_idents),* }

            impl ErrorCode {
                pub const ALL: &'static [ErrorCode] = &[#(ErrorCode::#e2),*];
                pub fn code(self) -> &'static str { match self { #(ErrorCode::#e3 => #e_codes),* } }
                pub fn meaning(self) -> &'static str { match self { #(ErrorCode::#e4 => #e_meanings),* } }
                pub fn register_hint(self) -> &'static str {
                    const H: &[&str] = &[#(#e_hints),*];
                    H[self as usize]
                }
                /// Register-Spalte «retryable» (ja/nein/…)
                pub fn retryable_text(self) -> &'static str {
                    const R: &[&str] = &[#(#e_retry),*];
                    R[self as usize]
                }
                pub fn from_code(s: &str) -> Option<Self> { Self::ALL.iter().copied().find(|c| c.code() == s) }
            }

            /// Warnungscodes aus `register/errors.toml` (C §4.1). Warnungen blockieren nie.
            #[allow(non_camel_case_types)]
            #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub enum WarningCode { #(#w_idents),* }

            impl WarningCode {
                pub fn code(self) -> &'static str { match self { #(WarningCode::#w2 => #w_codes),* } }
                pub fn meaning(self) -> &'static str {
                    const M: &[&str] = &[#(#w_meanings),*];
                    M[self as usize]
                }
            }
        })
    })();
    match result {
        Ok(ts) => ts.into(),
        Err(e) => syn::Error::new(span, e).to_compile_error().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reg() -> Vec<RegCommand> {
        vec![RegCommand {
            name: "catalog.search".into(),
            purpose: "Suchen".into(),
            level: "lesen".into(),
            side_effect: "keiner".into(),
            job: false,
            milestone: "I1".into(),
            profiles: vec!["core".into()],
        }]
    }

    #[test]
    fn missing_command_is_refused() {
        let e = check(
            "duct.fly",
            "lesen",
            "keiner",
            "I1",
            &["core".into()],
            false,
            &reg(),
        )
        .expect_err("fehlt");
        assert!(e.contains("nicht in register/commands.toml"));
    }

    #[test]
    fn deviations_are_listed() {
        let e = check(
            "catalog.search",
            "vorschlagen",
            "keiner",
            "I2",
            &[],
            false,
            &reg(),
        )
        .expect_err("abw");
        assert!(e.contains("level") && e.contains("milestone") && e.contains("profiles"));
        assert!(
            check(
                "catalog.search",
                "lesen",
                "keiner",
                "I1",
                &["core".into()],
                false,
                &reg()
            )
            .is_ok()
        );
    }
}
