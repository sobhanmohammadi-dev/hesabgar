//! Integration tests for finite sets and set relations.

use tusi::symbolic::{Context, Limits, ParseError};
use tusi::{SET_SERIALIZATION_PREFIX, Set};

fn integer_set(ctx: &Context, values: &[i128]) -> Set {
    Set::from_elements(values.iter().map(|value| ctx.integer(*value)))
}

#[test]
fn set_literals_normalize_order_and_duplicates() {
    let ctx = Context::new();
    let set = ctx.parse_set("{2, 1, 2, 1 + 1, x}").unwrap();
    assert_eq!(set.cardinality(), 3);
    assert_eq!(set.len(), 3);
    assert_eq!(set.to_string(), "{1, 2, x}");
    assert_eq!(
        set.elements(),
        vec![ctx.integer(1), ctx.integer(2), ctx.symbol("x").unwrap()]
    );
    assert_eq!(set, ctx.parse_set("{x, 2, 1}").unwrap());
    assert_eq!(
        set,
        integer_set(&ctx, &[1, 2]).union(&Set::singleton(ctx.symbol("x").unwrap()))
    );
}

#[test]
fn empty_set_and_singleton() {
    let ctx = Context::new();
    let empty = ctx.parse_set("{}").unwrap();
    assert!(empty.is_empty());
    assert_eq!(empty.cardinality(), 0);
    assert_eq!(empty.to_string(), "{}");
    assert_eq!(ctx.parse_set("∅").unwrap(), empty);
    assert_eq!(Set::empty(), empty);
    assert_eq!(Set::new(), empty);

    let one = ctx.parse_set("{1}").unwrap();
    assert_eq!(one, Set::singleton(ctx.integer(1)));
    assert!(!one.is_empty());
    assert_eq!(one.cardinality(), 1);
}

#[test]
fn membership_and_non_membership() {
    let ctx = Context::new();
    let set = ctx.parse_set("{x, 1, 2, 1 + 1}").unwrap();
    assert!(set.contains(&ctx.integer(1)));
    assert!(set.contains(&ctx.symbol("x").unwrap()));
    assert!(!set.contains(&ctx.integer(3)));

    assert!(ctx.evaluate_set_relation("2 ∈ {1, 2}").unwrap());
    assert!(ctx.evaluate_set_relation("x ∈ {x, 1}").unwrap());
    assert!(ctx.evaluate_set_relation("2*x + 2 ∈ {2 + 2*x}").unwrap());
    assert!(!ctx.evaluate_set_relation("3 ∈ {1, 2}").unwrap());
    assert!(ctx.evaluate_set_relation("3 ∉ {1, 2}").unwrap());
    assert!(!ctx.evaluate_set_relation("2 ∉ {1, 2}").unwrap());
    assert!(ctx.evaluate_set_relation("x ∉ {1, 2}").unwrap());
}

#[test]
fn union_intersection_and_difference() {
    let ctx = Context::new();
    let a = ctx.parse_set("{1, 2, 3}").unwrap();
    let b = ctx.parse_set("{2, 3, 4}").unwrap();

    assert_eq!(a.union(&b).to_string(), "{1, 2, 3, 4}");
    assert_eq!(a.intersection(&b).to_string(), "{2, 3}");
    assert_eq!(a.difference(&b).to_string(), "{1}");
    assert_eq!(b.difference(&a).to_string(), "{4}");

    assert_eq!(
        ctx.parse_set("{1, 2} ∪ {2, 3}").unwrap().to_string(),
        "{1, 2, 3}"
    );
    assert_eq!(
        ctx.parse_set("{1, 2, 3} ∩ {2, 3, 4}").unwrap().to_string(),
        "{2, 3}"
    );
    assert_eq!(
        ctx.parse_set("{1, 2, 3} \\ {2}").unwrap().to_string(),
        "{1, 3}"
    );
    assert_eq!(
        ctx.parse_set("{1, 2, 3} - {2} - {3}").unwrap().to_string(),
        "{1}"
    );
    assert_eq!(
        ctx.parse_set("{1, 2} ∪ {2, 3} ∩ {3, 4}")
            .unwrap()
            .to_string(),
        "{1, 2, 3}"
    );
    assert_eq!(
        ctx.parse_set("{1, 2, 3} - {2, 3} ∩ {3}")
            .unwrap()
            .to_string(),
        "{1, 2}"
    );
    assert_eq!(ctx.parse_set("{} ∪ {1}").unwrap().to_string(), "{1}");
    assert_eq!(ctx.parse_set("∅ - {1}").unwrap().to_string(), "{}");
}

