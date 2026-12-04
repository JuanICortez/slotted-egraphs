use crate::*;
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Clone, Copy)]
enum Lbl {
    C(&'static str),
    V(&'static str),
}

type S = BTreeMap<&'static str, &'static str>;

fn c(s: &'static str) -> PoToken<Lbl> {
    PoToken::Elem(Lbl::C(s))
}

fn v(s: &'static str) -> PoToken<Lbl> {
    PoToken::Elem(Lbl::V(s))
}

fn ell() -> PoToken<Lbl> {
    PoToken::Ellipsis
}

fn run(
    pattern: &[PoToken<Lbl>],
    labels: &[&'static str],
    edges: &[(usize, usize)],
) -> Vec<PoResult<S>> {
    let edges: Vec<LineOrder> = edges
        .iter()
        .map(|&(before, after)| LineOrder { before, after })
        .collect();

    po_match_all(
        pattern,
        labels,
        &edges,
        S::new(),
        |s| s.clone(),
        |q, e, s| match q {
            Lbl::C(x) if x == e => vec![s.clone()],
            Lbl::C(_) => vec![],
            Lbl::V(x) => match s.get(x) {
                Some(b) if b == e => vec![s.clone()],
                Some(_) => vec![],
                None => {
                    let mut s = s.clone();
                    s.insert(x, e);
                    vec![s]
                }
            },
        },
    )
}

const DIAMOND: [&str; 4] = ["a", "b", "c", "d"];
const DIAMOND_EDGES: [(usize, usize); 4] = [(0, 1), (0, 2), (1, 3), (2, 3)];

fn assignments(rs: &[PoResult<S>]) -> Vec<Vec<usize>> {
    let mut out: Vec<_> = rs.iter().map(|r| r.assignment.clone()).collect();
    out.sort();
    out
}

#[test]
fn diamond_valid_order() {
    let rs = run(&[c("a"), c("c"), c("b"), c("d")], &DIAMOND, &DIAMOND_EDGES);
    assert_eq!(assignments(&rs), vec![vec![0, 2, 1, 3]]);
}

#[test]
fn diamond_invalid_order() {
    let rs = run(&[c("a"), c("d"), c("b"), c("c")], &DIAMOND, &DIAMOND_EDGES);
    assert_eq!(rs.len(), 0);
}

#[test]
fn totality() {
    let rs = run(&[c("a"), c("b")], &DIAMOND, &DIAMOND_EDGES);
    assert_eq!(rs.len(), 0);
}

#[test]
fn ellipsis_absorbs_without_duplicates() {
    let rs = run(&[ell(), c("d")], &DIAMOND, &DIAMOND_EDGES);
    assert_eq!(assignments(&rs), vec![vec![3]]);
}

#[test]
fn ellipsis_only() {
    assert_eq!(run(&[ell()], &DIAMOND, &DIAMOND_EDGES).len(), 1);
    assert_eq!(run(&[ell()], &[], &[]).len(), 1);
    assert_eq!(run(&[], &[], &[]).len(), 1);
    assert_eq!(run(&[], &DIAMOND, &DIAMOND_EDGES).len(), 0);
}

#[test]
fn same_label_different_lines() {
    let rs = run(&[c("x++"), ell()], &["x++", "x++"], &[]);
    assert_eq!(assignments(&rs), vec![vec![0], vec![1]]);
}

#[test]
fn repeated_var() {
    let rs = run(&[v("v"), v("v"), ell()], &["p", "q", "p"], &[]);
    assert_eq!(assignments(&rs), vec![vec![0, 2], vec![2, 0]]);
    assert!(rs.iter().all(|r| r.state["v"] == "p"));
}

#[test]
fn ellipsis_on_wide_po_is_fast() {
    let labels = [
        "e0", "e1", "e2", "e3", "e4", "e5", "e6", "e7", "e8", "e9", "e10", "e11", "e12", "e13",
    ];
    let t = Instant::now();
    let rs = run(&[ell()], &labels, &[]);
    assert_eq!(rs.len(), 1);
    assert!(t.elapsed().as_secs_f64() < 1.0);
}
