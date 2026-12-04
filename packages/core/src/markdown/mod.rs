//! Reads a form written in krypta's own markdown structure into the state the
//! New form page holds, or lists every problem in the file by line. A port of
//! `apps/web/lib/form-markdown.ts`, held to it by the recorded fixtures in
//! `tests/markdown/fixtures.json`.
//!
//! Pure on purpose: no network, no clock, no logging. Ids and the conversion
//! of a local close date to UTC come from the caller, and nothing about the
//! file, not a line of it, leaves this module except in the result. Strict on
//! purpose too: any problem means nothing is imported, and no value is
//! corrected on the creator's behalf, because a form that quietly differs
//! from the file is worse than one that refuses to load.
//!
//! Reading is two steps. The first decides the file's structure line by line
//! (settings block, title, description, questions, page breaks) and collects
//! key lines with their line numbers without judging them. The second turns
//! each question into a question, which is where key lines are interpreted.
//! A last step resolves `id` and `show-if` once every question exists, since a
//! condition names an earlier question and must be told apart from a typo.
//! The settings block is read in `settings.rs`, from key lines collected here
//! the same way a question's are.

mod conditions;
mod js;
mod quiz;
mod rating;
pub(crate) mod settings;

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::form_format::FORMAT;
use js::{dot_all, optional_spaced_rest, trim, trim_end};
use quiz::AnswerKeyEntry;

/// One family in the font catalogue the settings block is checked against.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct FontCatalogEntry {
    /// Fontsource id, also the path segment under /fonts/.
    pub id: String,
    pub family: String,
    pub category: String,
    /// Variant names as the picker shows them: "regular", "italic", "700", "700italic".
    pub variants: Vec<String>,
}

/// What the reader needs from its caller.
pub struct ParseContext<'a> {
    /// None: the catalogue could not be loaded.
    pub fonts: Option<&'a [FontCatalogEntry]>,
    /// A fresh question id, asked for once per question in file order.
    pub new_id: &'a mut dyn FnMut() -> String,
    /// A local `YYYY-MM-DDTHH:MM` in the creator's time zone as an RFC 3339
    /// UTC instant. None when the local date-time is invalid or skipped by
    /// the clock: the caller refuses anything that does not convert back to
    /// the same local string.
    pub local_to_utc: &'a dyn Fn(&str) -> Option<String>,
}

