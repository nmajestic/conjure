use conjure_core::pivot::{Pivot, PivotPreset, parse_pivot_spec};

#[test]
fn ac1_pivot_presets_and_explicit_coords_resolve_and_validate() {
    assert_eq!(parse_pivot_spec("top-left", 8, 8), Ok(Pivot { x: 0, y: 0 }));
    assert_eq!(parse_pivot_spec("center", 8, 8), Ok(Pivot { x: 4, y: 4 }));
    assert_eq!(
        parse_pivot_spec("bottom-center", 8, 8),
        Ok(Pivot { x: 4, y: 8 })
    );
    assert_eq!(parse_pivot_spec("4,8", 8, 8), Ok(Pivot { x: 4, y: 8 }));
    assert_eq!(parse_pivot_spec("0,0", 8, 8), Ok(Pivot { x: 0, y: 0 }));
    assert_eq!(parse_pivot_spec("8,8", 8, 8), Ok(Pivot { x: 8, y: 8 }));
    assert_eq!(
        parse_pivot_spec("  Bottom-Center  ", 8, 8),
        Ok(Pivot { x: 4, y: 8 })
    );

    assert_eq!(PivotPreset::parse("top-left"), Some(PivotPreset::TopLeft));
    assert_eq!(PivotPreset::parse("center"), Some(PivotPreset::Center));
    assert_eq!(
        PivotPreset::parse("bottom-center"),
        Some(PivotPreset::BottomCenter)
    );
    assert_eq!(PivotPreset::TopLeft.as_str(), "top-left");
    assert_eq!(PivotPreset::Center.as_str(), "center");
    assert_eq!(PivotPreset::BottomCenter.as_str(), "bottom-center");

    assert_eq!(PivotPreset::TopLeft.resolve(8, 8), Pivot { x: 0, y: 0 });
    assert_eq!(PivotPreset::Center.resolve(8, 8), Pivot { x: 4, y: 4 });
    assert_eq!(
        PivotPreset::BottomCenter.resolve(8, 8),
        Pivot { x: 4, y: 8 }
    );

    assert!(Pivot { x: 0, y: 0 }.validate(8, 8).is_ok());
    assert!(Pivot { x: 4, y: 8 }.validate(8, 8).is_ok());
    assert!(Pivot { x: 8, y: 8 }.validate(8, 8).is_ok());

    let pivot = Pivot { x: 4, y: 8 };
    let json = serde_json::to_string(&pivot).expect("serialize pivot");
    let roundtrip: Pivot = serde_json::from_str(&json).expect("deserialize pivot");
    assert_eq!(roundtrip, pivot);
}

#[test]
fn e1_pivot_spec_rejects_out_of_bounds_negative_and_unknown_presets() {
    for bad in ["9,0", "0,9", "-1,0", "4,-1", "middle", "", "1,2,3", "abc,1"] {
        assert!(
            parse_pivot_spec(bad, 8, 8).is_err(),
            "expected Err for {bad:?}"
        );
    }

    assert!(Pivot { x: 9, y: 0 }.validate(8, 8).is_err());
    assert!(Pivot { x: 0, y: 9 }.validate(8, 8).is_err());
}
