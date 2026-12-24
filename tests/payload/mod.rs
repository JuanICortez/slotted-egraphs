use crate::*;

define_language! {
    pub enum PayloadLang {
        Num(i64),
        Call(Symbol, Vec<AppliedId>) = "call",
        Str(Symbol) = "str",
        Add(AppliedId, AppliedId) = "add",
        Nop() = "nop",
    }
}

fn parse(s: &str) -> Result<Pattern<PayloadLang>, ParseError> {
    Pattern::parse(s)
}

fn str_payload(s: &str) -> Symbol {
    match parse(&format!("(str {s})")).expect(s) {
        Pattern::ENode(PayloadLang::Str(sym), children) if children.is_empty() => sym,
        other => panic!("not a bare str node: {other:?}"),
    }
}

#[test]
fn a_quoted_child_is_a_string_payload() {
    let p = parse(r#"(str "a b")"#).unwrap();
    assert!(matches!(&p, Pattern::ENode(PayloadLang::Str(s), c) if *s == Symbol::from("a b") && c.is_empty()));
}

#[test]
fn escapes_decode() {
    assert_eq!(str_payload(r#""x\n\t\r\"\\\x41\x00""#), Symbol::from("x\n\t\r\"\\A\0"));
}

#[test]
fn a_quoted_token_is_never_a_node() {
    assert!(matches!(parse(r#"(add "nop" ?a)"#), Err(ParseError::FromSyntaxFailed(_))));
}

#[test]
fn bad_strings_are_errors() {
    for bad in [r#"(str "abc"#, r#"(str "\q")"#, r#"(str "\x4")"#, r#"(str "\xZZ")"#, r#"(nop)""#, r#"(str ab"c")"#] {
        assert!(matches!(parse(bad), Err(ParseError::BadString(_))), "{bad}");
    }
}