/// One problem: its line, its code and any params.
type Problem = (usize, &'static str, Option<Map<String, Value>>);

/// The problems found so far, in the order they were found.
#[derive(Default)]
pub(crate) struct Problems(Vec<Problem>);

impl Problems {
    /// Line is 1-based; 0 for the file as a whole. The code is a key under
    /// `formImport.problems`.
    pub(crate) fn report(&mut self, line: usize, code: &'static str) {
        debug_assert!(FORMAT.import_problem_codes.iter().any(|c| c == code));
        self.0.push((line, code, None));
    }

    pub(crate) fn report_with(
        &mut self,
        line: usize,
        code: &'static str,
        params: &[(&str, Value)],
    ) {
        debug_assert!(FORMAT.import_problem_codes.iter().any(|c| c == code));
        let params = params
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        self.0.push((line, code, Some(params)));
    }

    /// Sorted by line, keeping the order found within a line.
    fn into_json(mut self) -> Value {
        self.0.sort_by_key(|(line, _, _)| *line);
        let problems = self
            .0
            .into_iter()
            .map(|(line, code, params)| {
                let mut problem = json!({ "line": line, "code": code });
                if let Some(params) = params {
                    problem["params"] = Value::Object(params);
                }
                problem
            })
            .collect();
        json!({ "ok": false, "problems": Value::Array(problems) })
    }
}

/// A string param, as most problems carry the value as written.
pub(crate) fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

/// A `key: value` line, kept with its line number for the key readers.
#[derive(Clone)]
pub(crate) struct KeyLine {
    pub key: String,
    pub value: String,
    pub line: usize,
}

struct OptionLine {
    text: String,
    /// Written `- [ ] text` or `- [x] text` rather than `- text`.
    boxed: bool,
    checked: bool,
    line: usize,
}

struct QuestionDraft {
    line: usize,
    /// The heading's text, without the required marker.
    label: String,
    /// Further lines of the question, from `> ` lines.
    label_lines: Vec<String>,
    required: bool,
    /// The page break before this question, with the line it was written on.
    page_break: Option<PageBreak>,
    options: Vec<OptionLine>,
    keys: Vec<KeyLine>,
}

#[derive(Clone)]
struct PageBreak {
    line: usize,
    section_title: Option<String>,
}

struct FileStructure {
    /// Non-blank lines inside the settings block, not yet interpreted.
    settings: Vec<(String, usize)>,
    title: Option<String>,
    description: Option<String>,
    /// The description's first line, for a problem with it as a whole.
    description_line: usize,
    questions: Vec<QuestionDraft>,
}

enum LineShape {
    Blank,
    Rule,
    Heading {
        level: u8,
        text: String,
    },
    DeepHeading,
    HeadingSpace,
    Quote(String),
    Option {
        text: String,
        boxed: bool,
        checked: bool,
    },
    ListMarker,
    BadBox,
    Key {
        key: String,
        value: String,
    },
    Text,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Question {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_break_before: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow_other: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<conditions::Condition>,
}

pub(crate) struct BuiltQuestion {
    pub question: Question,
    /// The question's single keys by name; `answer` lines are not among them.
    pub keys: HashMap<String, KeyLine>,
    /// Present when the question carries any quiz line.
    entry: Option<AnswerKeyEntry>,
}

/// Reads a markdown form file. The result has the shape of
/// `FormMarkdownResult` in `apps/web/lib/form-markdown.ts`: `{ ok: true,
/// form }` or `{ ok: false, problems }`.
pub fn parse_form_markdown(source: &str, ctx: ParseContext) -> Value {
    // An image or a PDF picked by mistake decodes to NUL and replacement
    // characters. One problem says so, rather than one per line of noise.
    if source.contains('\u{0000}') || source.contains('\u{FFFD}') {
        return json!({ "ok": false, "problems": [{ "line": 0, "code": "notText" }] });
    }

    let mut problems = Problems::default();
    let lines = normalise_lines(source);
    let structure = match read_structure(&lines, &mut problems) {
        Ok(structure) => structure,
        Err(unclosed_settings_at) => {
            // Everything after the opening line was read as settings, so any
            // other problem would describe a file the creator did not write.
            return json!({
                "ok": false,
                "problems": [{ "line": unclosed_settings_at, "code": "unclosedSettings" }],
            });
        }
    };

    let mut setting_lines = Vec::new();
    for (text, line) in &structure.settings {
        match shape_of(text) {
            LineShape::Key { key, value } => setting_lines.push(KeyLine {
                key,
                value,
                line: *line,
            }),
            _ => problems.report(*line, "notASetting"),
        }
    }
    let (setting_keys, confirmation) = read_keys(&setting_lines, &setting_rules(), &mut problems);
    let file_settings = settings::read_settings(
        &setting_keys,
        &confirmation,
        ctx.fonts,
        ctx.local_to_utc,
        &mut problems,
    );

    if let Some(description) = &structure.description {
        let max = FORMAT.form_description_max_length;
        if js::length(description) > max {
            problems.report_with(
                structure.description_line,
                "descriptionTooLong",
                &[("max", json!(max))],
            );
        }
    }

    let mut built: Vec<BuiltQuestion> = structure
        .questions
        .iter()
        .map(|draft| {
            let id = (ctx.new_id)();
            build_question(draft, id, &mut problems)
        })
        .collect();
    conditions::resolve_conditions(&mut built, &mut problems);

    // Focus shows one question at a time and ignores pages, so a break would
    // import as a form that differs from the file.
    if file_settings.theme["layout"] == "focus" {
        for draft in &structure.questions {
            if let Some(page_break) = &draft.page_break {
                problems.report(page_break.line, "pagesInFocus");
            }
        }
    }

    // With no `quiz` line, quiz mode is on when any question carries a quiz
    // line. `quiz: no` keeps the key and leaves it off, as switching quiz mode
    // off in the builder does; `quiz: yes` starts an empty one.
    let entries: Map<String, Value> = built
        .iter()
        .filter_map(|b| {
            b.entry
                .as_ref()
                .map(|entry| (b.question.id.clone(), entry.to_json()))
        })
        .collect();
    let answer_key = if !entries.is_empty() || file_settings.quiz == Some(true) {
        json!({
            "enabled": file_settings.quiz.unwrap_or(true),
            "questions": entries,
        })
    } else {
        Value::Null
    };

    if !problems.0.is_empty() {
        return problems.into_json();
    }

    let questions: Vec<Value> = built
        .iter()
        .map(|b| serde_json::to_value(&b.question).expect("a question serialises"))
        .collect();
    let mut form = json!({
        "title": structure.title.unwrap_or_default(),
        "questions": questions,
        "theme": file_settings.theme,
        "settings": file_settings.settings,
        "answerKey": answer_key,
        "closesAt": file_settings.closes_at,
        "maxResponses": file_settings.max_responses.map(js::json_number),
    });
    for (field, value) in file_settings.switches {
        form[field] = value;
    }
    if let Some(description) = structure.description {
        form["description"] = Value::String(description);
    }
    json!({ "ok": true, "form": form })
}

/// Byte order mark dropped, CRLF read as LF, each line trimmed.
fn normalise_lines(source: &str) -> Vec<String> {
    let source = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    source
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(|line| trim(line).to_string())
        .collect()
}

/// Removes the backslash from an escaped structure character. Only those
/// characters, so a backslash in ordinary text (a Windows path) is kept.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(&next) = chars.peek()
            && matches!(next, '#' | '*' | '[' | '>' | '-')
        {
            out.push(next);
            chars.next();
            continue;
        }
        out.push(c);
    }
    out
}

