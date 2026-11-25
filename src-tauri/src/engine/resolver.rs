use crate::models::{
    AppSettings, BodyType, FormFieldSpec, FormFieldType, PreviewResult, Snippet,
};
use crate::platform::ActiveAppContext;
use boa_engine::{Context, Source};
use chrono::{Duration as ChronoDuration, Local};
use pulldown_cmark::{html, Options, Parser};
use std::collections::{HashMap, HashSet};
use std::process::{Command, Stdio};
use std::time::Duration;
use uuid::Uuid;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const MAX_NESTED_DEPTH: usize = 8;

#[derive(Debug, Clone)]
pub struct ResolveContext<'a> {
    pub app: &'a ActiveAppContext,
    pub clipboard_history: &'a [String],
    pub regex_captures: &'a HashMap<String, String>,
    pub form_values: &'a HashMap<String, String>,
    pub trigger_lookup: &'a HashMap<String, Snippet>,
    pub settings: &'a AppSettings,
    pub dry_run: bool,
}

#[derive(Debug, Clone)]
pub struct ResolvedOutput {
    pub plain_text: String,
    pub html_fragment: Option<String>,
    pub image_path: Option<String>,
    pub cursor_offset: Option<usize>,
    pub cursor_rewind: usize,
    pub warnings: Vec<String>,
}

pub fn extract_form_fields(template: &str) -> Vec<FormFieldSpec> {
    let mut fields = Vec::new();
    let mut seen = HashSet::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{form:") {
        let after = &rest[start + "{{form:".len()..];
        let Some(end) = after.find("}}") else {
            break;
        };
        let raw = &after[..end];
        rest = &after[end + 2..];

        let mut parts = raw.split('|');
        let name = parts.next().unwrap_or("").trim().to_string();
        if name.is_empty() || !seen.insert(name.clone()) {
            continue;
        }

        let mut label = name.clone();
        let mut field_type = FormFieldType::Text;
        let mut default_value = String::new();
        let mut options = Vec::new();
        let mut required = false;

        for kv in parts {
            let Some((k, v)) = kv.split_once('=') else {
                continue;
            };
            let key = k.trim().to_lowercase();
            let val = v.trim();
            match key.as_str() {
                "label" => label = val.to_string(),
                "type" => {
                    field_type = match val.to_lowercase().as_str() {
                        "multiline" | "textarea" => FormFieldType::Multiline,
                        "select" | "choice" | "dropdown" => FormFieldType::Select,
                        "checkbox" | "bool" => FormFieldType::Checkbox,
                        "date" => FormFieldType::Date,
                        "number" => FormFieldType::Number,
                        _ => FormFieldType::Text,
                    }
                }
                "default" => default_value = val.to_string(),
                "options" => {
                    options = val
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
                "required" => required = val.eq_ignore_ascii_case("true") || val == "1",
                _ => {}
            }
        }

        if field_type == FormFieldType::Select && default_value.is_empty() {
            if let Some(first) = options.first() {
                default_value = first.clone();
            }
        }
        if field_type == FormFieldType::Checkbox && default_value.is_empty() {
            default_value = "false".to_string();
        }

        fields.push(FormFieldSpec {
            name,
            label,
            field_type,
            default_value,
            options,
            required,
        });
    }
    fields
}

pub fn resolve_snippet(
    snippet: &Snippet,
    ctx: &ResolveContext<'_>,
) -> Result<ResolvedOutput, String> {
    let mut warnings = Vec::new();
    let mut visited = HashSet::new();
    visited.insert(snippet.id.clone());

    if snippet.body_type == BodyType::Image {
        return Ok(ResolvedOutput {
            plain_text: snippet.body.trim().to_string(),
            html_fragment: None,
            image_path: Some(snippet.body.trim().to_string()),
            cursor_offset: None,
            cursor_rewind: 0,
            warnings,
        });
    }

    let expanded = expand_tokens(
        &snippet.body,
        snippet.allow_shell,
        snippet.allow_http,
        ctx,
        0,
        &mut visited,
        &mut warnings,
    )?;

    let (clean_text, cursor_offset, cursor_rewind) = extract_cursor_marker(&expanded);
    let (plain_text, html_fragment) = match snippet.body_type {
        BodyType::Markdown => {
            let html_out = markdown_to_html(&clean_text);
            (clean_text, Some(html_out))
        }
        BodyType::Html => {
            let plain_fallback = strip_html_tags(&clean_text);
            (plain_fallback, Some(clean_text))
        }
        BodyType::Plain | BodyType::Image => (clean_text, None),
    };

    Ok(ResolvedOutput {
        plain_text,
        html_fragment,
        image_path: None,
        cursor_offset,
        cursor_rewind,
        warnings,
    })
}

pub fn preview_snippet(
    snippet: &Snippet,
    ctx: &ResolveContext<'_>,
) -> Result<PreviewResult, String> {
    let form_fields = extract_form_fields(&snippet.body);
    let out = resolve_snippet(snippet, ctx)?;
    Ok(PreviewResult {
        rendered_plain: out.plain_text,
        rendered_html: out.html_fragment,
        cursor_offset: out.cursor_offset,
        form_fields,
        warnings: out.warnings,
    })
}

pub fn extract_cursor_marker(text: &str) -> (String, Option<usize>, usize) {
    if let Some(byte_idx) = text.find("$|$") {
        let before = &text[..byte_idx];
        let after = &text[byte_idx + 3..];
        let offset_chars = before.chars().count();
        let rewind_chars = after.chars().count();
        let mut combined = String::with_capacity(text.len() - 3);
        combined.push_str(before);
        combined.push_str(after);
        (combined, Some(offset_chars), rewind_chars)
    } else {
        (text.to_string(), None, 0)
    }
}

pub fn markdown_to_html(md: &str) -> String {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);
    let parser = Parser::new_ext(md, opts);
    let mut html_buf = String::new();
    html::push_html(&mut html_buf, parser);
    html_buf
}

