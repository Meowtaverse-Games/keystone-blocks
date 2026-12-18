use std::fmt;

pub trait Texts {
    fn text(&self, key: &str, args: &[(&str, &str)]) -> Option<String>;
}

pub struct English;

impl Texts for English {
    fn text(&self, _: &str, _: &[(&str, &str)]) -> Option<String> {
        None
    }
}

pub const ENGLISH: &[(&str, &str)] = &[
    (
        "vpl-write-error",
        "⚠ Some blocks can't be turned into code, so your changes aren't saved yet. Fix the fields outlined in red.",
    ),
    (
        "vpl-not-allowed-warning",
        "⚠ This stone can't use: { $commands }. The program will fail to run until you remove the blocks outlined in red.",
    ),
    (
        "vpl-syntax-error",
        "⚠ This code has a syntax error, so it can't be shown as blocks.",
    ),
    (
        "vpl-syntax-error-hint",
        "Fix it in the text editor (or clear the code) to edit it with blocks.",
    ),
    ("vpl-section-variables-events", "Variables & Events"),
    ("vpl-section-nest", "Nest Blocks"),
    ("vpl-section-values", "Value Blocks (Expr)"),
    ("vpl-group-literals", "Literals"),
    ("vpl-group-variables", "Variables"),
    ("vpl-group-operators", "Operators"),
    ("vpl-group-functions", "Functions"),
    ("vpl-value-boolean", "Boolean"),
    ("vpl-value-number", "Number"),
    ("vpl-value-float", "Float"),
    ("vpl-value-text", "Text"),
    ("vpl-value-direction", "Direction"),
    ("vpl-value-variable", "Variable"),
    ("vpl-value-math", "Math"),
    ("vpl-value-compare", "Compare"),
    ("vpl-value-logic", "Logic"),
    ("vpl-block-else", "Else"),
    ("vpl-block-seconds", "sec"),
    ("vpl-block-times", "times"),
    ("vpl-drop-here", "Drag blocks here"),
    ("vpl-not-allowed", "This stone can't use: { $commands }"),
    ("vpl-problem-text-quote", "Text can't contain \"."),
    (
        "vpl-problem-text-quote-backslash",
        "Text can't contain \" or \\.",
    ),
    ("vpl-problem-value", "This value can't be written as code."),
    (
        "vpl-problem-name",
        "Use letters, digits and _ for names (not starting with a digit), and avoid reserved words such as if, move or forward.",
    ),
    (
        "vpl-problem-name-rhai",
        "Use letters, digits and _ for names (starting with a letter), and avoid Rhai keywords such as let, if or fn.",
    ),
    (
        "vpl-problem-mismatch",
        "The generated code doesn't match the blocks.",
    ),
    (
        "vpl-non-ascii",
        "Line { $line }: \"{ $character }\" can only be used inside \"\" (text). Write code with half-width letters and symbols.",
    ),
    (
        "vpl-non-ascii-space",
        "Line { $line }: a full-width space can only be used inside \"\" (text). Use a half-width space instead.",
    ),
    ("vpl-rhai-at-line", "Line { $line }: { $message }"),
    ("vpl-rhai-unclosed-comment", "Unclosed comment."),
    (
        "vpl-rhai-number-format",
        "This number format isn't supported in blocks.",
    ),
    ("vpl-rhai-invalid-number", "Invalid number."),
    (
        "vpl-rhai-number-too-large",
        "Number is too large (max 4294967295).",
    ),
    (
        "vpl-rhai-text-escape",
        "Escapes (\\) in text aren't supported in blocks.",
    ),
    ("vpl-rhai-text-newline", "Text must end on the same line."),
    ("vpl-rhai-text-unclosed", "Text is missing its closing \"."),
    (
        "vpl-rhai-character",
        "{ $character } isn't supported in blocks.",
    ),
    ("vpl-rhai-unexpected", "Unexpected { $found }."),
    (
        "vpl-rhai-expected",
        "Expected { $expected }, found { $found }.",
    ),
    (
        "vpl-rhai-expected-at-end",
        "Expected { $expected }, but the code ended.",
    ),
    ("vpl-rhai-a-statement", "a statement"),
    ("vpl-rhai-a-variable-name", "a variable name"),
    ("vpl-rhai-a-value", "a value"),
    (
        "vpl-rhai-let-again",
        "`let { $name }` declares `{ $name }` again; blocks can only show one variable per name.",
    ),
    (
        "vpl-rhai-for-hides",
        "`for { $name }` hides the variable `{ $name }`; use another name.",
    ),
    (
        "vpl-rhai-for-range",
        "Only `for i in 0..N` loops can be shown as blocks.",
    ),
    (
        "vpl-rhai-assigned-before-let",
        "`{ $name }` is assigned before `let { $name }`.",
    ),
    (
        "vpl-rhai-not-a-block",
        "`{ $name }` can't be shown as a block.",
    ),
    (
        "vpl-rhai-not-a-name",
        "`{ $name }` can't be a variable name.",
    ),
    ("vpl-rhai-one-value", "`{ $name }` takes one value."),
    ("vpl-rhai-no-values", "`{ $name }` takes no values."),
    (
        "vpl-rhai-not-available",
        "`{ $name }` isn't available in blocks.",
    ),
    (
        "vpl-rhai-chained-comparison",
        "Put parentheses around chained comparisons.",
    ),
    (
        "vpl-rhai-negative-number",
        "Negative numbers can't be shown as blocks.",
    ),
    (
        "vpl-rhai-wrong-value-count",
        "`{ $name }` got the wrong number of values.",
    ),
    (
        "vpl-rhai-loop-variable",
        "Blocks can't read the loop variable `{ $name }`; count with a variable of your own.",
    ),
    (
        "vpl-rhai-used-before-let",
        "`{ $name }` is used before `let { $name }`.",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message(Content);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Content {
    Key {
        key: &'static str,
        args: Vec<(&'static str, Arg)>,
    },
    Untranslated(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Arg {
    Text(String),
    Message(Message),
}

impl Message {
    pub(crate) fn new(key: &'static str) -> Self {
        Self(Content::Key {
            key,
            args: Vec::new(),
        })
    }

    pub(crate) fn untranslated(text: impl Into<String>) -> Self {
        Self(Content::Untranslated(text.into()))
    }

    pub(crate) fn with(self, name: &'static str, value: impl ToString) -> Self {
        self.with_arg(name, Arg::Text(value.to_string()))
    }

    pub(crate) fn with_message(self, name: &'static str, value: Message) -> Self {
        self.with_arg(name, Arg::Message(value))
    }

    fn with_arg(mut self, name: &'static str, value: Arg) -> Self {
        if let Content::Key { args, .. } = &mut self.0 {
            args.push((name, value));
        }
        self
    }

    pub fn key(&self) -> Option<&'static str> {
        match &self.0 {
            Content::Key { key, .. } => Some(key),
            Content::Untranslated(_) => None,
        }
    }

    pub fn show(&self, texts: &dyn Texts) -> String {
        match &self.0 {
            Content::Untranslated(text) => text.clone(),
            Content::Key { key, args } => {
                let args: Vec<(&str, String)> = args
                    .iter()
                    .map(|(name, value)| {
                        let value = match value {
                            Arg::Text(text) => text.clone(),
                            Arg::Message(message) => message.show(texts),
                        };
                        (*name, value)
                    })
                    .collect();
                let borrowed: Vec<(&str, &str)> = args
                    .iter()
                    .map(|(name, value)| (*name, value.as_str()))
                    .collect();
                texts
                    .text(key, &borrowed)
                    .unwrap_or_else(|| fill_english(key, &borrowed))
            }
        }
    }
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.show(&English))
    }
}

pub fn english(key: &str) -> &str {
    ENGLISH
        .iter()
        .find(|(known, _)| *known == key)
        .map_or(key, |(_, text)| text)
}

pub(crate) fn show(texts: &dyn Texts, key: &'static str) -> String {
    texts
        .text(key, &[])
        .unwrap_or_else(|| english(key).to_owned())
}

fn fill_english(key: &str, args: &[(&str, &str)]) -> String {
    args.iter()
        .fold(english(key).to_owned(), |text, (name, value)| {
            text.replace(&format!("{{ ${name} }}"), value)
        })
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use super::*;

    struct Marked(HashMap<&'static str, &'static str>);

    impl Texts for Marked {
        fn text(&self, key: &str, args: &[(&str, &str)]) -> Option<String> {
            let mut text = self.0.get(key)?.to_string();
            for (name, value) in args {
                text = text.replace(&format!("{{ ${name} }}"), value);
            }
            Some(text)
        }
    }

    #[test]
    fn english_fills_in_values() {
        let message = Message::new("vpl-rhai-at-line")
            .with("line", 3)
            .with_message(
                "message",
                Message::new("vpl-rhai-not-a-block").with("name", "fn"),
            );

        assert_eq!(
            message.to_string(),
            "Line 3: `fn` can't be shown as a block."
        );
    }

    #[test]
    fn a_translation_is_used_for_the_message_and_the_values_inside_it() {
        let texts = Marked(HashMap::from([
            ("vpl-rhai-at-line", "{ $line }行目: { $message }"),
            (
                "vpl-rhai-not-a-block",
                "`{ $name }` はブロックにできません。",
            ),
        ]));
        let message = Message::new("vpl-rhai-at-line")
            .with("line", 3)
            .with_message(
                "message",
                Message::new("vpl-rhai-not-a-block").with("name", "fn"),
            );

        assert_eq!(message.show(&texts), "3行目: `fn` はブロックにできません。");
    }

    #[test]
    fn a_missing_translation_falls_back_to_english() {
        let texts = Marked(HashMap::from([(
            "vpl-rhai-at-line",
            "{ $line }行目: { $message }",
        )]));
        let message = Message::new("vpl-rhai-at-line")
            .with("line", 1)
            .with_message("message", Message::new("vpl-rhai-a-value"));

        assert_eq!(message.show(&texts), "1行目: a value");
    }

    #[test]
    fn untranslated_text_is_shown_as_it_is() {
        let message = Message::untranslated("found 'p' expected 'e'");

        assert_eq!(message.key(), None);
        assert_eq!(message.show(&English), "found 'p' expected 'e'");
    }

    #[test]
    fn keys_are_unique_and_named_for_the_blocks() {
        let mut seen = HashSet::new();
        for (key, text) in ENGLISH {
            assert!(key.starts_with("vpl-"), "{key}");
            assert!(seen.insert(key), "{key} is listed twice");
            assert!(!text.is_empty(), "{key} has no text");
        }
    }

    #[test]
    fn every_key_in_the_code_has_english_text() {
        let sources = [
            include_str!("code.rs"),
            include_str!("lib.rs"),
            include_str!("renderer.rs"),
            include_str!("rhai.rs"),
            include_str!("sync.rs"),
        ];
        let known: HashSet<&str> = ENGLISH.iter().map(|(key, _)| *key).collect();
        let mut used = HashSet::new();
        for source in sources {
            for (start, _) in source.match_indices("\"vpl-") {
                let rest = &source[start + 1..];
                let key = &rest[..rest.find('"').expect("a key ends with a quote")];
                used.insert(key);
            }
        }

        for key in &used {
            assert!(known.contains(key), "{key} is used but has no English text");
        }
        for key in &known {
            assert!(
                used.contains(key),
                "{key} has English text but is never used"
            );
        }
    }
}