#[test]
fn subset_and_superset_relationships() {
    let ctx = Context::new();
    let empty = Set::empty();
    let one = integer_set(&ctx, &[1]);
    let one_two = integer_set(&ctx, &[1, 2]);
    let two_three = integer_set(&ctx, &[2, 3]);

    assert!(empty.is_subset(&one));
    assert!(empty.is_proper_subset(&one));
    assert!(one.is_subset(&one));
    assert!(!one.is_proper_subset(&one));
    assert!(one.is_proper_subset(&one_two));
    assert!(one_two.is_superset(&one));
    assert!(one_two.is_proper_superset(&one));
    assert!(!one_two.is_subset(&two_three));
    assert!(!one_two.is_superset(&two_three));

    assert!(ctx.evaluate_set_relation("{1} ⊆ {1, 2}").unwrap());
    assert!(ctx.evaluate_set_relation("{1, 2} ⊆ {1, 2}").unwrap());
    assert!(ctx.evaluate_set_relation("{1} ⊂ {1, 2}").unwrap());
    assert!(!ctx.evaluate_set_relation("{1, 2} ⊂ {1, 2}").unwrap());
    assert!(ctx.evaluate_set_relation("{1, 2} ⊇ {1}").unwrap());
    assert!(ctx.evaluate_set_relation("{1, 2} ⊃ {1}").unwrap());
    assert!(!ctx.evaluate_set_relation("{1, 2} ⊃ {1, 2}").unwrap());
    assert!(ctx.evaluate_set_relation("∅ ⊆ {1}").unwrap());
    assert!(ctx.evaluate_set_relation("{2, 1} = {1, 2}").unwrap());
    assert!(ctx.evaluate_set_relation("{1} != {1, 2}").unwrap());
    assert!(ctx.evaluate_set_relation("{1} ≠ {1, 2}").unwrap());
}

#[test]
fn set_mutation_and_iteration() {
    let ctx = Context::new();
    let mut set = Set::new();
    assert!(set.insert(ctx.integer(2)));
    assert!(!set.insert(ctx.integer(1 + 1)));
    assert!(set.insert(ctx.integer(1)));
    assert_eq!(set.to_string(), "{1, 2}");
    set.extend([ctx.integer(3), ctx.integer(2)]);
    assert_eq!(set.to_string(), "{1, 2, 3}");
    let collected: Set = [ctx.integer(3), ctx.integer(1), ctx.integer(3)]
        .into_iter()
        .collect();
    assert_eq!(collected.to_string(), "{1, 3}");
    assert_eq!(
        set.iter().map(ToString::to_string).collect::<Vec<_>>(),
        vec!["1", "2", "3"]
    );
}

#[test]
fn set_serialization_round_trips() {
    let ctx = Context::new();
    let set = ctx.parse_set("{2, 1, 2}").unwrap();
    let text = set.serialize();
    assert!(text.starts_with(SET_SERIALIZATION_PREFIX));
    assert_eq!(text, "tusi-set-v1:{1, 2}");
    assert_eq!(ctx.deserialize_set(&text).unwrap(), set);

    let empty = Set::empty();
    assert_eq!(empty.serialize(), "tusi-set-v1:{}");
    assert_eq!(ctx.deserialize_set(&empty.serialize()).unwrap(), empty);

    assert!(matches!(
        ctx.deserialize_set("{1, 2}"),
        Err(ParseError::Syntax { position: 0, reason }) if reason.contains("tusi-set-v1:")
    ));
    let invalid = format!("{SET_SERIALIZATION_PREFIX}{{1,}}");
    assert!(matches!(
        ctx.deserialize_set(&invalid),
        Err(ParseError::Syntax { position, .. }) if position > SET_SERIALIZATION_PREFIX.len()
    ));
}

#[test]
fn set_errors_are_clear() {
    let ctx = Context::new();

    assert!(matches!(
        ctx.parse_set("{1,}"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("after ','")
    ));
    assert!(matches!(
        ctx.parse_set("{1 = 2}"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("',' or '}'")
    ));
    assert!(matches!(
        ctx.parse_set("{1, 2"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("',' or '}'")
    ));
    assert!(matches!(
        ctx.parse_set("{{1}}"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("nested set notation")
    ));
    assert!(matches!(
        ctx.parse_set("1"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("set literal")
    ));
    assert!(matches!(
        ctx.evaluate_set_relation("x"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("'∈' or '∉'")
    ));
    assert!(matches!(
        ctx.evaluate_set_relation("{1} ∈ {1}"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("membership requires")
    ));
    assert!(matches!(
        ctx.evaluate_set_relation("{1, 2} = 1"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("set literal")
    ));
    assert!(matches!(
        ctx.evaluate_set_relation("2 ∈ {1, 2} {3}"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("trailing")
    ));
    assert!(matches!(
        ctx.parse("x ∈ y"),
        Err(ParseError::Syntax { reason, .. }) if reason.contains("set notation")
    ));
}

#[test]
fn set_limits_are_enforced() {
    let ctx = Context::with_limits(Limits {
        max_set_elements: 2,
        ..Limits::default()
    });
    assert_eq!(ctx.parse_set("{1, 2}").unwrap().cardinality(), 2);
    assert!(matches!(
        ctx.parse_set("{1, 2, 3}"),
        Err(ParseError::Limit {
            limit: "set elements",
            ..
        })
    ));
    assert!(matches!(
        ctx.parse_set("{1, 1, 1}"),
        Err(ParseError::Limit {
            limit: "set elements",
            ..
        })
    ));
}
