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

fn str_expr(s: &str) -> RecExpr<PayloadLang> {
    RecExpr { node: PayloadLang::Str(Symbol::from(s)), children: vec![] }
}

fn payload_of(e: &RecExpr<PayloadLang>) -> String {
    match &e.node {
        PayloadLang::Str(s) => s.to_string(),
        other => panic!("not a str: {other:?}"),
    }
}

#[test]
fn plain_payloads_print_bare() {
    let text = "(call printf (str hello))";
    assert_eq!(RecExpr::<PayloadLang>::parse(text).unwrap().to_string(), text);
}

#[test]
fn payloads_that_need_it_print_quoted() {
    for text in [
        r#"(str "a b")"#, r#"(str "")"#, r#"(str "?x")"#, r#"(str "$x")"#, r#"(str ":= 1")"#,
        r#"(str "...")"#, r#"(str "(call")"#, r#"(str "a\"b")"#, r#"(str "a\\b")"#, r#"(str "a\nb")"#,
        r#"(str "a\x00b")"#,
    ] {
        assert_eq!(RecExpr::<PayloadLang>::parse(text).expect(text).to_string(), text);
    }
}

#[test]
fn a_string_that_looks_like_syntax_stays_a_string() {
    for (text, payload) in [(r#""?x""#, "?x"), (r#""(call""#, "(call"), (r#""...""#, "..."), (r#"":= 1""#, ":= 1")] {
        assert_eq!(str_payload(text), Symbol::from(payload));
    }
}

#[test]
fn payloads_round_trip() {
    let mut cases: Vec<String> = ["", "é", "a\0b", "\n", "\\", "\"", "?x", "...", ":= 1", "(call", "plain"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    cases.push("ab ".repeat(70));
    let alphabet: Vec<char> = "a ?$:=.()[]\"\\\n\t\0é".chars().collect();
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    for _ in 0..500 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let len = (state >> 60) as usize;
        let mut s = String::new();
        for _ in 0..len {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            s.push(alphabet[(state >> 33) as usize % alphabet.len()]);
        }
        cases.push(s);
    }
    for s in cases {
        let printed = str_expr(&s).to_string();
        let back = RecExpr::<PayloadLang>::parse(&printed).unwrap_or_else(|e| panic!("{s:?} printed {printed:?}: {e:?}"));
        assert_eq!(payload_of(&back), s, "printed as {printed}");
    }
}

#[test]
fn a_stray_child_is_never_silently_dropped() {
    for bad in ["(add ?a ?b oops)", r#"(add ?a ?b "oops")"#, "(nop extra)"] {
        let parsed = parse(bad);
        assert!(matches!(parsed, Err(ParseError::FromSyntaxFailed(_))), "{bad}: {parsed:?}");
    }
    assert!(parse("(call printf ?a)").is_ok());
}
