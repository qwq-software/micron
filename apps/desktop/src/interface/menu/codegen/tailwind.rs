use super::declarations;

// Preserve exact numeric values. Never round to the nearest theme spacing token.
fn utility(name: &str, value: &str) -> Option<String> {
    let class = match (name, value) {
        ("display", "flex") => "flex",
        ("display", "grid") => "grid",
        ("display", "none") => "hidden",
        ("position", "absolute") => "absolute",
        ("position", "relative") => "relative",
        ("flex-direction", "column") => "flex-col",
        ("flex-direction", "row") => "flex-row",
        ("flex-wrap", "wrap") => "flex-wrap",
        ("justify-content", "space-between") => "justify-between",
        ("justify-content", "center") => "justify-center",
        ("align-items", "center") => "items-center",
        ("align-items", "flex-start") => "items-start",
        ("align-items", "flex-end") => "items-end",
        ("overflow", "hidden") => "overflow-hidden",
        ("box-sizing", "border-box") => "box-border",
        ("width", "100%") => "w-full",
        ("height", "100%") => "h-full",
        ("font-weight", "700") => "font-bold",
        ("text-align", "center") => "text-center",
        _ => {
            let prefix = match name {
                "width" => "w",
                "height" => "h",
                "min-width" => "min-w",
                "min-height" => "min-h",
                "max-width" => "max-w",
                "max-height" => "max-h",
                "padding" => "p",
                "margin" => "m",
                "margin-left" => "ml",
                "margin-top" => "mt",
                "left" => "left",
                "top" => "top",
                "gap" => "gap",
                "row-gap" => "gap-y",
                "column-gap" => "gap-x",
                "border-radius" => "rounded",
                "font-size" => "text",
                "line-height" => "leading",
                "letter-spacing" => "tracking",
                "opacity" => "opacity",
                "background-color" | "background"
                    if value.starts_with('#')
                        || value.starts_with("rgb")
                        || value.starts_with("var(") =>
                {
                    "bg"
                }
                "color" => "text",
                _ => return None,
            };
            if value.is_empty()
                || !value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"#% .,()-_+".contains(&b))
                || value.contains('_')
                || value.contains("url(")
            {
                return None;
            }
            let hint = match name {
                "color" | "background" | "background-color" if value.starts_with("var(") => {
                    "color:"
                }
                "font-size" if value.starts_with("var(") => "length:",
                _ => "",
            };
            return Some(format!("{prefix}-[{hint}{}]", value.replace(' ', "_")));
        }
    };
    Some(class.into())
}

pub(super) fn render(css: &str) -> String {
    let mut classes = vec![];
    let mut fallback = String::new();
    for (name, value) in declarations(css) {
        if let Some(class) = utility(name, value) {
            classes.push(class);
        } else {
            fallback.push_str(&format!("{name}: {value}; "));
        }
    }
    let mut result = format!("class=\"{}\"", classes.join(" "));
    if !fallback.is_empty() {
        let escaped = fallback
            .trim()
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        result.push_str(&format!(" style=\"{escaped}\""));
    }
    result
}

#[test]
fn exact_spacing_and_escaped_fallback() {
    let out = render(
        "display: flex;\ngap: var(--space-md);\npadding: 3px 7px;\nfont-family: \"A&B\";\nwidth: 100%;",
    );
    assert!(out.contains("flex gap-[var(--space-md)] p-[3px_7px] w-full"));
    assert!(out.contains("&quot;A&amp;B&quot;"));
}
