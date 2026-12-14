//! Memrium Myelin on the phone asks the computer's own code about reminders (`core/src/remind.rs`), so that a time
//! written in a note means the same on both.

use crate::remind::{self, Reader, Reminder};
use jni::objects::{JClass, JString};
use jni::sys::{jlong, jstring};
use jni::JNIEnv;

fn text(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(|s| s.into()).unwrap_or_default()
}

fn give(env: &mut JNIEnv, s: &str) -> jstring {
    env.new_string(s).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// The words of a checklist item with their time made a mark; null when they name none.
#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_Reminders_nativeRewrite(mut env: JNIEnv, _: JClass, line: JString) -> jstring {
    let line = text(&mut env, &line);
    match remind::rewrite(&line, remind::now()) {
        Some(new) => give(&mut env, &new),
        None => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_Reminders_nativeLabel(mut env: JNIEnv, _: JClass, mark: JString) -> jstring {
    let chars: Vec<char> = text(&mut env, &mark).chars().collect();
    let label = remind::read_mark(&chars).map(|due| remind::label(due, remind::now())).unwrap_or_default();
    give(&mut env, &label)
}

/// The reminders still to be done, a line each: moment (seconds), words, file.
#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_Reminders_nativeList(mut env: JNIEnv, _: JClass, dir: JString) -> jstring {
    let dir = text(&mut env, &dir);
    let all: String = Reader::default().all(dir.as_ref()).iter().map(|r| format!("{}\t{}\t{}\n", r.due, r.text, r.path.display())).collect();
    give(&mut env, &all)
}

#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_Reminders_nativeTick(mut env: JNIEnv, _: JClass, path: JString, due: jlong, words: JString) {
    let r = Reminder { path: text(&mut env, &path).into(), due, text: text(&mut env, &words) };
    let _ = remind::tick(&r);
}
