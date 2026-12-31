//! Integration tests for deterministic AST node identifiers.

use tusi::symbolic::Context;

#[test]
fn node_ids_follow_preorder_and_child_paths() {
    let ctx = Context::new();
    let expr = ctx.parse("x^2 + 3*x").unwrap();
    let map = expr.node_ids();

    assert_eq!(map.len(), expr.node_count());
    assert!(!map.is_empty());
    assert_eq!(map.root_id().value(), 1);
    assert_eq!(map.path(map.root_id()), Some(&[][..]));
    assert_eq!(map.node(map.root_id()), Some(&expr));

    let ids = map.ids();
    assert_eq!(ids.len(), map.len());
    assert_eq!(ids[0], map.root_id());
    for (index, id) in ids.iter().enumerate() {
        assert_eq!(id.value() as usize, index + 1);
        let path = map.path(*id).expect("id belongs to map");
        assert_eq!(map.id_at(path), Some(*id));
        assert!(map.node(*id).is_some());
    }
    assert_eq!(map.id_at(&[]), Some(map.root_id()));
    assert_eq!(map.id_at(&[99]), None);

    let x_expr = ctx.parse("x").unwrap();
    let x_count = ids
        .iter()
        .filter(|id| map.node(**id) == Some(&x_expr))
        .count();
    assert_eq!(x_count, 2);
}

#[test]
fn node_ids_are_deterministic_and_canonical() {
    let ctx = Context::new();
    let a = ctx.parse("x + x + 1").unwrap();
    let b = ctx.parse("1 + 2*x").unwrap();
    assert_eq!(a, b);
    assert_eq!(a.node_ids(), b.node_ids());

    let other = ctx.parse("x + 1").unwrap();
    assert_ne!(a.node_ids(), other.node_ids());
    assert_ne!(a.node_ids().len(), other.node_ids().len());
    assert_eq!(ctx.parse("x + x + 1").unwrap().node_ids(), a.node_ids());
}

#[test]
fn node_ids_cover_composites_roots_and_functions() {
    let ctx = Context::new();
    for text in [
        "sqrt(x + 1)",
        "root(x, 3)",
        "sin(x) + f(x, y)",
        "1/2",
        "x",
        "2*x^3 + x - 5",
    ] {
        let expr = ctx.parse(text).unwrap();
        let map = expr.node_ids();
        assert_eq!(map.len(), expr.node_count(), "text: {text}");
        assert_eq!(map.root_id().value(), 1, "text: {text}");
        assert_eq!(map.ids().len(), map.len(), "text: {text}");
    }

    let pow = ctx.parse("x^2").unwrap();
    let pow_map = pow.node_ids();
    assert_eq!(
        pow_map
            .id_at(&[0])
            .and_then(|id| pow_map.node(id))
            .map(ToString::to_string)
            .as_deref(),
        Some("x")
    );
    assert_eq!(
        pow_map
            .id_at(&[1])
            .and_then(|id| pow_map.node(id))
            .map(ToString::to_string)
            .as_deref(),
        Some("2")
    );

    let root = ctx.parse("root(x, 3)").unwrap();
    let root_map = root.node_ids();
    assert_eq!(root_map.len(), 2);
    assert_eq!(
        root_map
            .id_at(&[0])
            .and_then(|id| root_map.node(id))
            .map(ToString::to_string)
            .as_deref(),
        Some("x")
    );

    let function = ctx.parse("f(x, y)").unwrap();
    let function_map = function.node_ids();
    assert_eq!(function_map.len(), 3);
    for (index, expected) in ["x", "y"].into_iter().enumerate() {
        assert_eq!(
            function_map
                .id_at(&[index])
                .and_then(|id| function_map.node(id))
                .map(ToString::to_string)
                .as_deref(),
            Some(expected)
        );
    }
}
