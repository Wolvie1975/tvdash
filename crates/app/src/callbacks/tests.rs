#[test]
fn provider_ids() {
    assert_eq!(super::parse_providers("8, 1796 15;"), Ok(vec![8, 1796, 15]));
    assert_eq!(super::parse_providers(""), Ok(vec![]));
    assert!(super::parse_providers("8, netflix").unwrap_err().contains("netflix"));
}