/// What a trimmed line is, before knowing where it sits. A line starting with
/// a backslash is always text: that is what the escape is for.
fn shape_of(text: &str) -> LineShape {
    if text.is_empty() {
        return LineShape::Blank;
    }
    if text.starts_with('\\') {
        return LineShape::Text;
    }
    if text == "---" {
        return LineShape::Rule;
    }

    // `^(#+)(.*)$`
    let rest = text.trim_start_matches('#');
    let hashes = text.len() - rest.len();
    if hashes > 0 && dot_all(rest) {
        if !rest.is_empty() && !rest.starts_with(crate::encoding::is_js_whitespace) {
            return LineShape::HeadingSpace;
        }
        if hashes > 2 {
            return LineShape::DeepHeading;
        }
        return LineShape::Heading {
            level: if hashes == 1 { 1 } else { 2 },
            text: trim(rest).to_string(),
        };
    }

    if let Some(quote) = text.strip_prefix('>') {
        return LineShape::Quote(trim(quote).to_string());
    }

    // A dash, then any whitespace (a tab from an editor counts), then the text.
    if let Some(body) = text.strip_prefix('-').and_then(optional_spaced_rest) {
        if let Some(shape) = boxed_option(body) {
            return shape;
        }
        // An option starting with `[` is a box or nothing; `\[` makes it text.
        if body.starts_with('[') {
            return LineShape::BadBox;
        }
        return LineShape::Option {
            text: body.to_string(),
            boxed: false,
            checked: false,
        };
    }

    // Other markdown list habits (`* Yes`, `+ Yes`, `1. Yes`, `-Yes`), named
    // as such rather than reported as an unknown line.
    if is_list_marker(text) || text.starts_with('-') {
        return LineShape::ListMarker;
    }

    // A single word, then a colon and a space; the value is everything after
    // the first `: `, so `confirmation: Note: we reply` keeps its colon.
    let word = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .unwrap_or(text.len());
    if word > 0
        && let Some(value) = text[word..]
            .strip_prefix(':')
            .and_then(optional_spaced_rest)
    {
        return LineShape::Key {
            key: text[..word].to_lowercase(),
            value: value.to_string(),
        };
    }

    LineShape::Text
}

