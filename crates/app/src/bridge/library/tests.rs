use super::{browse_sort_key, matches_letter};

#[test]
fn browse_sort_and_letter_ignore_articles() {
    let mut titles = ["Zorro", "The Matrix", "alpha", "300", "A Quiet Place", "An Education", "1917"];
    titles.sort_by_key(|t| browse_sort_key(t));
    assert_eq!(titles, ["300", "1917", "alpha", "An Education", "The Matrix", "A Quiet Place", "Zorro"]);

    assert!(matches_letter("The Matrix", "M"));
    assert!(!matches_letter("The Matrix", "T"));
    assert!(matches_letter("A Quiet Place", "Q"));
    assert!(matches_letter("An Education", "E"));
    assert!(matches_letter("300", "#"));

    let mut picks = ["The Zoo", "10 Things", "2 Fast", "alien", "Brave"];
    picks.sort_by_key(|t| browse_sort_key(t));
    assert_eq!(picks, ["2 Fast", "10 Things", "alien", "Brave", "The Zoo"]);
}
