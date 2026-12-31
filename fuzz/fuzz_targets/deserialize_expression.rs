#![no_main]

use libfuzzer_sys::fuzz_target;
use tusi::symbolic::Context;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let ctx = Context::new();
    let _ = ctx.deserialize(text);
    let prefixed = format!("tusi-expr-v1:{text}");
    if let Ok(expr) = ctx.deserialize(&prefixed) {
        let round_trip = expr.serialize();
        assert_eq!(
            ctx.deserialize(&round_trip)
                .expect("serialized expression must deserialize"),
            expr
        );
        let map = expr.node_ids();
        assert_eq!(map.len(), expr.node_count());
    }
});