/// `^\[([ xX])\](?:\s+(.*))?$` on an option's body.
fn boxed_option(body: &str) -> Option<LineShape> {
    let inner = body.strip_prefix('[')?;
    let mark = inner
        .chars()
        .next()
        .filter(|c| matches!(c, ' ' | 'x' | 'X'))?;
    let text = inner[1..]
        .strip_prefix(']')
        .and_then(optional_spaced_rest)?;
    Some(LineShape::Option {
        text: text.to_string(),
        boxed: true,
        checked: mark != ' ',
    })
}

/// `^([*+]|\d+[.)])(\s|$)`
fn is_list_marker(text: &str) -> bool {
    let rest = if let Some(rest) = text.strip_prefix(['*', '+']) {
        rest
    } else {
        let digits = text.bytes().take_while(u8::is_ascii_digit).count();
        match text[digits..].strip_prefix(['.', ')']) {
            Some(rest) if digits > 0 => rest,
            _ => return false,
        }
    };
    rest.is_empty() || rest.starts_with(crate::encoding::is_js_whitespace)
}

#[derive(PartialEq)]
enum Place {
    Title,
    Description,
    Questions,
}

/// Decides the file's structure in one pass. Returns the opening line as the
/// error when a settings block opens and never closes, since nothing after it
/// can be read.
fn read_structure(lines: &[String], problems: &mut Problems) -> Result<FileStructure, usize> {
    let mut settings = Vec::new();
    let mut index = 0;

    if let Some(first) = lines.iter().position(|line| !line.is_empty())
        && lines[first] == "---"
    {
        let close = lines[first + 1..]
            .iter()
            .position(|line| line == "---")
            .map(|offset| first + 1 + offset)
            .ok_or(first + 1)?;
        for (i, line) in lines.iter().enumerate().take(close).skip(first + 1) {
            if !line.is_empty() {
                settings.push((line.clone(), i + 1));
            }
        }
        index = close + 1;
    }

    let mut title: Option<String> = None;
    let mut description: Vec<String> = Vec::new();
    let mut description_line = 0;
    let mut questions: Vec<QuestionDraft> = Vec::new();
    let mut current: Option<usize> = None;
    let mut pending_break: Option<PageBreak> = None;
    let mut place = Place::Title;
    let mut title_malformed = false;

    // The break waiting for the next question. One with no question before
    // it, or a second before the next question, is reported and dropped.
    let page_break = |line: usize,
                      section_title: Option<String>,
                      questions: &[QuestionDraft],
                      pending: &Option<PageBreak>,
                      problems: &mut Problems| {
        if questions.is_empty() || pending.is_some() {
            problems.report(line, "pageBreakOutOfPlace");
            return pending.clone();
        }
        Some(PageBreak {
            line,
            section_title: section_title.filter(|title| !title.is_empty()),
        })
    };

    for (index, text) in lines.iter().enumerate().skip(index) {
        let line = index + 1;
        let shape = shape_of(text);

        if place == Place::Title {
            match &shape {
                LineShape::Blank => continue,
                LineShape::Heading { level: 1, text } => {
                    let read = unescape(text);
                    if read.is_empty() {
                        problems.report(line, "emptyTitle");
                    }
                    title = Some(read);
                    place = Place::Description;
                    continue;
                }
                LineShape::HeadingSpace | LineShape::DeepHeading => {
                    // A title written with the wrong number of "#" signs or no
                    // space. Read on as if it were the title, so the one
                    // mistake is the one reported rather than a cascade of
                    // textBeforeTitle and noTitle.
                    let code = if matches!(shape, LineShape::HeadingSpace) {
                        "headingSpace"
                    } else {
                        "headingLevel"
                    };
                    problems.report(line, code);
                    title_malformed = true;
                    place = Place::Description;
                    continue;
                }
                LineShape::Heading { .. } => {
                    // A question with no title above it: noTitle is reported
                    // at the end.
                    place = Place::Questions;
                }
                _ => {
                    problems.report(line, "textBeforeTitle");
                    continue;
                }
            }
        }

        if place == Place::Description {
            match &shape {
                LineShape::Heading { .. } | LineShape::Rule => place = Place::Questions,
                LineShape::DeepHeading => {
                    problems.report(line, "headingLevel");
                    continue;
                }
                LineShape::HeadingSpace => {
                    problems.report(line, "headingSpace");
                    continue;
                }
                LineShape::Quote(_) => {
                    problems.report(line, "quoteOutOfPlace");
                    continue;
                }
                LineShape::Blank => {
                    description.push(String::new());
                    continue;
                }
                _ => {
                    if description_line == 0 {
                        description_line = line;
                    }
                    description.push(unescape(text));
                    continue;
                }
            }
        }

        match shape {
            LineShape::Blank => {}
            LineShape::Heading { level: 1, text } => {
                if text.is_empty() {
                    problems.report(line, "emptySectionTitle");
                }
                pending_break = page_break(
                    line,
                    Some(unescape(&text)),
                    &questions,
                    &pending_break,
                    problems,
                );
                current = None;
            }
            LineShape::Heading { text, .. } => {
                questions.push(start_question(line, &text, pending_break.take()));
                current = Some(questions.len() - 1);
            }
            LineShape::Rule => {
                pending_break = page_break(line, None, &questions, &pending_break, problems);
                current = None;
            }
            LineShape::Quote(quote) => match current.map(|i| &mut questions[i]) {
                None => problems.report(line, "noQuestion"),
                Some(q) if !q.options.is_empty() || !q.keys.is_empty() => {
                    problems.report(line, "quoteOutOfPlace")
                }
                Some(q) => q.label_lines.push(unescape(&quote)),
            },
            LineShape::Option {
                text,
                boxed,
                checked,
            } => match current.map(|i| &mut questions[i]) {
                None => problems.report(line, "noQuestion"),
                Some(q) => q.options.push(OptionLine {
                    text: unescape(&text),
                    boxed,
                    checked,
                    line,
                }),
            },
            LineShape::Key { key, value } => match current.map(|i| &mut questions[i]) {
                None => problems.report(line, "noQuestion"),
                Some(q) => q.keys.push(KeyLine { key, value, line }),
            },
            LineShape::ListMarker => problems.report(line, "listMarker"),
            LineShape::BadBox => problems.report(line, "badBox"),
            LineShape::DeepHeading => problems.report(line, "headingLevel"),
            LineShape::HeadingSpace => problems.report(line, "headingSpace"),
            LineShape::Text => problems.report(line, "unknownLine"),
        }
    }

    if let Some(pending) = &pending_break {
        problems.report(pending.line, "pageBreakOutOfPlace");
    }
    if title.is_none() && !title_malformed {
        problems.report(0, "noTitle");
    }
    if questions.is_empty() {
        problems.report(0, "noQuestions");
    }

    // Blank lines inside the description are kept; those around it are not.
    let start = description.iter().position(|line| !line.is_empty());
    let end = description.iter().rposition(|line| !line.is_empty());
    let description = match (start, end) {
        (Some(start), Some(end)) => Some(description[start..=end].join("\n")),
        _ => None,
    };
    Ok(FileStructure {
        settings,
        title,
        description,
        description_line,
        questions,
    })
}

