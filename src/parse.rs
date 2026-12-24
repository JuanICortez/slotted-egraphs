use crate::*;

#[derive(Debug)]
pub enum ParseError {
    TokenState(String),
    ParseState(Vec<Token>),
    RemainingRest(Vec<Token>),
    FromSyntaxFailed(Vec<SyntaxElem>),
    ExpectedColonEquals(Vec<Token>),
    ExpectedRBracket(Vec<Token>),
    UnexpectedEnd,
    TooDeep,
    EllipsisNotInOrder(String),
    BadString(String),
}

#[derive(Debug, Clone)]
pub enum Token {
    Slot(Slot),    // $42
    Ident(String), // map, 15
    PVar(String),  // ?x
    Quoted(String), // "a b"
    ColonEquals,   // :=
    LParen,        // (
    RParen,        // )
    LBracket,      // [
    RBracket,      // ]
}

fn ident_char(c: char) -> bool {
    if c.is_whitespace() {
        return false;
    }
    if "()[]".contains(c) {
        return false;
    }
    true
}

fn crop_ident(s: &str) -> Result<(/*ident*/ &str, /*rest*/ &str), ParseError> {
    let out = if let Some((i, _)) = s.char_indices().find(|(_, x)| !ident_char(*x)) {
        (&s[..i], &s[i..])
    } else {
        (s, "")
    };

    if out.0.is_empty() {
        return Err(ParseError::TokenState(s.to_string()));
    }
    if out.0.contains('"') {
        return Err(ParseError::BadString(format!("a quote inside the token `{}`", out.0)));
    }

    Ok(out)
}

/// Reads a string body (the text after its opening quote) up to the closing quote, decoding the escapes.
fn crop_string(s: &str) -> Result<(String, &str), ParseError> {
    let bad = |what: &str| ParseError::BadString(what.to_string());
    let mut out = String::new();
    let mut chars = s.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Ok((out, &s[i + 1..])),
            '\\' => match chars.next().map(|(_, e)| e) {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('x') => {
                    let hex: String = chars.by_ref().take(2).map(|(_, h)| h).collect();
                    let byte = (hex.len() == 2)
                        .then(|| u8::from_str_radix(&hex, 16).ok())
                        .flatten()
                        .ok_or_else(|| bad("`\\x` needs two hex digits"))?;
                    out.push(byte as char);
                }
                _ => return Err(bad("unknown escape")),
            },
            c => out.push(c),
        }
    }
    Err(bad("unterminated string"))
}

fn tokenize(mut s: &str) -> Result<Vec<Token>, ParseError> {
    let mut tokens = Vec::new();

    loop {
        s = s.trim_start();
        if s.is_empty() {
            break;
        }

        if s.starts_with('(') {
            tokens.push(Token::LParen);
            s = &s[1..];
        } else if s.starts_with(')') {
            tokens.push(Token::RParen);
            s = &s[1..];
        } else if s.starts_with('[') {
            tokens.push(Token::LBracket);
            s = &s[1..];
        } else if s.starts_with(']') {
            tokens.push(Token::RBracket);
            s = &s[1..];
        } else if s.starts_with(":=") {
            tokens.push(Token::ColonEquals);
            s = &s[2..];
        } else if s.starts_with('"') {
            let (text, rst) = crop_string(&s[1..])?;
            tokens.push(Token::Quoted(text));
            s = rst;
        } else if s.starts_with('?') {
            let (op, rst) = crop_ident(&s[1..])?;
            tokens.push(Token::PVar(op.to_string()));
            s = rst;
        } else if s.starts_with('$') {
            let (op, rst) = crop_ident(&s[1..])?;
            tokens.push(Token::Slot(Slot::named(op)));
            s = rst;
        } else {
            let (op, rst) = crop_ident(s)?;
            tokens.push(Token::Ident(op.to_string()));
            s = rst;
        }
    }

    Ok(tokens)
}

// parse:
impl<L: Language> Pattern<L> {
    pub fn parse(s: &str) -> Result<Self, ParseError> {
        Self::parse_with(s, None)
    }

    /// Parses a pattern in which `...` may stand among the children of a partial-order node.
    pub fn parse_po(s: &str, get_po: fn(&L) -> Option<&PartialOrder>) -> Result<Self, ParseError> {
        Self::parse_with(s, Some(get_po))
    }