fn strip_html_tags(html_str: &str) -> String {
    let mut out = String::with_capacity(html_str.len());
    let mut in_tag = false;
    for ch in html_str.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn expand_tokens(
    input: &str,
    allow_shell: bool,
    allow_http: bool,
    ctx: &ResolveContext<'_>,
    depth: usize,
    visited: &mut HashSet<String>,
    warnings: &mut Vec<String>,
) -> Result<String, String> {
    if depth > MAX_NESTED_DEPTH {
        return Err("Maximum nested snippet recursion depth exceeded".into());
    }

    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        let Some(end) = after_open.find("}}") else {
            out.push_str(&rest[start..]);
            return Ok(out);
        };
        let token = after_open[..end].trim();
        rest = &after_open[end + 2..];

        let value = eval_token(
            token,
            allow_shell,
            allow_http,
            ctx,
            depth,
            visited,
            warnings,
        )?;
        out.push_str(&value);
    }

    out.push_str(rest);
    Ok(out)
}

fn eval_token(
    token: &str,
    allow_shell: bool,
    allow_http: bool,
    ctx: &ResolveContext<'_>,
    depth: usize,
    visited: &mut HashSet<String>,
    warnings: &mut Vec<String>,
) -> Result<String, String> {
    // Forms contain `|` as field metadata separators; handle before pipe transforms
    if let Some(form_body) = token.strip_prefix("form:") {
        let name = form_body.split('|').next().unwrap_or("").trim();
        if let Some(val) = ctx.form_values.get(name) {
            return Ok(val.clone());
        }
        let specs = extract_form_fields(&format!("{{{{form:{form_body}}}}}"));
        if let Some(spec) = specs.first() {
            return Ok(spec.default_value.clone());
        }
        return Ok(String::new());
    }
    if let Some(name) = token.strip_prefix("form.") {
        return Ok(ctx.form_values.get(name.trim()).cloned().unwrap_or_default());
    }

    // JS and shell may contain `|` / `||` operators directly; evaluate directly unless simple pipe
    if let Some(js_expr) = token.strip_prefix("js:") {
        return eval_js(js_expr.trim(), ctx);
    }
    if let Some(shell_cmd) = token.strip_prefix("shell:") {
        return eval_shell(shell_cmd.trim(), allow_shell, ctx, warnings);
    }

    let mut segments = token.split('|').map(|s| s.trim());
    let base_expr = segments.next().unwrap_or("");
    let pipes: Vec<&str> = segments.collect();

    // Special case: `{{http:GET <url> | json:<path>}}`
    if let Some(http_spec) = base_expr.strip_prefix("http:") {
        let mut val = eval_http(http_spec.trim(), allow_http, ctx, warnings)?;
        for pipe in pipes {
            if let Some(path) = pipe.strip_prefix("json:") {
                val = extract_json_dot_path(&val, path.trim()).unwrap_or_default();
            } else {
                val = apply_pipe_transform(&val, pipe);
            }
        }
        return Ok(val);
    }

    let mut val = eval_base_expr(base_expr, ctx, depth, visited, warnings)?;
    for pipe in pipes {
        val = apply_pipe_transform(&val, pipe);
    }
    Ok(val)
}

