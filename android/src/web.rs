//! Memrium Web on the phone, the native part: the one store the browser's screens (`Web.java`) and the Link service
//! share, the blocker's engine, and the "web" service offered to the paired computer. The logic is all in `web/core`.

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jstring};
use jni::JNIEnv;
use link_core::{proto::WebEvent, web::WebProvider};
use memrium_web_core::{
    phone::Phone,
    shield::{Shield, LISTS},
    wire::Known,
    Sent,
};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::Duration;

/// A quiet watch says it is still there this often (the computer gives up after 45 s).
const ALIVE: Duration = Duration::from_secs(20);
/// Changes this close together are told once.
const QUIET: Duration = Duration::from_millis(1500);

/// The store in the app's folder `web`; the first to ask opens it.
pub fn phone(dir: &Path) -> Arc<Phone> {
    static PHONE: OnceLock<Arc<Phone>> = OnceLock::new();
    PHONE.get_or_init(|| Arc::new(Phone::open(dir))).clone()
}

/// One connection's view of the browser.
pub struct Browser {
    phone: Arc<Phone>,
    computer: String,
    known: Mutex<Known>,
    arrived: fn(&Sent),
}

impl Browser {
    pub fn new(phone: Arc<Phone>, computer: &str, arrived: fn(&Sent)) -> Browser {
        Browser { phone, computer: computer.into(), known: Mutex::default(), arrived }
    }
}

impl WebProvider for Browser {
    fn watch(&self, send: &mut dyn FnMut(WebEvent) -> bool) {
        self.phone.follow(ALIVE, QUIET, |news| send(if news { WebEvent::Changed } else { WebEvent::Alive }));
    }

    fn exchange(&self, message: Vec<u8>) -> Option<Vec<u8>> {
        let answer = self.phone.answer(&self.computer, &mut self.known.lock().unwrap_or_else(|e| e.into_inner()), &message)?;
        answer.arrived.iter().for_each(|s| (self.arrived)(s));
        Some(answer.bytes)
    }
}

fn text(env: &mut JNIEnv, s: &JString) -> String {
    if s.is_null() {
        return String::new();
    }
    env.get_string(s).map(Into::into).unwrap_or_default()
}

fn java(env: &mut JNIEnv, s: &str) -> jstring {
    env.new_string(s).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_Web_nativeCall(mut env: JNIEnv, _: JClass, dir: JString, request: JString) -> jstring {
    let (dir, request) = (text(&mut env, &dir), text(&mut env, &request));
    let answer = phone(Path::new(&dir)).call(&request);
    java(&mut env, &answer)
}

fn shield() -> &'static RwLock<Option<Shield>> {
    static SHIELD: OnceLock<RwLock<Option<Shield>>> = OnceLock::new();
    SHIELD.get_or_init(Default::default)
}

/// A "file name TAB address" line for each filter list.
#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_Web_nativeLists(mut env: JNIEnv, _: JClass) -> jstring {
    let lines: String = LISTS.iter().map(|l| format!("{}\t{}\n", l.0, l.2)).collect();
    java(&mut env, &lines)
}

#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_Web_nativeShieldLoad(mut env: JNIEnv, _: JClass, dir: JString) -> jboolean {
    let dir = text(&mut env, &dir);
    // built beside the one in use, which keeps answering meanwhile
    let made = Shield::load(Path::new(&dir));
    let ready = made.is_some();
    if ready {
        *shield().write().unwrap_or_else(|e| e.into_inner()) = made;
    }
    jboolean::from(ready)
}

#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_Web_nativeBlocks(mut env: JNIEnv, _: JClass, url: JString, source: JString, kinds: JString) -> jboolean {
    let (url, source, kinds) = (text(&mut env, &url), text(&mut env, &source), text(&mut env, &kinds));
    jboolean::from(shield().read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.blocks(&url, &source, &kinds)))
}

#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_Web_nativeStyle(mut env: JNIEnv, _: JClass, url: JString) -> jstring {
    let url = text(&mut env, &url);
    let style = shield().read().unwrap_or_else(|e| e.into_inner()).as_ref().map(|s| s.style(&url)).unwrap_or_default();
    java(&mut env, &style)
}
