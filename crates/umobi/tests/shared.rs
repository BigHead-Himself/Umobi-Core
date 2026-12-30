//! Several Umobi apps with one main folder.

use umobi::Which;
use umobi::quiet::Quiet;

#[test]
fn apps_share_a_folder_and_know_of_each_other() {
    let at = std::env::temp_dir().join(format!("umobi-shared-{}", std::process::id()));
    let (root, own) = (at.join("Umobi"), at.join("own"));
    std::fs::create_dir_all(root.join("apps")).unwrap();
    // One that was there before.
    std::fs::write(root.join("apps/drawdoo.json"), r#"{"umodo": "package/1", "title": "Umobi Drawdoo", "icon": "pencil", "package": "drawdoo", "type": "app", "version": "0.1.0", "runs": {"phone": ["https://drawdoo.umobi.org/open/"]}}"#).unwrap();
    let mut q = Quiet::beside(Which::dev(), &root, Some(&own), [360.0, 720.0], 1.0);
    q.settle();
    let me = std::fs::read_to_string(root.join("apps/dev.json")).unwrap();
    assert!(me.contains("https://dev.umobi.org/open/") && me.contains("explorer/contents"), "{me}");
    // What is only about this app is in its own folder, and nothing in the shared one is written by two of them.
    assert!(own.join("local/settings").is_dir() && !root.join("local").exists());
    assert!(q.phone.core.home.device().ends_with("-dev"));
    // The launcher shows the other one.
    q.phone.shell.open_or_focus("launcher", "", "");
    q.settle();
    let texts: Vec<&str> = q.texts.iter().map(|t| t.0.as_str()).collect();
    assert!(texts.contains(&"Drawdoo") && texts.contains(&"Explorer"), "{texts:?}");
    let _ = std::fs::remove_dir_all(&at);
}