fn start_question(line: usize, heading: &str, page_break: Option<PageBreak>) -> QuestionDraft {
    // A trailing ` *` marks the question required; `\*` is a literal star.
    let required = heading.strip_suffix('*').is_some_and(|before| {
        before.is_empty() || before.ends_with(crate::encoding::is_js_whitespace)
    });
    let label = if required {
        trim_end(&heading[..heading.len() - 1])
    } else {
        heading
    };
    QuestionDraft {
        line,
        label: unescape(label),
        label_lines: Vec::new(),
        required,
        page_break,
        options: Vec::new(),
        keys: Vec::new(),
    }
}

fn build_question(draft: &QuestionDraft, id: String, problems: &mut Problems) -> BuiltQuestion {
    if draft.label.is_empty() {
        problems.report(draft.line, "emptyLabel");
    }

    let options = &draft.options;
    for option in options {
        if option.text.is_empty() {
            problems.report(option.line, "emptyOption");
        }
    }
    let mixed = options
        .iter()
        .find(|option| option.boxed != options[0].boxed);
    if let Some(mixed) = mixed {
        problems.report(mixed.line, "mixedList");
    }

    let texts: Vec<String> = options.iter().map(|option| option.text.clone()).collect();
    if has_duplicate_options(&texts) {
        let mut seen = HashSet::new();
        for option in options {
            if !option.text.is_empty() && seen.contains(&option.text) {
                problems.report_with(
                    option.line,
                    "duplicateOption",
                    &[("value", text(&option.text))],
                );
            }
            seen.insert(&option.text);
        }
    }

    let (keys, answers) = read_keys(&draft.keys, &question_rules(), problems);
    let type_line = keys.get("type");
    let written = type_line.and_then(|line| type_from_name(&line.value));
    if let Some(type_line) = type_line
        && written.is_none()
    {
        problems.report_with(
            type_line.line,
            "unknownType",
            &[("value", text(&type_line.value))],
        );
    }
    let inferred = match options.first() {
        None => "short_text",
        Some(first) if first.boxed => "checkboxes",
        Some(_) => "multiple_choice",
    };
    let kind = written.clone().unwrap_or_else(|| inferred.to_string());

    let mut question = Question {
        id,
        kind: kind.clone(),
        label: std::iter::once(draft.label.clone())
            .chain(draft.label_lines.iter().cloned())
            .collect::<Vec<_>>()
            .join("\n"),
        options: (!options.is_empty()).then(|| texts.clone()),
        required: draft.required.then_some(true),
        page_break_before: draft.page_break.as_ref().map(|_| true),
        section_title: draft
            .page_break
            .as_ref()
            .and_then(|page_break| page_break.section_title.clone()),
        allow_other: None,
        rating: None,
        condition: None,
    };

    // A type the file names wrongly says nothing about which list or keys
    // belong under it, so judging them would only add noise.
    if type_line.is_some() && written.is_none() {
        return BuiltQuestion {
            question,
            keys,
            entry: None,
        };
    }

    if mixed.is_none() {
        check_list(&kind, options, type_line, problems);
    }

    if let Some(other) = keys.get("other") {
        if kind != "multiple_choice" && kind != "checkboxes" {
            problems.report_with(other.line, "keyNotAllowed", &[("key", text(&other.key))]);
        } else if settings::read_yes_no(other, problems) {
            question.allow_other = Some(true);
        }
    }

    if kind == "rating" {
        question.rating = Some(rating::read_rating(&keys, problems));
    } else {
        for key in &FORMAT.rating_keys {
            if let Some(line) = keys.get(key) {
                problems.report_with(line.line, "keyNotAllowed", &[("key", text(key))]);
            }
        }
    }

    let entry = quiz::read_quiz(
        &question,
        options_texts_checked(options),
        keys.get("points"),
        &answers,
        problems,
    );
    BuiltQuestion {
        question,
        keys,
        entry,
    }
}

