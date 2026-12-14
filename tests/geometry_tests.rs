use pixelcircuit::core::catalog::ComponentCatalog;
use pixelcircuit::core::coord::{CardinalDir, GridPos, GridRect, GridSize, Rotation};
use pixelcircuit::core::geometry::PinId;

#[test]
fn footprint_rotation_preserves_dimensions_and_pin_invariants() {
    let catalog = ComponentCatalog::new();
    let resistor = catalog.by_id("resistor").expect("resistor exists");
    assert_eq!(resistor.footprint.size, GridSize::new(3, 1));

    let origin = GridPos::new(10, 20);

    // 0 deg: horizontal at (10,20) .. (12,20)
    assert_eq!(
        resistor.footprint.world_bounds(origin, Rotation::Deg0),
        GridRect::new(10, 20, 12, 20)
    );
    assert_eq!(
        resistor
            .footprint
            .world_pin_pos(origin, Rotation::Deg0, PinId(1)),
        Some(GridPos::new(10, 20))
    );
    assert_eq!(
        resistor
            .footprint
            .world_pin_pos(origin, Rotation::Deg0, PinId(2)),
        Some(GridPos::new(12, 20))
    );
    assert_eq!(
        resistor.footprint.world_pin_dir(Rotation::Deg0, PinId(1)),
        Some(CardinalDir::West)
    );

    // 90 deg CW: vertical (10,20) .. (10,22), Pin 1 North, Pin 2 South
    assert_eq!(
        resistor.footprint.world_bounds(origin, Rotation::Deg90),
        GridRect::new(10, 20, 10, 22)
    );
    assert_eq!(
        resistor
            .footprint
            .world_pin_pos(origin, Rotation::Deg90, PinId(1)),
        Some(GridPos::new(10, 20))
    );
    assert_eq!(
        resistor
            .footprint
            .world_pin_pos(origin, Rotation::Deg90, PinId(2)),
        Some(GridPos::new(10, 22))
    );
    assert_eq!(
        resistor.footprint.world_pin_dir(Rotation::Deg90, PinId(1)),
        Some(CardinalDir::North)
    );
    assert_eq!(
        resistor.footprint.world_pin_dir(Rotation::Deg90, PinId(2)),
        Some(CardinalDir::South)
    );

    // 180 deg: pins swap places horizontally
    assert_eq!(
        resistor
            .footprint
            .world_pin_pos(origin, Rotation::Deg180, PinId(1)),
        Some(GridPos::new(12, 20))
    );
    assert_eq!(
        resistor
            .footprint
            .world_pin_pos(origin, Rotation::Deg180, PinId(2)),
        Some(GridPos::new(10, 20))
    );

    // 270 deg: vertical with Pin 1 at bottom, Pin 2 at top
    assert_eq!(
        resistor
            .footprint
            .world_pin_pos(origin, Rotation::Deg270, PinId(1)),
        Some(GridPos::new(10, 22))
    );
    assert_eq!(
        resistor
            .footprint
            .world_pin_pos(origin, Rotation::Deg270, PinId(2)),
        Some(GridPos::new(10, 20))
    );
}

#[test]
fn four_rotations_return_exact_original_pins_for_asymmetric_ic() {
    let catalog = ComponentCatalog::new();
    let opamp = catalog.by_id("opamp").expect("opamp exists");
    let origin = GridPos::new(4, 7);

    let initial = opamp.footprint.world_pins(origin, Rotation::Deg0);
    let mut rot = Rotation::Deg0;
    for _ in 0..4 {
        rot = rot.cw();
    }
    assert_eq!(rot, Rotation::Deg0);
    assert_eq!(opamp.footprint.world_pins(origin, rot), initial);

    // Verify all 5 pins stay inside the rotated bounding box for every rotation.
    for r in Rotation::ALL {
        let bounds = opamp.footprint.world_bounds(origin, r);
        for pin in opamp.footprint.world_pins(origin, r) {
            assert!(
                bounds.contains(pin.pos),
                "pin {:?} fell outside bounds {:?} at {:?}",
                pin,
                bounds,
                r
            );
        }
    }
}
