//! Which types of a crate still use what they borrow when they go away, as a `Box<dyn Fn() + 'a>`
//! in a private field does. `rustdoc` leaves out private fields, so `rustc` has to say it.

use super::ask::{ask, Answer};
use super::docs::{inner, Docs, Id, MAX_DEPTH};
use crate::json::{parse_nested, Json};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

/// Marks such a type.
pub const USES_BORROWS: &str = "uses_borrows_at_end";

/// What a type parameter can be: anything, an array as for a `SmallVec`, or something to write
/// to as for a `BufWriter`.
const GIVEN: [&str; 3] = ["&'a u8", "[&'a u8; 1]", "&'a mut Vec<u8>"];

/// The types that can borrow, with what stands in their brackets for a borrow of `'a`.
fn questions(docs: &Docs) -> Vec<(Id, String)> {
    let mut found = Vec::new();

    for (id, item) in docs.items() {
        let all = GIVEN.map(|given| question(docs, id, item, given));
        found.extend(all.into_iter().flatten().map(|ty| (id, ty)));
    }

    found.sort_by(|a, b| (&a.1, a.0).cmp(&(&b.1, b.0)));
    found.dedup();
    found
}
/// `given` stands for each type parameter.
fn question(docs: &Docs, id: Id, item: &Json, given: &str) -> Option<String> {
    let (kind, data) = inner(item);

    if !matches!(kind, "struct" | "enum" | "union") {
        return None;
    }

    let path = path(docs, id)?;
    let params = data.get("generics")?.get("params")?.items();
    let mut args = Vec::new();

    for (kind, about) in params.iter().filter_map(|p| p.get("kind")?.only()) {
        match kind {
            "lifetime" => args.push("'a"),
            _ if about.has("default").is_some() => {}
            "type" => args.push(given),
            _ => args.push("1"),
        }
    }

    let can_borrow = args.contains(&"'a") || args.contains(&given);
    can_borrow.then(|| format!("{path}<{}>", args.join(", ")))
}
/// Not everything in `alloc` is stable there: `io::BufWriter` is only a part of `std`.
fn path(docs: &Docs, id: Id) -> Option<String> {
    let declared = docs.declared(id)?.path.as_slice();

    match (docs.public(id), declared) {
        (Some(path), _) if !matches!(path.split("::").next()?, "alloc" | "core") => Some(path.into()),
        (Some(path), _) => Some(format!("std::{}", path.split_once("::")?.1)),
        (None, [krate, module, .., name]) if matches!(krate.as_str(), "alloc" | "core") => {
            Some(format!("std::{module}::{name}"))
        }
        _ => None,
    }
}
/// A program where the value goes away after what it borrows, which is only right if its end
/// doesn't look at that.
fn line(ty: &str) -> String {
    format!(
        "const _: fn() = {{ fn keep<'a>(_: &mut Option<{ty}>, _: &'a u8) {{}} \
         fn test() {{ let mut a = None; let b = 0; keep(&mut a, &b); }} test }};"
    )
}

/// `text` is the JSON of the crate `name`, and `rustc` knows where the crate is.
pub fn with_ends(name: &str, text: String, rustc: &dyn Fn() -> Command, work: &Path) -> String {
    let Some(docs) = Docs::read(name, &text, &|_| None) else { return text };
    let open = questions(&docs);
    let lines: Vec<String> = open.iter().map(|(_, ty)| line(ty)).collect();
    let answers = ask(&lines, "E0597", "ends", rustc, work).unwrap_or_default();
    let found: BTreeSet<Id> =
        open.iter().zip(answers).filter(|(_, a)| *a == Answer::Mistake).map(|(q, _)| q.0).collect();

    if found.is_empty() {
        return text;
    }

    mark(&found, &text).unwrap_or(text)
}

fn mark(found: &BTreeSet<Id>, text: &str) -> Option<String> {
    let mut all = parse_nested(text, MAX_DEPTH)?;

    for id in found {
        if let Json::Object(about) = all.at_mut(&["index", &id.to_string(), "inner"])?.only_mut()? {
            about.push((USES_BORROWS.into(), Json::Bool(true)));
        }
    }

    let mut out = String::new();
    all.write(&mut out);
    Some(out)
}
