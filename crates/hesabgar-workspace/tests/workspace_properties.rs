//! Property tests for workspace documents and viewport layout.

use hesabgar_workspace::{
    ObjectKind, Point, Size, Viewport, WORKSPACE_SERIALIZATION_PREFIX, Workspace,
};
use proptest::prelude::*;

fn kind_strategy() -> impl Strategy<Value = ObjectKind> {
    prop_oneof![
        Just(ObjectKind::Expression),
        Just(ObjectKind::Equation),
        Just(ObjectKind::Set),
        Just(ObjectKind::Note),
    ]
}

fn workspace_strategy() -> impl Strategy<Value = Workspace> {
    let point = (-2_000.0..2_000.0_f64, -2_000.0..2_000.0_f64).prop_map(|(x, y)| Point::new(x, y));
    let size =
        (144.0..720.0_f64, 96.0..480.0_f64).prop_map(|(width, height)| Size::new(width, height));
    prop::collection::vec((kind_strategy(), point, size), 0..6).prop_map(|items| {
        let mut workspace = Workspace::new();
        for (kind, point, size) in items {
            let id = workspace.add_object(kind, point).unwrap();
            workspace.resize_object(id, size).unwrap();
        }
        workspace
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn workspace_documents_round_trip(workspace in workspace_strategy()) {
        let wire = workspace.serialize().unwrap();
        prop_assert!(wire.starts_with(WORKSPACE_SERIALIZATION_PREFIX));
        let loaded = Workspace::deserialize(&wire).unwrap();
        prop_assert_eq!(&loaded, &workspace);
        prop_assert_eq!(loaded.serialize().unwrap(), wire);
        prop_assert!(loaded.validate().is_ok());
    }

    #[test]
    fn viewport_round_trips_and_keeps_zoom_anchor(
        zoom in 0.25..=4.0_f64,
        pan_x in -500.0..500.0_f64,
        pan_y in -500.0..500.0_f64,
        world_x in -1_500.0..1_500.0_f64,
        world_y in -1_500.0..1_500.0_f64,
        anchor_x in 0.0..800.0_f64,
        anchor_y in 0.0..600.0_f64,
        factor in 0.5..2.0_f64,
    ) {
        let mut viewport = Viewport::new();
        viewport.set_pan(Point::new(pan_x, pan_y));
        viewport.set_zoom(zoom);
        let world = Point::new(world_x, world_y);
        let screen = viewport.world_to_screen(world);
        let back = viewport.screen_to_world(screen);
        prop_assert!((back.x - world.x).abs() < 1e-6);
        prop_assert!((back.y - world.y).abs() < 1e-6);

        let anchor = Point::new(anchor_x, anchor_y);
        let before = viewport.screen_to_world(anchor);
        viewport.zoom_at(anchor, factor);
        let after = viewport.screen_to_world(anchor);
        prop_assert!((after.x - before.x).abs() < 1e-6);
        prop_assert!((after.y - before.y).abs() < 1e-6);
    }
}
