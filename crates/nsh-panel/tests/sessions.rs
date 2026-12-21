//! Session ownership and identity at the public boundary.
use nsh_panel::{PanelId, Panels};

#[test]
fn keys_are_exact_and_unambiguous() {
    for bad in ["", " ", "logs ", "\t", "a\0b", "\nlogs", "a\nb"] {
        assert!(PanelId::new(bad).is_err());
    }
    let id: PanelId = "主机:42".parse().unwrap();
    assert_eq!(id.to_string(), "主机:42");
    assert_ne!(PanelId::new("A"), PanelId::new("a"));
}

#[test]
fn duplicate_open_preserves_both_sessions_without_cloning() {
    #[derive(Debug)]
    struct Draft(String);
    let id = PanelId::new("notes").unwrap();
    let mut sessions = Panels::default();
    sessions.open(id.clone(), Draft("first".into())).unwrap();
    let unused = sessions
        .open(id.clone(), Draft("second".into()))
        .unwrap_err();
    assert_eq!(unused.0, "second");
    sessions.get_mut(&id).unwrap().0.push('!');
    assert_eq!(sessions.lookup("notes").unwrap().1.0, "first!");
    assert_eq!(sessions.ids().len(), 1);
    assert_eq!(sessions.close(&id).unwrap().0, "first!");
    assert!(sessions.close(&id).is_none());
}

#[cfg(feature = "serde")]
#[test]
fn decoding_cannot_bypass_key_validation() {
    let id = PanelId::new("docs:1").unwrap();
    let json = serde_json::to_string(&id).unwrap();
    assert_eq!(serde_json::from_str::<PanelId>(&json).unwrap(), id);
    assert!(serde_json::from_str::<PanelId>(r#"" bad""#).is_err());
}
