use keystone_blocks::{CodeInspection, CodeLanguage, Message, inspect_code};

fn problem(code: &str, language: CodeLanguage) -> Message {
    match inspect_code(code, language) {
        CodeInspection::Unrepresentable(message) => message,
        CodeInspection::Representable { .. } => panic!("{code:?} should not be shown as blocks"),
    }
}

fn shown(code: &str, language: CodeLanguage) -> bool {
    matches!(
        inspect_code(code, language),
        CodeInspection::Representable { .. }
    )
}

#[test]
fn text_can_hold_any_language() {
    assert!(shown("print \"ねこ\"", CodeLanguage::Keystone));
    assert!(shown("print(\"你好\");", CodeLanguage::Rhai));
    assert!(shown("print(\"ＡＢＣ　ねこ\");", CodeLanguage::Rhai));
}

#[test]
fn rhai_comments_can_hold_any_language() {
    assert!(shown(
        "// ねこを動かす\nmove(\"up\"); /* うえ */",
        CodeLanguage::Rhai
    ));
}

#[test]
fn keystone_names_a_character_outside_text_with_its_line() {
    let message = problem("print 1\nねこ = 1", CodeLanguage::Keystone);

    assert_eq!(message.key(), Some("vpl-non-ascii"));
    assert_eq!(
        message.to_string(),
        "Line 2: \"ね\" can only be used inside \"\" (text). Write code with half-width letters and symbols."
    );
}

#[test]
fn rhai_names_a_character_outside_text_with_its_line() {
    let message = problem("let x = 1;\nlet ねこ = 1;", CodeLanguage::Rhai);

    assert_eq!(message.key(), Some("vpl-non-ascii"));
    assert!(message.to_string().starts_with("Line 2: \"ね\""));
}

#[test]
fn a_full_width_space_is_called_by_name() {
    for language in [CodeLanguage::Keystone, CodeLanguage::Rhai] {
        let message = problem("move\u{3000}up", language);

        assert_eq!(message.key(), Some("vpl-non-ascii-space"), "{language:?}");
        assert!(
            message
                .to_string()
                .starts_with("Line 1: a full-width space"),
            "{language:?}"
        );
    }
}

#[test]
fn full_width_letters_and_curly_quotes_are_reported() {
    assert_eq!(
        problem("ｍｏｖｅ up", CodeLanguage::Keystone).key(),
        Some("vpl-non-ascii")
    );
    assert_eq!(
        problem("print(“a”);", CodeLanguage::Rhai).key(),
        Some("vpl-non-ascii")
    );
}
