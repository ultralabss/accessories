//! Markdown to a page. HTML in the file is shown as text and never runs; pictures come only from beside the file.
use pulldown_cmark::{html, CowStr, Event, Options, Parser, Tag, TagEnd};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Page {
    pub html: String,
    pub heads: Vec<Head>,
}
#[derive(Debug, PartialEq, Serialize)]
pub struct Head {
    pub text: String,
    pub level: u8,
    pub line: u32,
}

/// Where a link may lead: a web page or a mail, a place on this page, or a file beside this one.
fn safe(url: &str) -> bool {
    let u = url.to_lowercase();
    u.starts_with("https://") || u.starts_with("http://") || u.starts_with("mailto:") || u.starts_with('#') || near(url)
}
/// A path from the folder of the file. Whole paths and other computers are out: Windows would sign in there by itself.
pub fn near(url: &str) -> bool {
    let u = url.replace("%5c", "\\").replace("%5C", "\\").replace("%2f", "/").replace("%2F", "/").replace("%3a", ":").replace("%3A", ":");
    !u.is_empty() && !u.starts_with(['/', '\\', '#']) && !u.contains(':')
}
/// `picture` gives the address of a picture beside the file.
pub fn page(text: &str, picture: impl Fn(&str) -> String) -> Page {
    let ends: Vec<usize> = text.match_indices('\n').map(|(i, _)| i).collect();
    let line = |at: usize| ends.partition_point(|e| *e < at) as u32 + 1;
    let o = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_FOOTNOTES | Options::ENABLE_GFM | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut heads: Vec<Head> = vec![];
    let (mut in_head, mut in_meta, mut deep) = (false, false, 0usize);
    let mut out = vec![];
    for (e, at) in Parser::new_ext(text, o).into_offset_iter() {
        // Each block at the top says where it is, so that both sides can scroll together.
        if deep == 0 {
            out.push(Event::Html(CowStr::from(format!("<i data-line=\"{}\"></i>", line(at.start)))));
        }
        match &e {
            Event::Start(_) => deep += 1,
            Event::End(_) => deep = deep.saturating_sub(1),
            _ => {}
        }
        let e = match e {
            Event::Start(Tag::MetadataBlock(_)) => {
                in_meta = true;
                Event::Html("<pre class=\"meta\">".into())
            }
            Event::End(TagEnd::MetadataBlock(_)) => {
                in_meta = false;
                Event::Html("</pre>".into())
            }
            Event::Text(t) if in_meta => Event::Text(t),
            Event::Start(Tag::Heading { level, .. }) => {
                in_head = true;
                heads.push(Head { text: String::new(), level: level as u8, line: line(at.start) });
                Event::Start(Tag::Heading { level, id: Some(format!("h{}", line(at.start)).into()), classes: vec![], attrs: vec![] })
            }
            Event::End(TagEnd::Heading(l)) => {
                in_head = false;
                Event::End(TagEnd::Heading(l))
            }
            Event::Html(h) | Event::InlineHtml(h) => {
                // The two that people use in Markdown and that can do no harm
                match h.trim().to_lowercase().as_str() {
                    "<br>" | "<br/>" | "<br />" => Event::Html("<br>".into()),
                    s if s.starts_with("<!--") && s.ends_with("-->") => continue,
                    _ => Event::Text(h),
                }
            }
            Event::Start(Tag::Link { link_type, dest_url, title, id }) => Event::Start(Tag::Link { link_type, dest_url: if safe(&dest_url) { dest_url } else { "#".into() }, title, id }),
            Event::Start(Tag::Image { link_type, dest_url, title, id }) => {
                let own = near(&dest_url).then(|| picture(&dest_url)).unwrap_or_default();
                // The address of one from the web stays in its title, it is not loaded.
                let title = if own.is_empty() { dest_url.clone() } else { title };
                Event::Start(Tag::Image { link_type, dest_url: own.into(), title, id })
            }
            e => e,
        };
        if in_head {
            if let (Event::Text(t) | Event::Code(t), Some(h)) = (&e, heads.last_mut()) {
                h.text.push_str(t);
            }
        }
        out.push(e);
    }
    let mut html = String::with_capacity(text.len() * 2);
    html::push_html(&mut html, out.into_iter());
    Page { html, heads }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(s: &str) -> String {
        page(s, |u| format!("pic:{u}")).html
    }
    #[test]
    fn makes_a_page() {
        let p = page("# Nadpis `x`\n\n- [x] hotovo\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n## Druhý\n", |_| String::new());
        assert_eq!(p.heads, [Head { text: "Nadpis x".into(), level: 1, line: 1 }, Head { text: "Druhý".into(), level: 2, line: 9 }]);
        assert!(p.html.contains("<table>") && p.html.contains("checkbox") && p.html.contains("id=\"h9\"") && p.html.contains("data-line=\"3\""), "{}", p.html);
    }
    #[test]
    fn nothing_in_it_runs() {
        for s in ["<script>alert(1)</script>", "a <img src=x onerror=alert(1)> b", "<iframe src=\"//x\"></iframe>", "x <svg onload=alert(1)>"] {
            let h = html(s);
            assert!(!h.contains("<script") && !h.contains("<img") && !h.contains("<iframe") && !h.contains("<svg"), "{h}");
        }
        assert!(!html("[a](javascript:alert(1)) [b](file:///c:/x) [c](\\\\\\\\srv\\\\x)").contains("href=\"j"));
        assert!(html("[a](file:///c:/x)").contains("href=\"#\""));
    }
    #[test]
    fn pictures_only_from_beside_the_file() {
        assert!(html("![a](img/x.png)").contains("src=\"pic:img/x.png\""));
        for s in ["![a](https://x.y/z.png)", "![a](//srv/x.png)", "![a](%5c%5csrv/x.png)", "![a](C:/x.png)", "![a](data:image/png;base64,xx)"] {
            assert!(html(s).contains("src=\"\""), "{s} {}", html(s));
        }
    }
}
