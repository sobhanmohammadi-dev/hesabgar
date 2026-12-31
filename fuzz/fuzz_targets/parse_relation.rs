#![no_main]

use libfuzzer_sys::fuzz_target;
use tusi::symbolic::Context;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let ctx = Context::new();
    if let Ok(relation) = ctx.parse_relation(text) {
        let printed = relation.to_string();
        let reparsed = ctx
            .parse_relation(&printed)
            .expect("canonical relation text must parse");
        assert_eq!(reparsed, relation);
        let _ = ctx.validate_relation(&relation);
    }
    let _ = ctx.parse_equation(text);
});