    fn parse_with(s: &str, get_po: Option<GetPo<L>>) -> Result<Self, ParseError> {
        let tok = tokenize(s)?;
        let (re, rest) = parse_pattern(&tok, 0, get_po)?;

        if !rest.is_empty() {
            return Err(ParseError::RemainingRest(to_vec(rest)));
        }

        Ok(re)
    }
}

type GetPo<L> = fn(&L) -> Option<&PartialOrder>;

impl<L: Language> RecExpr<L> {
    pub fn parse(s: &str) -> Result<Self, ParseError> {
        let pat = Pattern::parse(s)?;
        Ok(pattern_to_re(&pat))
    }
}

impl<L: Language> MultiPattern<L> {
    // "?a == pat, ?b == pat, ..."
    pub fn parse(s: &str) -> Result<Self, ParseError> {
        let mut out = Vec::new();
        for x in s.split(",") {
            let x = x.trim();
            if x.is_empty() {
                continue;
            }

            let v: Box<[&str]> = x.split("==").collect();
            assert_eq!(v.len(), 2);
            let var: Pattern<L> = Pattern::parse(v[0])?;
            let rhs: Pattern<L> = Pattern::parse(v[1])?;
            let Pattern::PVar(v) = var else {
                panic!("{var} isn't a PVar")
            };
            let Pattern::ENode(n, children) = rhs else {
                panic!("{rhs} isn't an e-node")
            };
            let children = children
                .into_iter()
                .map(|x| {
                    let Pattern::PVar(xx) = x else {
                        panic!("child {x} isn't a PVar")
                    };
                    xx
                })
                .collect();
            out.push((v, n, children));
        }
        Ok(MultiPattern { pats: out })
    }
}

/// The deepest nesting of parentheses and substitutions a pattern may have.
const MAX_DEPTH: usize = 128;

fn parse_pattern<L: Language>(
    tok: &[Token],
    depth: usize,
    get_po: Option<GetPo<L>>,
) -> Result<(Pattern<L>, &[Token]), ParseError> {
    if depth > MAX_DEPTH {
        return Err(ParseError::TooDeep);
    }
    let (mut pat, mut tok) = parse_pattern_nosubst(tok, depth, get_po)?;
    while let Some(Token::LBracket) = tok.get(0) {
        tok = &tok[1..];
        let (l, tok2) = parse_pattern(tok, depth + 1, get_po)?;
        tok = tok2;

        let Some(Token::ColonEquals) = tok.get(0) else {
            return Err(end_or(tok, ParseError::ExpectedColonEquals));
        };
        tok = &tok[1..];

        let (r, tok2) = parse_pattern(tok, depth + 1, get_po)?;
        tok = tok2;

        let Some(Token::RBracket) = tok.get(0) else {
            return Err(end_or(tok, ParseError::ExpectedRBracket));
        };
        tok = &tok[1..];

        pat = Pattern::Subst(Box::new(pat), Box::new(l), Box::new(r));
    }
    Ok((pat, tok))
}

fn parse_pattern_nosubst<L: Language>(
    mut tok: &[Token],
    depth: usize,
    get_po: Option<GetPo<L>>,
) -> Result<(Pattern<L>, &[Token]), ParseError> {
    let Some(first) = tok.get(0) else {
        return Err(ParseError::UnexpectedEnd);
    };

    if let Token::PVar(p) = first {
        let pat = Pattern::PVar(p.to_string());
        return Ok((pat, &tok[1..]));
    }

    if let Token::LParen = first {
        tok = &tok[1..];

        let Some(Token::Ident(op)) = tok.get(0) else {
            return Err(end_or(tok, ParseError::ParseState));
        };
        tok = &tok[1..];

        let mut syntax_elems = vec![NestedSyntaxElem::String(op.to_string())];
        // Children written as a bare identifier that parsed as a node: (index, name).
        let mut bare_nodes: Vec<(usize, String)> = Vec::new();
        loop {
            match tok.get(0) {
                Some(Token::RParen) => break,
                None => return Err(ParseError::UnexpectedEnd),
                _ => {}
            }

            if get_po.is_some() && matches!(tok.get(0), Some(Token::Ident(i)) if i == "...") {
                tok = &tok[1..];
                syntax_elems.push(NestedSyntaxElem::Ellipsis);
                continue;
            }

            let bare = match tok.get(0) {
                Some(Token::Ident(name)) => Some(name.clone()),
                _ => None,
            };
            let (se, tok2) = parse_nested_syntax_elem(tok, depth, get_po)?;
            tok = tok2;
            if let (Some(name), NestedSyntaxElem::Pattern(_)) = (bare, &se) {
                bare_nodes.push((syntax_elems.len(), name));
            }
            syntax_elems.push(se);
        }
        tok = &tok[1..];

        finish_node(op, syntax_elems, bare_nodes, get_po).map(|pat| (pat, tok))
    } else {
        let Token::Ident(op) = first else {
            return Err(ParseError::ParseState(to_vec(tok)));
        };
        tok = &tok[1..];

        let elems = [SyntaxElem::String(op.to_string())];
        let node =
            L::from_syntax(&elems).ok_or_else(|| ParseError::FromSyntaxFailed(to_vec(&elems)))?;
        let pat = Pattern::ENode(node, Vec::new());
        Ok((pat, tok))
    }
}

