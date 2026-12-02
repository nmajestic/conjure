use std::collections::HashSet;

use conjure_core::{starter_card, starter_cards};

fn is_valid_hex(hex: &str) -> bool {
    let Some(digits) = hex.strip_prefix('#') else {
        return false;
    };
    (digits.len() == 6 || digits.len() == 8) && digits.bytes().all(|b| b.is_ascii_hexdigit())
}

#[test]
fn ac1_starter_cards_catalog_returns_three_valid_distinct_cards() {
    let cards = starter_cards();
    assert_eq!(cards.len(), 3);

    let expected_ids = ["dungeon-16bit", "gameboy-4color", "cozy-pastel"];
    let ids: Vec<&str> = cards.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, expected_ids);

    let unique_ids: HashSet<&str> = ids.iter().copied().collect();
    assert_eq!(unique_ids.len(), 3);

    for card in &cards {
        assert!(
            !card.name.trim().is_empty(),
            "card {} has empty name",
            card.id
        );
        assert!(
            card.grid.tile_size.w > 0 && card.grid.tile_size.h > 0,
            "card {} has invalid tile_size",
            card.id
        );

        assert!(
            (2..=32).contains(&card.palette.len()),
            "card {} palette length {} out of 2..=32",
            card.id,
            card.palette.len()
        );

        let mut unique_hexes = HashSet::new();
        for color in &card.palette {
            assert!(
                is_valid_hex(&color.hex),
                "card {} has invalid hex {}",
                card.id,
                color.hex
            );
            assert!(
                unique_hexes.insert(color.hex.to_ascii_lowercase()),
                "card {} has duplicate hex {}",
                card.id,
                color.hex
            );
        }

        assert!(
            card.validate().is_ok(),
            "card {} failed validate(): {:?}",
            card.id,
            card.validate()
        );
        assert_eq!(starter_card(&card.id).as_ref(), Some(card));
    }

    assert!(starter_card("nonexistent").is_none());
}
