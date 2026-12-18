//! The card images that the folder of built-in assets lists for download.

use std::path::{Component, Path};

use serde::Deserialize;

use super::Problem;

/// One card image file: a leaf or twig spray with transparency, such as
/// `leaves/maple-color-bc7.ktx2`. The folder of built-in assets lists every
/// card in `textures/cards.json`; the files themselves are downloaded into
/// its `textures` folder rather than kept with the recipes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// Where the file goes in the assets folder's `textures` folder, which
    /// is also the card's name in materials, such as
    /// `leaves/maple-color-bc7.ktx2`. A relative path of plain names.
    pub path: String,
    /// Where the file can be downloaded from.
    pub url: String,
    /// The file's size in bytes.
    pub bytes: u64,
    /// The file's SHA-256 checksum, in lower-case hexadecimal. Check a
    /// download or a saved copy against it before using it.
    pub sha256: String,
}

/// `textures/cards.json`, as the `textures` tool writes it.
#[derive(Deserialize)]
struct CardList {
    #[serde(rename = "baseUrl")]
    base_url: String,
    cards: Vec<ListedCard>,
}

#[derive(Deserialize)]
struct ListedCard {
    files: Vec<ListedFile>,
}

#[derive(Deserialize)]
struct ListedFile {
    path: String,
    bytes: u64,
    sha256: String,
}

/// The cards that `textures/cards.json` lists in the folder of built-in
/// assets `assets`, and what was wrong reading it. A folder without the file
/// has no cards and no problem.
pub(super) fn read_cards(assets: &Path) -> (Vec<Card>, Option<Problem>) {
    let path = assets.join("textures").join("cards.json");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return (Vec::new(), None),
        Err(error) => {
            let message = error.to_string();
            return (Vec::new(), Some(Problem::Io { path, message }));
        }
    };
    match parse(&text) {
        Ok(cards) => (cards, None),
        Err(message) => (Vec::new(), Some(Problem::Io { path, message })),
    }
}

/// The cards in the text of a `cards.json` file.
fn parse(text: &str) -> Result<Vec<Card>, String> {
    let list: CardList =
        serde_json::from_str(text).map_err(|error| format!("not a list of cards: {error}"))?;
    if !list.base_url.ends_with('/') {
        return Err(format!("baseUrl {:?} must end in /", list.base_url));
    }
    let mut cards = Vec::new();
    for file in list.cards.into_iter().flat_map(|card| card.files) {
        // Card paths become file paths, so they stay inside the folder.
        let plain = !file.path.is_empty()
            && Path::new(&file.path)
                .components()
                .all(|part| matches!(part, Component::Normal(_)));
        if !plain {
            return Err(format!(
                "card path {:?} must be relative, with plain names",
                file.path
            ));
        }
        let hex = file.sha256.len() == 64
            && file
                .sha256
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !hex {
            return Err(format!("card {} has no valid SHA-256", file.path));
        }
        cards.push(Card {
            url: format!("{}{}", list.base_url, file.path),
            path: file.path,
            bytes: file.bytes,
            sha256: file.sha256,
        });
    }
    Ok(cards)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "bc686eb3b783e83ebe65786c1742f6a1ee803d64e1bac5c56468908b758e7d44";

    fn list(path: &str, sha256: &str) -> String {
        format!(
            r#"{{"version": 1, "baseUrl": "https://example.com/tree/", "cards": [
                {{"id": "ash", "files": [{{"path": "{path}", "map": "color", "bytes": 5, "sha256": "{sha256}"}}]}}
            ]}}"#
        )
    }

    #[test]
    fn a_card_list_gives_each_file_its_url() {
        let cards = parse(&list("leaves/ash-color-bc7.ktx2", SHA)).unwrap();
        assert_eq!(
            cards,
            [Card {
                path: "leaves/ash-color-bc7.ktx2".to_owned(),
                url: "https://example.com/tree/leaves/ash-color-bc7.ktx2".to_owned(),
                bytes: 5,
                sha256: SHA.to_owned(),
            }]
        );
    }

    #[test]
    fn a_card_list_refuses_paths_outside_the_folder_and_bad_checksums() {
        for path in [
            "../ash.ktx2",
            "/leaves/ash.ktx2",
            "leaves/../../ash.ktx2",
            "",
        ] {
            assert!(parse(&list(path, SHA)).is_err(), "{path}");
        }
        assert!(parse(&list("leaves/ash.ktx2", "ABC")).is_err());
        assert!(parse("[]").is_err());
    }
}
