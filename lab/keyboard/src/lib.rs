//! Hotstrings for the lab's keyboard: the last characters typed, and what they turn into.
//! Java asks after every character; the answer is how many characters to take away and what to put there.

use jni_sys::{JNIEnv, jbyteArray, jclass, jint};
use std::sync::Mutex;

const TABLE: [(&str, &str); 4] = [("btw", "by the way"), ("umd", "Umodo"), ("sig", "Regards,\nUmobi"), ("ckm", "✓")];

/// The characters since the last place where a word could begin.
static TYPED: Mutex<String> = Mutex::new(String::new());

/// A character arrived. A hotstring counts when a space or a mark ends it.
fn typed(c: char) -> Option<(usize, String)> {
    let mut t = TYPED.lock().unwrap_or_else(|e| e.into_inner());
    if c.is_alphanumeric() {
        t.push(c);
        return None;
    }
    let word = std::mem::take(&mut *t);
    let (_, long) = TABLE.iter().find(|(short, _)| *short == word)?;
    Some((word.chars().count(), format!("{long}{c}")))
}

/// Null, or the number of characters to take away (one byte) and the text to put there. 0 forgets what was typed (the cursor moved).
#[unsafe(no_mangle)]
unsafe extern "system" fn Java_app_umobi_lab_Match_typed(env: *mut JNIEnv, _: jclass, c: jint) -> jbyteArray {
    let Some(c) = char::from_u32(c as u32).filter(|c| *c != '\0') else {
        TYPED.lock().unwrap_or_else(|e| e.into_inner()).clear();
        return std::ptr::null_mut();
    };
    let Some((n, text)) = typed(c) else { return std::ptr::null_mut() };
    let mut out = vec![n as u8];
    out.extend(text.bytes());
    unsafe {
        let f = &**env;
        let a = (f.NewByteArray.unwrap())(env, out.len() as i32);
        (f.SetByteArrayRegion.unwrap())(env, a, 0, out.len() as i32, out.as_ptr() as *const i8);
        a
    }
}
