#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Root {
    pub size: (f32, f32),
    pub boxed: bool,
}

fn tag(text: &str) -> Option<&str> {
    let mut rest = text;
    loop {
        rest = &rest[rest.find('<')?..];
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = &after[after.find("-->")?..];
            continue;
        }
        let name = rest[1..].split(|c: char| c.is_whitespace() || matches!(c, '>' | '/')).next()?;
        if name.rsplit(':').next() == Some("svg") {
            let mut quote = None;
            let end = rest.char_indices().find(|&(_, c)| match quote {
                Some(q) => {
                    if c == q {
                        quote = None;
                    }
                    false
                }
                None if matches!(c, '"' | '\'') => {
                    quote = Some(c);
                    false
                }
                None => c == '>',
            })?;
            return Some(&rest[1 + name.len()..end.0]);
        }
        rest = &rest[1..];
    }
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    loop {
        let at = rest.find('=')?;
        let (key, after) = (rest[..at].trim(), rest[at + 1..].trim_start());
        let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let end = after[1..].find(quote)? + 1;
        if key.split_whitespace().last() == Some(name) {
            return Some(&after[1..end]);
        }
        rest = &after[end + 1..];
    }
}

fn length(v: &str) -> Option<f32> {
    let v = v.trim();
    let end = v.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '+' | '-'))).unwrap_or(v.len());
    let k = match v[end..].trim() {
        "" | "px" => 1.,
        "pt" => 96. / 72.,
        "pc" | "em" | "rem" => 16.,
        "mm" => 96. / 25.4,
        "cm" => 96. / 2.54,
        "in" => 96.,
        _ => return None,
    };
    v[..end].parse::<f32>().ok().map(|n| n * k).filter(|n| n.is_finite() && *n > 0.)
}

pub fn root(text: &str) -> Option<Root> {
    let tag = tag(text)?;
    let seen = attribute(tag, "viewBox").map(|v| {
        let n: Vec<f32> = v.split(|c: char| c == ',' || c.is_whitespace()).filter_map(|n| n.parse().ok()).collect();
        (n.len() == 4 && n[2] > 0. && n[3] > 0.).then(|| (n[2], n[3]))
    });
    let seen = seen.flatten();
    let own = attribute(tag, "width").and_then(length).zip(attribute(tag, "height").and_then(length));
    Some(Root { size: own.or(seen)?, boxed: seen.is_some() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(text: &str) -> Option<(f32, f32)> {
        root(text).map(|r| r.size)
    }

    #[test]
    fn a_logo_tells_its_shape() {
        let full = r#"<?xml version="1.0"?><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "x"><!-- <svg width="1" height="1"> -->
            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 128" data-x="a>b"><path d="M0 0"/></svg>"#;
        assert_eq!(root(full), Some(Root { size: (512., 128.), boxed: true }));
        assert_eq!(size("<svg width='20px' height = \"10\">"), Some((20., 10.)));
        assert_eq!(size("<svg width='1in' height='72pt'/>"), Some((96., 96.)));
        assert_eq!(size("<svg width='100%' height='100%' viewBox='0,0,30,40'>"), Some((30., 40.)));
        assert_eq!(size("<s:svg stroke-width='9' width='20' height='30'>"), Some((20., 30.)), "stroke-width is another attribute");
        assert!(!root("<svg width='20' height='30'>").unwrap().boxed);
    }

    #[test]
    fn a_damaged_drawing_is_refused() {
        for bad in
            ["", "<svg", "<svg>", "<html></html>", "<svg width='a' height='3'>", "<svg viewBox='0 0 0 5'>", "<!-- <svg", "<svg width=20>"]
        {
            assert_eq!(root(bad), None, "{bad}");
        }
    }
}
