use crate::*;

define_language! {
    pub enum PayloadLang {
        Num(i64),
        Call(Symbol, Vec<AppliedId>) = "call",
        Str(Symbol) = "str",
        Add(AppliedId, AppliedId) = "add",
        Nop() = "nop",
        Nullary() = "return_void",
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

fn call_of(p: &Pattern<PayloadLang>) -> (String, usize) {
    match p {
        Pattern::ENode(PayloadLang::Call(callee, _), children) => (callee.to_string(), children.len()),
        other => panic!("not a call: {other:?}"),
    }
}

#[test]
fn a_bare_callee_is_a_payload() {
    let p = parse("(call printf ?a)").unwrap();
    assert_eq!(call_of(&p), ("printf".to_string(), 1));
    assert_eq!(p.to_string(), "(call printf ?a)");
}

#[test]
fn a_callee_named_like_a_node_is_a_payload() {
    assert_eq!(call_of(&parse("(call add ?a)").unwrap()), ("add".to_string(), 1));
    assert_eq!(call_of(&parse(r#"(call "add" ?a)"#).unwrap()), ("add".to_string(), 1));
}

#[test]
fn a_callee_named_like_a_nullary_node_is_retried() {
    assert_eq!(call_of(&parse("(call return_void)").unwrap()), ("return_void".to_string(), 0));
    assert_eq!(call_of(&parse("(call return_void ?a)").unwrap()), ("return_void".to_string(), 1));
}

#[test]
fn an_unknown_bare_child_of_a_fixed_node_still_fails() {
    assert!(matches!(parse("(add ?a oops)"), Err(ParseError::FromSyntaxFailed(_))));
}

#[test]
fn a_nested_node_child_is_unchanged() {
    let p = parse("(call printf (add 1 2))").unwrap();
    assert!(matches!(&p, Pattern::ENode(PayloadLang::Call(_, _), c) if matches!(c[0], Pattern::ENode(PayloadLang::Add(..), _))));
}
