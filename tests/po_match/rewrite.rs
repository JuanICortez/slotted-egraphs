use super::*;

fn no_edges() -> EdgeFn<PoLang, ()> {
    Box::new(|_, _| vec![])
}

fn po_rule(lhs: &[&str], rhs: &[&str], edges: EdgeFn<PoLang, ()>) -> Rewrite<PoLang> {
    po_rewrite(lhs, rhs, po_of, PoLang::Po, edges)
}

#[test]
fn rewrite_adds_node_keeps_original() {
    let mut eg = EGraph::default();
    let po = add_po(&mut eg, &["(inc $x)", "5"], &[]);
    let rule = po_rule(&["(inc $a)", "..."], &["(dec $a)", "..."], no_edges());
    apply_rewrites(&mut eg, &[rule]);

    assert_eq!(po_nodes(&eg, &po).len(), 2);
    let expected = add_po(&mut eg, &["(dec $x)", "5"], &[]);
    assert!(eg.eq(&po, &expected));
}

#[test]
fn rewrite_recomputes_edges() {
    let mut eg = EGraph::default();
    let po = add_po(&mut eg, &["5", "7"], &[(0, 1)]);
    let rule = po_rule(&["5", "..."], &["6", "..."], no_edges());
    apply_rewrites(&mut eg, &[rule]);

    let without_edges = add_po(&mut eg, &["6", "7"], &[]);
    let with_edges = add_po(&mut eg, &["6", "7"], &[(0, 1)]);
    assert!(eg.eq(&po, &without_edges));
    assert!(!eg.eq(&po, &with_edges));
}

#[test]
fn rewrite_respects_slot_renaming() {
    let mut eg = EGraph::default();
    let po = add_po(&mut eg, &["(inc $x)", "(inc $y)"], &[]);
    let rule = po_rule(
        &["(inc $a)", "(inc $b)"],
        &["(dec $a)", "(inc $b)"],
        no_edges(),
    );
    apply_rewrites(&mut eg, &[rule]);

    let first = add_po(&mut eg, &["(dec $x)", "(inc $y)"], &[]);
    let second = add_po(&mut eg, &["(inc $x)", "(dec $y)"], &[]);
    assert!(eg.eq(&po, &first));
    assert!(eg.eq(&po, &second));
}

#[test]
#[should_panic]
fn mismatched_rhs_shape_panics() {
    po_rule(&["(inc $a)", "..."], &["...", "(dec $a)"], no_edges());
}

#[test]
fn ordinary_rewrite_on_element_updates_po_class() {
    let mut eg = EGraph::default();
    let po = add_po(&mut eg, &["(inc $x)", "5"], &[(0, 1)]);
    apply_rewrites(&mut eg, &[Rewrite::new("inc-dec", "(inc $a)", "(dec $a)")]);

    // The PO node itself is unchanged; only its first element's class grew.
    assert_eq!(po_nodes(&eg, &po).len(), 1);
    let rewritten = add_po(&mut eg, &["(dec $x)", "5"], &[(0, 1)]);
    assert!(eg.eq(&po, &rewritten));

    // Edges are part of the PO's identity, so a different edge set stays distinct.
    let other_edges = add_po(&mut eg, &["(dec $x)", "5"], &[]);
    assert!(!eg.eq(&po, &other_edges));
}
