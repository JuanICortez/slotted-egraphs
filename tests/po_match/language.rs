use super::*;

#[test]
fn po_same_elems_same_edges_same_class() {
    let mut eg = EGraph::default();
    let a = add_po(&mut eg, &["5", "7"], &[(0, 1)]);
    let b = add_po(&mut eg, &["5", "7"], &[(0, 1)]);
    assert!(eg.eq(&a, &b));
}

#[test]
fn po_different_edges_different_class() {
    let mut eg = EGraph::default();
    let a = add_po(&mut eg, &["5", "7"], &[(0, 1)]);
    let b = add_po(&mut eg, &["5", "7"], &[]);
    assert!(!eg.eq(&a, &b));
}

#[test]
fn po_element_order_matters() {
    let mut eg = EGraph::default();
    let a = add_po(&mut eg, &["5", "7"], &[]);
    let b = add_po(&mut eg, &["7", "5"], &[]);
    assert!(!eg.eq(&a, &b));
}

#[test]
#[should_panic]
fn po_new_rejects_cycle() {
    let mut eg = EGraph::default();
    add_po(&mut eg, &["5", "7"], &[(0, 1), (1, 0)]);
}

#[test]
fn po_with_slots_roundtrip() {
    let mut eg = EGraph::default();
    let inc_x = eg.add_expr(RecExpr::parse("(inc $x)").unwrap());
    let inc_y = eg.add_expr(RecExpr::parse("(inc $y)").unwrap());
    let po = add_po(&mut eg, &["(inc $x)", "(inc $y)"], &[]);

    let nodes = po_nodes(&eg, &po);
    assert_eq!(nodes.len(), 1);
    assert!(eg.eq(&nodes[0].elements[0], &inc_x));
    assert!(eg.eq(&nodes[0].elements[1], &inc_y));
}
