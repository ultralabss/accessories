//! What the page asks the program about a text, for `tests/page.js`: one question in JSON on each line, one answer back.
use std::io::{BufRead, Write};
use ultra_text::{markdown, shape};

fn main() {
    let mut out = std::io::stdout().lock();
    for l in std::io::stdin().lock().lines() {
        let v: serde_json::Value = serde_json::from_str(&l.unwrap()).unwrap();
        let s = |k: &str| v["a"][k].as_str().unwrap_or_default().to_string();
        fn either<T: serde::Serialize>(r: Result<T, shape::Wrong>) -> serde_json::Value {
            match r {
                Ok(v) => serde_json::json!({ "ok": v }),
                Err(e) => serde_json::json!({ "no": e }),
            }
        }
        let a = match v["n"].as_str().unwrap() {
            "tree" => either(shape::tree(&s("text"), &s("lang"))),
            "check" => either(Ok(shape::check(&s("text"), &s("lang")))),
            "table" => either(Ok(shape::table(&s("text")))),
            "format" => either(shape::format(&s("text"), &s("lang"), v["a"]["small"] == true)),
            "page" => either(Ok(markdown::page(&s("text"), |u| format!("sample/{u}")))),
            n => panic!("{n}"),
        };
        writeln!(out, "{a}").unwrap();
    }
}
