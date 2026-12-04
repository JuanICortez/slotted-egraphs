use super::*;

// Fork-join pipeline: 0 -> {1, 2} -> 3 -> {4, 5}. Element 0 precedes 3 only transitively.
const PIPELINE: [(usize, usize); 6] = [(0, 1), (0, 2), (1, 3), (2, 3), (3, 4), (3, 5)];

fn fixed_edges(edges: &[(usize, usize)]) -> EdgeFn<PoLang, ()> {
    let edges = edges.to_vec();
    Box::new(move |_, _| edges.clone())
}

fn open_close_rule(edges: EdgeFn<PoLang, ()>) -> Rewrite<PoLang> {
    po_rewrite(
        &["(inc $a)", "...", "(dec $a)", "..."],
        &["8", "...", "9", "..."],
        po_of,
        PoLang::Po,
        edges,
    )
}

fn chain_edges() -> EdgeFn<PoLang, ()> {
    Box::new(|_, elems| (1..elems.len()).map(|i| (i - 1, i)).collect())
}

#[test]
fn rewrite_matches_through_transitive_order() {
    let mut eg = EGraph::default();
    let po = add_po(
        &mut eg,
        &["(inc $x)", "1", "2", "(dec $x)", "3", "4"],
        &PIPELINE,
    );
    apply_rewrites(&mut eg, &[open_close_rule(fixed_edges(&PIPELINE))]);

    assert_eq!(po_nodes(&eg, &po).len(), 2);
    let rewritten = add_po(&mut eg, &["8", "1", "2", "9", "3", "4"], &PIPELINE);
    assert!(eg.eq(&po, &rewritten));

    // The same elements under a different order are a different partial order.
    let chain = add_po(
        &mut eg,
        &["8", "1", "2", "9", "3", "4"],
        &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5)],
    );
    assert!(!eg.eq(&po, &chain));
}

#[test]
fn rewrite_only_fires_on_compatible_pos() {
    let mut eg = EGraph::default();
    let ordered = add_po(&mut eg, &["(inc $x)", "1", "(dec $x)"], &[(0, 1), (1, 2)]);
    let reversed = add_po(&mut eg, &["(dec $x)", "1", "(inc $x)"], &[(0, 1), (1, 2)]);
    let unordered = add_po(&mut eg, &["(inc $x)", "(dec $x)"], &[]);
    let other_slot = add_po(&mut eg, &["(inc $x)", "(dec $y)"], &[(0, 1)]);

    apply_rewrites(&mut eg, &[open_close_rule(chain_edges())]);

    // Incomparable elements match: some linear extension puts `inc` first.
    assert_eq!(po_nodes(&eg, &ordered).len(), 2);
    assert_eq!(po_nodes(&eg, &unordered).len(), 2);
    assert_eq!(po_nodes(&eg, &reversed).len(), 1);
    assert_eq!(po_nodes(&eg, &other_slot).len(), 1);

    let expected = add_po(&mut eg, &["8", "1", "9"], &[(0, 1), (1, 2)]);
    assert!(eg.eq(&ordered, &expected));
    assert!(!eg.eq(&reversed, &expected));

    // The edge function, not the original order, decides the new edges.
    let chained = add_po(&mut eg, &["8", "9"], &[(0, 1)]);
    assert!(eg.eq(&unordered, &chained));
    assert!(!eg.eq(&other_slot, &chained));
}

#[test]
fn element_rewrite_and_po_rewrite_compose() {
    let mut eg = EGraph::default();
    let po = add_po(
        &mut eg,
        &["(inc $x)", "(pair 1 2)", "(pair 2 1)", "(dec $x)"],
        &[(0, 1), (0, 2), (1, 3), (2, 3)],
    );
    let swap = Rewrite::new("swap", "(pair ?a ?b)", "(pair ?b ?a)");
    apply_rewrites(
        &mut eg,
        &[swap, open_close_rule(fixed_edges(&[(0, 1), (0, 2), (1, 3), (2, 3)]))],
    );

    // Swapping the pairs makes the two middle elements equal, in either order.
    let rewritten = add_po(
        &mut eg,
        &["8", "(pair 2 1)", "(pair 1 2)", "9"],
        &[(0, 1), (0, 2), (1, 3), (2, 3)],
    );
    assert!(eg.eq(&po, &rewritten));
}
