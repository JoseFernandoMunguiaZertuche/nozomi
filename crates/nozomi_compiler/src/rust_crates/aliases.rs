//! What a crate writes for another name of one of its types: `impl Display for Table` in
//! `toml`, where `Table` is a `Map<String, Value>`. `rustdoc` leaves that out of its JSON, so
//! `rustc` has to say whether it is there.

use super::ask::{ask, Answer};
use super::docs::{ids, inner, Docs, Id, MAX_DEPTH};
use crate::json::{parse_nested, Json};
use std::path::Path;
use std::process::Command;

/// The traits that `rustc` is asked about. The error of a `parse` is shown as a text.
const TRAITS: [(&str, &str); 2] =
    [("Display", "std::fmt::Display"), ("FromStr", "std::str::FromStr<Err: std::fmt::Display>")];

struct Question {
    alias: Id,
    of: Id,
    path: String,
    short: &'static str,
    full: &'static str,
}

impl Question {
    fn line(&self) -> String {
        format!("const _: fn() = {{ fn has<T: {}>() {{}} has::<{}> }};", self.full, self.path)
    }
}

/// The names without parameters for a type of the crate that doesn't have the trait at all,
/// as far as `rustdoc` knows.
fn questions(docs: &Docs) -> Vec<Question> {
    let mut found = Vec::new();

    for (alias, of) in docs.aliases() {
        let Some(path) = docs.public(alias) else { continue };
        let about = docs.item(alias).map(|i| inner(i).1);
        let params = about.and_then(|a| a.get("generics")?.get("params")).map(Json::items).unwrap_or_default();
        let is_type = matches!(docs.kind(of), "struct" | "enum" | "union");

        if !params.is_empty() || !is_type {
            continue;
        }

        let impls = ids(docs.item(of).and_then(|t| inner(t).1.get("impls")));
        let known: Vec<&str> = impls.iter().filter_map(|i| written_trait(docs.item(*i)?)).collect();
        let missing = TRAITS.iter().filter(|(short, _)| !known.contains(short));
        found.extend(missing.map(|&(short, full)| Question { alias, of, path: path.into(), short, full }));
    }

    found.sort_by(|a, b| (&a.path, a.short).cmp(&(&b.path, b.short)));
    found
}

/// The last name of the trait of an `impl`, unless it is one for every type.
fn written_trait(imp: &Json) -> Option<&str> {
    let data = inner(imp).1;

    if data.has("blanket_impl").is_some() {
        return None;
    }

    data.has("trait")?.get("path")?.str()?.rsplit("::").next()
}

/// `text` is the JSON of the crate `name`, and `rustc` knows where the crate is.
pub fn with_aliases(name: &str, text: String, rustc: &dyn Fn() -> Command, work: &Path) -> String {
    let Some(docs) = Docs::read(name, &text, &|_| None) else { return text };
    let mut open = questions(&docs);
    let lines: Vec<String> = open.iter().map(Question::line).collect();
    // The type doesn't have the trait.
    let Some(answers) = ask(&lines, "E0277", "aliases", rustc, work) else { return text };
    let mut answers = answers.into_iter();
    open.retain(|_| answers.next() == Some(Answer::Fine));

    if open.is_empty() {
        return text;
    }

    add(&docs, &open, &text).unwrap_or(text)
}

/// The JSON with an `impl` for each answer, as `rustdoc` writes it, but with nothing in it.
fn add(docs: &Docs, found: &[Question], text: &str) -> Option<String> {
    let mut all = parse_nested(text, MAX_DEPTH)?;
    let index = all.at_mut(&["index"])?;
    let Json::Object(items) = &*index else { return None };
    let last = items.iter().filter_map(|(id, _)| id.parse::<i64>().ok()).max()?;

    for (question, number) in found.iter().zip(last + 1..) {
        let of = inner(docs.item(question.alias)?).1.get("type")?;
        let mut shown = String::new();
        of.write(&mut shown);
        let short = question.short;
        let imp = format!(
            r#"{{"name": null, "attrs": [], "inner": {{"impl": {{
                "generics": {{"params": [], "where_predicates": []}}, "items": [], "provided_trait_methods": [],
                "trait": {{"path": "{short}", "args": null}}, "for": {shown}}}}}}}"#
        );
        let Json::Object(items) = &mut *index else { return None };
        items.push((number.to_string(), parse_nested(&imp, MAX_DEPTH)?));
        let of = index.at_mut(&[&question.of.to_string(), "inner"])?.only_mut()?;

        if let Some(Json::Array(impls)) = of.at_mut(&["impls"]) {
            impls.push(Json::Int(number));
        }
    }

    let mut out = String::new();
    all.write(&mut out);
    Some(out)
}