/// Each option's text and whether its box is ticked, for the quiz reader.
fn options_texts_checked(options: &[OptionLine]) -> Vec<(&str, bool)> {
    options
        .iter()
        .map(|option| (option.text.as_str(), option.checked))
        .collect()
}

/// Whether two options share their text, for the builder to warn about. Blank
/// rows are options not typed yet rather than choices that collide.
fn has_duplicate_options(options: &[String]) -> bool {
    let typed: Vec<&String> = options.iter().filter(|option| !option.is_empty()).collect();
    typed.iter().collect::<HashSet<_>>().len() != typed.len()
}

/// Which keys a set of key lines takes, and which may be given repeatedly.
struct KeyRules<'a> {
    known: &'a [String],
    repeatable: &'a [String],
    unknown: &'static str,
}

/// The keys a question accepts, in the order the format guide lists them.
/// Anything else is `unknownKey`. Short text takes one `answer` line per
/// accepted answer.
fn question_rules() -> KeyRules<'static> {
    KeyRules {
        known: &FORMAT.question_keys,
        repeatable: &FORMAT.repeatable_question_keys,
        unknown: "unknownKey",
    }
}

fn setting_rules() -> KeyRules<'static> {
    KeyRules {
        known: &FORMAT.settings_keys,
        repeatable: &FORMAT.repeatable_settings,
        unknown: "unknownSetting",
    }
}

