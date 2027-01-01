//! Property tests for versioned request and response contracts.

use hesabgar_core::{
    Explanation, ExpressionOperation, SERVICE_SERIALIZATION_PREFIX, Service, ServiceRequest,
    ServiceResponse,
};
use proptest::prelude::*;

fn request_strategy() -> impl Strategy<Value = ServiceRequest> {
    let assignments = prop::collection::btree_map(any::<String>(), any::<String>(), 0..3);
    let operation = prop_oneof![
        Just(ExpressionOperation::Simplify),
        Just(ExpressionOperation::Expand),
        Just(ExpressionOperation::Factor),
        any::<String>().prop_map(|symbol| ExpressionOperation::Differentiate { symbol }),
        any::<String>().prop_map(|symbol| ExpressionOperation::Integrate { symbol }),
        (any::<String>(), any::<String>()).prop_map(|(symbol, replacement)| {
            ExpressionOperation::Substitute {
                symbol,
                replacement,
            }
        }),
    ];
    let explanation = prop_oneof![Just(Explanation::Compact), Just(Explanation::Detailed)];
    prop_oneof![
        (any::<String>(), assignments).prop_map(|(expression, assignments)| {
            ServiceRequest::Evaluate {
                expression,
                assignments,
            }
        }),
        (any::<String>(), operation).prop_map(|(expression, operation)| {
            ServiceRequest::Expression {
                expression,
                operation,
            }
        }),
        (any::<String>(), any::<String>(), explanation).prop_map(
            |(equation, symbol, explanation)| ServiceRequest::Solve {
                equation,
                symbol,
                explanation,
            }
        ),
        any::<String>().prop_map(|expression| ServiceRequest::Set { expression }),
        any::<String>().prop_map(|relation| ServiceRequest::SetRelation { relation }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn requests_and_responses_round_trip(request in request_strategy()) {
        let wire = request.serialize();
        prop_assert!(wire.starts_with(SERVICE_SERIALIZATION_PREFIX));
        let decoded = ServiceRequest::deserialize(&wire).unwrap();
        prop_assert_eq!(&decoded, &request);
        prop_assert_eq!(decoded.serialize(), wire);

        let response = Service::new().execute(&request);
        let response_wire = response.serialize();
        prop_assert!(response_wire.starts_with(SERVICE_SERIALIZATION_PREFIX));
        let decoded_response = ServiceResponse::deserialize(&response_wire).unwrap();
        prop_assert_eq!(&decoded_response, &response);
        prop_assert_eq!(decoded_response.serialize(), response_wire);
    }
}