fn eval_base_expr(
    expr: &str,
    ctx: &ResolveContext<'_>,
    depth: usize,
    visited: &mut HashSet<String>,
    warnings: &mut Vec<String>,
) -> Result<String, String> {
    if expr == "clipboard" {
        return Ok(ctx.clipboard_history.first().cloned().unwrap_or_default());
    }
    if let Some(idx_str) = expr.strip_prefix("clipboard.") {
        if let Ok(idx) = idx_str.parse::<usize>() {
            return Ok(ctx.clipboard_history.get(idx).cloned().unwrap_or_default());
        }
    }
    if expr == "uuid" {
        return Ok(Uuid::new_v4().to_string());
    }
    if expr == "app.name" {
        return Ok(ctx.app.exe_name.clone());
    }
    if expr == "app.title" {
        return Ok(ctx.app.window_title.clone());
    }
    if let Some(group) = expr.strip_prefix("regex.") {
        return Ok(ctx.regex_captures.get(group).cloned().unwrap_or_default());
    }
    if let Some(var_name) = expr.strip_prefix("env:") {
        return Ok(std::env::var(var_name.trim()).unwrap_or_default());
    }
    if expr == "date" {
        return Ok(Local::now().format("%Y-%m-%d").to_string());
    }
    if expr == "time" {
        return Ok(Local::now().format("%H:%M").to_string());
    }
    if let Some(spec) = expr.strip_prefix("date:") {
        return Ok(eval_date_spec(spec));
    }
    if let Some(spec) = expr.strip_prefix("time:") {
        return Ok(Local::now().format(spec).to_string());
    }
    if let Some(choices_raw) = expr.strip_prefix("random:") {
        let choices: Vec<&str> = choices_raw
            .split([',', ';'])
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        if choices.is_empty() {
            return Ok(String::new());
        }
        let idx = (Uuid::new_v4().as_u128() as usize) % choices.len();
        return Ok(choices[idx].to_string());
    }
    if let Some(target_trig) = expr.strip_prefix("snippet:") {
        let trig = target_trig.trim();
        let Some(target) = ctx.trigger_lookup.get(trig) else {
            warnings.push(format!("Nested snippet `{trig}` not found."));
            return Ok(String::new());
        };
        if !visited.insert(target.id.clone()) {
            return Err(format!("Circular nested snippet reference on `{trig}`"));
        }
        let res = expand_tokens(
            &target.body,
            target.allow_shell,
            target.allow_http,
            ctx,
            depth + 1,
            visited,
            warnings,
        );
        visited.remove(&target.id);
        return res;
    }

    // Fallback to regex capture or form value shorthand if present
    if let Some(v) = ctx.regex_captures.get(expr) {
        return Ok(v.clone());
    }
    if let Some(v) = ctx.form_values.get(expr) {
        return Ok(v.clone());
    }

    Ok(format!("{{{{{expr}}}}}"))
}

fn eval_date_spec(spec: &str) -> String {
    let mut now = Local::now();
    let fmt = if let Some((offset_str, format_part)) = spec.split_once(':') {
        if let Some(delta) = parse_relative_offset(offset_str.trim()) {
            now += delta;
        }
        format_part
    } else {
        spec
    };
    now.format(fmt).to_string()
}

fn parse_relative_offset(s: &str) -> Option<ChronoDuration> {
    if s.len() < 2 {
        return None;
    }
    let unit = s.chars().last()?;
    let num: i64 = s[..s.len() - unit.len_utf8()].parse().ok()?;
    match unit {
        'd' => Some(ChronoDuration::days(num)),
        'w' => Some(ChronoDuration::weeks(num)),
        'h' => Some(ChronoDuration::hours(num)),
        'm' => Some(ChronoDuration::minutes(num)),
        's' => Some(ChronoDuration::seconds(num)),
        _ => None,
    }
}

