use crate::Block;

fn attr(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn emphasis(caption: Option<&str>) -> String {
    caption.filter(|c| !c.is_empty()).map_or(String::new(), |c| format!("\n\n*{c}*"))
}

/// A picture, with the block's id and width carried over for pandoc.
pub fn picture(b: &Block, path: &str) -> String {
    let caption = b.attr("caption").unwrap_or("").replace('[', "\\[").replace(']', "\\]");
    let mut at = Vec::new();
    if !b.id.is_empty() {
        at.push(format!("#{}", b.id));
    }
    if let Some(w) = b.attr("width").filter(|w| !w.is_empty()) {
        at.push(format!("width={w}"));
    }
    let at = if at.is_empty() { String::new() } else { format!("{{{}}}", at.join(" ")) };
    format!("![{caption}](<{path}>){at}")
}

/// An interactive page inside the document. `height` is in pixels.
pub fn frame(b: &Block, path: &str) -> String {
    let caption = b.attr("caption").unwrap_or("");
    let height: String = b.attr("height").unwrap_or("").chars().take_while(char::is_ascii_digit).collect();
    let height = if height.is_empty() { "620" } else { &height };
    format!("<iframe src=\"{}\" title=\"{}\" style=\"width:100%;height:{height}px;border:0\" loading=\"lazy\"></iframe>{}", attr(path), attr(caption), emphasis(Some(caption)))
}

pub fn mermaid(b: &Block, chart: &str) -> String {
    format!("```mermaid\n{}\n```{}", chart.trim_end_matches('\n'), emphasis(b.attr("caption")))
}

/// A source cited in a drawing.
pub struct Cited<'a> {
    /// The letter beside the words in the drawing.
    pub mark: &'a str,
    /// Markdown as written, which may hold a citation for pandoc.
    pub text: &'a str,
    pub url: &'a str,
}

/// The list under a drawing, one source to a line.
pub fn sources(list: &[Cited]) -> String {
    let mut out = String::new();
    for (i, r) in list.iter().enumerate() {
        out += if i == 0 { "\n\n" } else { "  \n" };
        out += &format!("<sup>{}</sup> ", r.mark);
        // HTML in a reference stays words. Addresses in `< >` are links.
        let parts: Vec<&str> = r.text.split('<').collect();
        let text = parts[1..].iter().fold(parts[0].to_string(), |s, p| s + if p.starts_with("http") { "<" } else { "\\<" } + p);
        out += &match (text.as_str(), r.url) {
            ("", u) => format!("<{u}>"),
            (t, "") => t.to_string(),
            (t, u) => format!("[{t}]({u})"),
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_in_a_block_s_place() {
        let d = crate::read("```mermarch {#f caption=\"A [b] \\\"c\\\"\" width=50% height=300px}\n```").unwrap();
        let b = &d.blocks[0];
        assert_eq!(picture(b, "d/f.svg"), "![A \\[b\\] \"c\"](<d/f.svg>){#f width=50%}");
        assert_eq!(picture(&Block::default(), "x.svg"), "![](<x.svg>)");
        assert!(frame(b, "d/f.html").contains("title=\"A [b] &quot;c&quot;\" style=\"width:100%;height:300px"));
        assert!(frame(&Block::default(), "x").contains("height:620px"));
        assert_eq!(mermaid(&Block::default(), "flowchart LR\n"), "```mermaid\nflowchart LR\n```");
        let list = [Cited { mark: "a", text: "[@smith]", url: "" }, Cited { mark: "b", text: "", url: "https://x.y" }, Cited { mark: "c", text: "Book", url: "https://x.y" }];
        assert_eq!(sources(&list), "\n\n<sup>a</sup> [@smith]  \n<sup>b</sup> <https://x.y>  \n<sup>c</sup> [Book](https://x.y)");
        assert_eq!(sources(&[]), "");
    }
}
