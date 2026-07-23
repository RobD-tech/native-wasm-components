pub fn render_body(
    template: String,
    variables: Option<Vec<(String, String)>>,
) -> Result<String, String> {
    let Some(vars) = variables else {
        return Ok(template);
    };

    if vars.is_empty() {
        return Ok(template);
    }

    let parser = liquid::ParserBuilder::with_stdlib()
        .build()
        .map_err(|e| format!("Failed to build Liquid parser: {e}"))?;

    let tmpl = parser
        .parse(&template)
        .map_err(|e| format!("Failed to parse Liquid template: {e}"))?;

    let mut globals = liquid::Object::new();
    for (key, value) in vars {
        globals.insert(key.into(), liquid::model::Value::scalar(unwrap_json_scalar(value)));
    }

    tmpl.render(&globals)
        .map_err(|e| format!("Failed to render Liquid template: {e}"))
}

/// Template variable values coming from the platform are sometimes JSON-encoded
/// (e.g. a string property serialized as `"John"` instead of `John`) rather than
/// passed as plain strings. This mirrors what `extract_url` in lib.rs already
/// does for attachment values. If the raw value parses as a JSON string,
/// unwrap it so the literal quote characters don't end up in the rendered
/// email body. Any other shape (plain text, HTML, non-string JSON) is passed
/// through unchanged.
fn unwrap_json_scalar(value: String) -> String {
    match serde_json::from_str::<serde_json::Value>(&value) {
        Ok(serde_json::Value::String(s)) => s,
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::{render_body, unwrap_json_scalar};

    #[test]
    fn render_no_variables_returns_template_as_is() {
        let body = "<h1>Hello</h1>".to_string();
        assert_eq!(render_body(body.clone(), None).unwrap(), body);
        assert_eq!(render_body(body.clone(), Some(vec![])).unwrap(), body);
    }

    #[test]
    fn render_substitutes_variables() {
        let body = "Hello {{ name }}!".to_string();
        let vars = vec![("name".to_string(), "World".to_string())];
        assert_eq!(render_body(body, Some(vars)).unwrap(), "Hello World!");
    }

    #[test]
    fn render_unwraps_json_encoded_string_variable() {
        // Reproduces the reported bug: a dynamic value arriving JSON-encoded
        // (quote characters included) should render without the quotes.
        let body = "Hello {{ name }}!".to_string();
        let vars = vec![("name".to_string(), "\"World\"".to_string())];
        assert_eq!(render_body(body, Some(vars)).unwrap(), "Hello World!");
    }

    #[test]
    fn render_leaves_plain_html_value_untouched() {
        let body = "{{ content }}".to_string();
        let vars = vec![("content".to_string(), "<b>bold</b>".to_string())];
        assert_eq!(render_body(body, Some(vars)).unwrap(), "<b>bold</b>");
    }

    #[test]
    fn unwrap_json_scalar_unwraps_json_string() {
        assert_eq!(unwrap_json_scalar("\"John\"".to_string()), "John");
    }

    #[test]
    fn unwrap_json_scalar_passes_through_non_string_json() {
        assert_eq!(unwrap_json_scalar("42".to_string()), "42");
        assert_eq!(unwrap_json_scalar("true".to_string()), "true");
    }

    #[test]
    fn unwrap_json_scalar_passes_through_plain_text() {
        assert_eq!(unwrap_json_scalar("World".to_string()), "World");
        assert_eq!(
            unwrap_json_scalar("<b>bold</b>".to_string()),
            "<b>bold</b>"
        );
    }
}
