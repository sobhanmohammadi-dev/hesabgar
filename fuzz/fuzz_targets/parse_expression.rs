#![no_main]

use libfuzzer_sys::fuzz_target;
use tusi::symbolic::Context;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let ctx = Context::new();
    if let Ok(expr) = ctx.parse(text) {
        let printed = expr.to_string();
        let reparsed = ctx
            .parse(&printed)
            .expect("canonical expression text must parse");
        assert_eq!(reparsed, expr);
        assert_eq!(reparsed.serialize(), expr.serialize());
        let map = expr.node_ids();
        assert_eq!(map.len(), expr.node_count());
        let mut previous = 0_u64;
        for id in map.ids() {
            assert_eq!(id.value(), previous + 1);
            previous = id.value();
            assert!(map.node(id).is_some());
            assert!(map.path(id).is_some());
        }
        let _ = ctx.validate(&expr);
    }
});