/// Spaces, hyphens and underscores are one separator; case does not count.
fn type_from_name(name: &str) -> Option<String> {
    let lower = name.to_lowercase();
    let normal = lower
        .split(|c: char| crate::encoding::is_js_whitespace(c) || c == '_' || c == '-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    FORMAT.question_type_names.get(&normal).cloned()
}

/// The known keys of a question or of the settings block by name, and the
/// repeatable ones (`answer`, `confirmation`) in order. A key given twice
/// (other than a repeatable one), or with nothing after its colon, is a
/// problem and the line is not read.
fn read_keys(
    lines: &[KeyLine],
    rules: &KeyRules,
    problems: &mut Problems,
) -> (HashMap<String, KeyLine>, Vec<KeyLine>) {
    let mut keys = HashMap::new();
    let mut repeated = Vec::new();
    for line in lines {
        let repeatable = rules.repeatable.contains(&line.key);
        if !rules.known.contains(&line.key) {
            problems.report_with(line.line, rules.unknown, &[("key", text(&line.key))]);
        } else if !repeatable && keys.contains_key(&line.key) {
            problems.report_with(line.line, "duplicateKey", &[("key", text(&line.key))]);
        } else if line.value.is_empty() {
            problems.report_with(line.line, "emptyValue", &[("key", text(&line.key))]);
        } else if repeatable {
            repeated.push(line.clone());
        } else {
            keys.insert(line.key.clone(), line.clone());
        }
    }
    (keys, repeated)
}

/// Whether the options written under a question fit its type.
fn check_list(
    kind: &str,
    options: &[OptionLine],
    type_line: Option<&KeyLine>,
    problems: &mut Problems,
) {
    let first = options.first();
    if kind == "multiple_choice" || kind == "dropdown" {
        if let Some(first) = first.filter(|first| first.boxed) {
            problems.report(first.line, "boxesNotAllowed");
        }
    } else if kind == "checkboxes" {
        if let Some(first) = first.filter(|first| !first.boxed) {
            problems.report(first.line, "boxesNeeded");
        }
    } else {
        if let Some(first) = first {
            problems.report(first.line, "optionsNotAllowed");
        }
        return;
    }
    // Only an explicit type can be a choice with no list: an inferred one
    // came from the list.
    if first.is_none()
        && let Some(type_line) = type_line
    {
        problems.report(type_line.line, "noOptions");
    }
}