/// Builds the pattern for a parenthesised node from its parsed children (kept out of the recursive parser's frame).
#[inline(never)]
fn finish_node<L: Language>(
    op: &str,
    mut syntax_elems: Vec<NestedSyntaxElem<L>>,
    bare_nodes: Vec<(usize, String)>,
    get_po: Option<GetPo<L>>,
) -> Result<Pattern<L>, ParseError> {
    let has_ellipsis = syntax_elems
        .iter()
        .any(|x| matches!(x, NestedSyntaxElem::Ellipsis));
    let mut node = build_node(&syntax_elems);
    if node.is_none() && !bare_nodes.is_empty() {
        // A callee named like a nullary node (`return_void`) is a payload.
        for (i, name) in &bare_nodes {
            syntax_elems[*i] = NestedSyntaxElem::String(name.clone());
        }
        node = build_node(&syntax_elems);
    }
    let Some(node) = node else {
        return Err(if has_ellipsis {
            ParseError::EllipsisNotInOrder(op.to_string())
        } else {
            ParseError::FromSyntaxFailed(mock_elems(&syntax_elems))
        });
    };
    if has_ellipsis {
        let get_po = get_po
            .filter(|f| f(&node).is_some())
            .ok_or_else(|| ParseError::EllipsisNotInOrder(op.to_string()))?;
        let tokens = syntax_elems
            .into_iter()
            .filter_map(|x| match x {
                NestedSyntaxElem::Pattern(pat) => Some(PoToken::Elem(pat)),
                NestedSyntaxElem::Ellipsis => Some(PoToken::Ellipsis),
                NestedSyntaxElem::String(_) | NestedSyntaxElem::Slot(_) => None,
            })
            .collect();
        return Ok(Pattern::Po {
            template: node,
            tokens,
            get_po: PoGetter(get_po),
        });
    }
    let syntax_elems = syntax_elems
        .into_iter()
        .filter_map(|x| match x {
            NestedSyntaxElem::Pattern(pat) => Some(pat),
            NestedSyntaxElem::String(_) | NestedSyntaxElem::Slot(_) => None,
            NestedSyntaxElem::Ellipsis => unreachable!("handled above"),
        })
        .collect();
    Ok(Pattern::ENode(node, syntax_elems))
}

/// Builds the node for `elems`, refusing one that dropped a string element (the derived `from_syntax` ignores trailing ones).
fn build_node<L: Language>(elems: &[NestedSyntaxElem<L>]) -> Option<L> {
    let count = |syntax: &[SyntaxElem]| syntax.iter().filter(|e| matches!(e, SyntaxElem::String(_))).count();
    let mock = mock_elems(elems);
    let node = L::from_syntax(&mock)?;
    (count(&node.to_syntax()) == count(&mock)).then_some(node)
}

/// The elements `from_syntax` sees: each child pattern stands in as a null id, each ellipsis is dropped.
fn mock_elems<L: Language>(elems: &[NestedSyntaxElem<L>]) -> Vec<SyntaxElem> {
    elems
        .iter()
        .filter_map(|x| match x {
            NestedSyntaxElem::String(s) => Some(SyntaxElem::String(s.clone())),
            NestedSyntaxElem::Slot(s) => Some(SyntaxElem::Slot(*s)),
            NestedSyntaxElem::Pattern(_) => Some(SyntaxElem::AppliedId(AppliedId::null())),
            NestedSyntaxElem::Ellipsis => None,
        })
        .collect()
}

// Like SyntaxElem, but contains Pattern instead of AppliedId.
enum NestedSyntaxElem<L: Language> {
    Pattern(Pattern<L>),
    Slot(Slot),
    String(String),
    Ellipsis,
}