pub fn apply_pipe_transform(val: &str, pipe: &str) -> String {
    if let Some(fallback) = pipe.strip_prefix("default:") {
        if val.trim().is_empty() {
            return fallback.trim().to_string();
        }
        return val.to_string();
    }
    match pipe {
        "upper" => val.to_uppercase(),
        "lower" => val.to_lowercase(),
        "trim" => val.trim().to_string(),
        "title" => val
            .split_whitespace()
            .map(|word| {
                let mut cs = word.chars();
                match cs.next() {
                    Some(c) => c.to_uppercase().collect::<String>() + &cs.as_str().to_lowercase(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
        "slug" => {
            let mut out = String::new();
            let mut prev_dash = false;
            for ch in val.to_lowercase().chars() {
                if ch.is_alphanumeric() {
                    out.push(ch);
                    prev_dash = false;
                } else if !prev_dash && !out.is_empty() {
                    out.push('-');
                    prev_dash = true;
                }
            }
            out.trim_end_matches('-').to_string()
        }
        "urlencode" => {
            let mut out = String::new();
            for b in val.as_bytes() {
                if b.is_ascii_alphanumeric() || matches!(*b, b'-' | b'_' | b'.' | b'~') {
                    out.push(*b as char);
                } else {
                    out.push_str(&format!("%{:02X}", b));
                }
            }
            out
        }
        "lines" => val.lines().count().to_string(),
        _ => val.to_string(),
    }
}

fn eval_js(expr: &str, ctx: &ResolveContext<'_>) -> Result<String, String> {
    let mut boa = Context::default();
    boa.runtime_limits_mut().set_loop_iteration_limit(20_000);
    boa.runtime_limits_mut().set_recursion_limit(64);

    let clip = ctx.clipboard_history.first().cloned().unwrap_or_default();
    let app_json = serde_json::json!({
        "name": ctx.app.exe_name,
        "title": ctx.app.window_title,
    });
    let date_iso = Local::now().format("%Y-%m-%d").to_string();

    let script = format!(
        "const clipboard = {clip};\nconst regex = {regex};\nconst vars = {vars};\nconst app = {app};\nconst date = {date};\nString({expr})",
        clip = serde_json::to_string(&clip).unwrap_or_else(|_| "\"\"".into()),
        regex = serde_json::to_string(ctx.regex_captures).unwrap_or_else(|_| "{}".into()),
        vars = serde_json::to_string(ctx.form_values).unwrap_or_else(|_| "{}".into()),
        app = app_json,
        date = serde_json::to_string(&date_iso).unwrap_or_else(|_| "\"\"".into()),
        expr = expr
    );

    let result = boa
        .eval(Source::from_bytes(script.as_bytes()))
        .map_err(|e| format!("JS evaluation error: {e}"))?;
    let js_str = result
        .to_string(&mut boa)
        .map_err(|e| format!("JS toString error: {e}"))?;
    Ok(js_str.to_std_string_escaped())
}

fn eval_shell(
    cmd: &str,
    snippet_allowed: bool,
    ctx: &ResolveContext<'_>,
    warnings: &mut Vec<String>,
) -> Result<String, String> {
    if !ctx.settings.allow_shell || !snippet_allowed {
        warnings.push("Shell command blocked: enable 'Allow Shell' in Settings and on this snippet.".into());
        return Ok("[shell blocked by policy]".into());
    }
    if ctx.dry_run {
        return Ok(format!("[shell preview: {cmd}]"));
    }

    let mut proc_cmd = Command::new("powershell.exe");
    proc_cmd
        .args(["-NoProfile", "-NonInteractive", "-Command", cmd])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        proc_cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = proc_cmd
        .spawn()
        .map_err(|e| format!("Failed to spawn PowerShell: {e}"))?;

    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(_status) = child
            .try_wait()
            .map_err(|e| format!("Shell wait error: {e}"))?
        {
            let output = child
                .wait_with_output()
                .map_err(|e| format!("Shell output error: {e}"))?;
            return Ok(String::from_utf8_lossy(&output.stdout).trim_end().to_string());
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            return Err("Shell command timed out after 3s".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn eval_http(
    spec: &str,
    snippet_allowed: bool,
    ctx: &ResolveContext<'_>,
    warnings: &mut Vec<String>,
) -> Result<String, String> {
    if !ctx.settings.allow_http || !snippet_allowed {
        warnings.push("HTTP request blocked: enable 'Allow HTTP' in Settings and on this snippet.".into());
        return Ok("[http blocked by policy]".into());
    }
    if ctx.dry_run {
        return Ok(format!("[http preview: {spec}]"));
    }

    let url = spec
        .strip_prefix("GET ")
        .or_else(|| spec.strip_prefix("get "))
        .unwrap_or(spec)
        .trim();

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(4))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(url)
        .send()
        .map_err(|e| format!("HTTP request failed: {e}"))?;
    let body = resp
        .text()
        .map_err(|e| format!("HTTP body error: {e}"))?;
    Ok(body)
}

fn extract_json_dot_path(raw_json: &str, path: &str) -> Option<String> {
    let mut cur: serde_json::Value = serde_json::from_str(raw_json).ok()?;
    for seg in path.split('.') {
        if let Ok(idx) = seg.parse::<usize>() {
            cur = cur.get(idx)?.clone();
        } else {
            cur = cur.get(seg)?.clone();
        }
    }
    match cur {
        serde_json::Value::String(s) => Some(s),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Null => Some(String::new()),
        other => Some(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_snippet(body: &str, body_type: BodyType) -> Snippet {
        Snippet {
            id: "s1".into(),
            folder_id: None,
            label: "Test".into(),
            triggers: vec![";t".into()],
            trigger_mode: crate::models::TriggerMode::Instant,
            body: body.into(),
            body_type,
            propagate_case: false,
            enabled: true,
            allow_shell: false,
            allow_http: false,
            app_profile_id: None,
            notes: "".into(),
            tags: vec![],
            usage_count: 0,
            created_at: "".into(),
            updated_at: "".into(),
        }
    }

    #[test]
    fn resolves_pipes_js_cursor_and_markdown() {
        let app = ActiveAppContext {
            hwnd: 1,
            exe_name: "code.exe".into(),
            window_title: "Verbum".into(),
            class_name: "".into(),
        };
        let settings = AppSettings::default();
        let clip = vec!["  Hello World  ".to_string()];
        let mut regex_caps = HashMap::new();
        regex_caps.insert("a".into(), "19".into());
        regex_caps.insert("b".into(), "23".into());
        let forms = HashMap::new();
        let lookup = HashMap::new();

        let ctx = ResolveContext {
            app: &app,
            clipboard_history: &clip,
            regex_captures: &regex_caps,
            form_values: &forms,
            trigger_lookup: &lookup,
            settings: &settings,
            dry_run: true,
        };

        let s = base_snippet(
            "{{clipboard | trim | slug}}={{js:Number(regex.a)+Number(regex.b)}} [$|$]",
            BodyType::Plain,
        );
        let out = resolve_snippet(&s, &ctx).expect("resolve");
        assert_eq!(out.plain_text, "hello-world=42 []");
        assert_eq!(out.cursor_offset, Some("hello-world=42 [".chars().count()));
        assert_eq!(out.cursor_rewind, 1);

        let md = base_snippet("**Bold** `$|$`", BodyType::Markdown);
        let md_out = resolve_snippet(&md, &ctx).expect("md");
        assert!(md_out.html_fragment.unwrap().contains("<strong>Bold</strong>"));
    }

    #[test]
    fn blocks_js_infinite_loop_and_detects_nested_cycle() {
        let app = ActiveAppContext::default();
        let settings = AppSettings::default();
        let empty_vec = vec![];
        let empty_map = HashMap::new();

        let mut lookup = HashMap::new();
        let mut s_a = base_snippet("{{snippet:;b}}", BodyType::Plain);
        s_a.id = "a".into();
        s_a.triggers = vec![";a".into()];
        let mut s_b = base_snippet("{{snippet:;a}}", BodyType::Plain);
        s_b.id = "b".into();
        s_b.triggers = vec![";b".into()];
        lookup.insert(";a".into(), s_a.clone());
        lookup.insert(";b".into(), s_b);

        let ctx = ResolveContext {
            app: &app,
            clipboard_history: &empty_vec,
            regex_captures: &empty_map,
            form_values: &empty_map,
            trigger_lookup: &lookup,
            settings: &settings,
            dry_run: true,
        };

        assert!(resolve_snippet(&s_a, &ctx).is_err());

        let js_loop = base_snippet("{{js:(() => { while(true){} })()}}", BodyType::Plain);
        assert!(resolve_snippet(&js_loop, &ctx).is_err());
    }

    #[test]
    fn extracts_form_fields() {
        let tpl = "Hi {{form:name|type=text|label=Name|required=true}}, {{form:tone|type=select|options=Warm,Direct|default=Direct}}";
        let fields = extract_form_fields(tpl);
        assert_eq!(fields.len(), 2);
        assert_eq!(fields[0].name, "name");
        assert!(fields[0].required);
        assert_eq!(fields[1].field_type, FormFieldType::Select);
        assert_eq!(fields[1].options, vec!["Warm", "Direct"]);
    }
}