fn parse_nested_syntax_elem<L: Language>(
    tok: &[Token],
    depth: usize,
    get_po: Option<GetPo<L>>,
) -> Result<(NestedSyntaxElem<L>, &[Token]), ParseError> {
    match tok.get(0) {
        Some(Token::Slot(slot)) => Ok((NestedSyntaxElem::Slot(*slot), &tok[1..])),
        Some(Token::Quoted(text)) => Ok((NestedSyntaxElem::String(text.clone()), &tok[1..])),
        _ => match parse_pattern::<L>(tok, depth + 1, get_po) {
            Ok((x, rest)) => Ok((NestedSyntaxElem::Pattern(x), rest)),
            Err(e) => bare_payload(tok, e),
        },
    }
}

/// Reads a bare identifier that is not a node as a payload; any other error stands (a bare `...` is never a payload).
#[inline(never)]
fn bare_payload<L: Language>(tok: &[Token], error: ParseError) -> Result<(NestedSyntaxElem<L>, &[Token]), ParseError> {
    match (error, tok.get(0)) {
        (ParseError::FromSyntaxFailed(_), Some(Token::Ident(name))) if name != "..." => {
            Ok((NestedSyntaxElem::String(name.clone()), &tok[1..]))
        }
        (error, _) => Err(error),
    }
}

// print:

/// Writes a payload bare when the tokenizer reads it back as one token, and otherwise quoted with escapes.
fn print_payload(s: &str) -> String {
    let needs_quotes = s.is_empty()
        || s == "..."
        || s.starts_with(['?', '$'])
        || s.starts_with(":=")
        || s.chars().any(|c| c.is_whitespace() || c.is_control() || "()[]\"\\".contains(c));
    if !needs_quotes {
        return s.to_string();
    }
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
impl<L: Language> std::fmt::Display for Pattern<L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Pattern::ENode(node, syntax_elems) => {
                let l = node.to_syntax();
                let n = l.len();

                if n != 1 {
                    write!(f, "(")?;
                }
                let mut se_idx = 0;
                for (i, r) in l.into_iter().enumerate() {
                    match r {
                        SyntaxElem::AppliedId(_) => {
                            write!(f, "{}", &syntax_elems[se_idx])?;
                            se_idx += 1;
                        }
                        SyntaxElem::Slot(slot) => {
                            write!(f, "{}", slot.to_string())?;
                        }
                        SyntaxElem::String(s) => {
                            write!(f, "{}", print_payload(&s))?;
                        }
                    }
                    if i != n - 1 {
                        write!(f, " ")?;
                    }
                }
                if n != 1 {
                    write!(f, ")")?;
                }
                Ok(())
            }
            Pattern::Po {
                template, tokens, ..
            } => {
                let op = template.to_syntax().into_iter().find_map(|e| match e {
                    SyntaxElem::String(s) => Some(s),
                    _ => None,
                });
                write!(f, "({}", op.unwrap_or_default())?;
                for t in tokens {
                    match t {
                        PoToken::Elem(p) => write!(f, " {p}")?,
                        PoToken::Ellipsis => write!(f, " ...")?,
                    }
                }
                write!(f, ")")
            }
            Pattern::PVar(p) => write!(f, "?{p}"),
            Pattern::Subst(b, x, t) => write!(f, "{b}[{x} := {t}]"),
        }
    }
}

impl<L: Language> std::fmt::Debug for Pattern<L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self)
    }
}

impl<L: Language> std::fmt::Display for RecExpr<L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", re_to_pattern(self))
    }
}

impl<L: Language> std::fmt::Debug for RecExpr<L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", re_to_pattern(self))
    }
}

impl<L: Language> std::fmt::Display for MultiPattern<L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, (pv, n, children)) in self.pats.iter().enumerate() {
            let children = children.iter().map(|x| Pattern::PVar(x.clone())).collect();
            let pat = Pattern::ENode(n.clone(), children);
            write!(f, "{pv} == {pat}")?;
            if i != self.pats.len() - 1 {
                write!(f, ", ")?;
            }
        }
        Ok(())
    }
}

impl<L: Language> std::fmt::Debug for MultiPattern<L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self)
    }
}

fn to_vec<T: Clone>(t: &[T]) -> Vec<T> {
    t.iter().cloned().collect()
}

/// Maps an exhausted token stream to `UnexpectedEnd`, and otherwise wraps the remaining tokens with `make`.
fn end_or(tok: &[Token], make: fn(Vec<Token>) -> ParseError) -> ParseError {
    if tok.is_empty() {
        ParseError::UnexpectedEnd
    } else {
        make(to_vec(tok))
    }
}
