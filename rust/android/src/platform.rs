//! Android rendszerhívások JNI-n keresztül: szövegbevitel (IME), vágólap,
//! megosztott beállítások és URL megnyitása.
//!
//! A nehéz részt a `com.freecode.chatcontrol.ImeBridge` Java osztály végzi:
//! egy apró, láthatatlan EditText adja a szoftveres billentyűzet kapcsolatát,
//! a szöveget pedig statikus mezőkön keresztül olvassa innen a Rust.

use std::sync::OnceLock;

use android_activity::AndroidApp;
use jni::objects::{JClass, JObject, JString};
use jni::{jni_sig, jni_str, Env, JavaVM, JValue};

use freecode_core::prefs::{self, Prefs};

static APP: OnceLock<AndroidApp> = OnceLock::new();

/// A híd osztályának globális referenciája: a natív szálakról a
/// `FindClass` nem látja az app osztályait, ezért a Java főszálon
/// (az `ImeBridge.setup` hívásakor) fogjuk meg egyszer.
static BRIDGE_CLASS: OnceLock<jni::refs::Global<JClass<'static>>> = OnceLock::new();

static LAST_ERR: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static SETUP_ERR: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn set_err(msg: String) {
    if let Ok(mut g) = LAST_ERR.lock() {
        *g = msg;
    }
}

fn set_setup_err(msg: String) {
    if let Ok(mut g) = SETUP_ERR.lock() {
        *g = msg;
    }
}

/// Az utolsó JNI hiba (diagnosztikához).
#[allow(dead_code)]
pub fn last_error() -> String {
    let a = LAST_ERR.lock().map(|g| g.clone()).unwrap_or_default();
    let b = SETUP_ERR.lock().map(|g| g.clone()).unwrap_or_default();
    format!("{b} | {a}")
}

/// Egy hívás a Java hídon (új lokális referenciakeretben).
fn bridge<R>(f: impl FnOnce(&mut Env<'_>, &JClass<'_>) -> jni::errors::Result<R>) -> Option<R> {
    let vm = match JavaVM::singleton() {
        Ok(v) => v,
        Err(e) => {
            set_err(format!("vm: {e:?}"));
            return None;
        }
    };
    let res = vm.attach_current_thread(|env| -> jni::errors::Result<Option<R>> {
        env.with_local_frame(8, |env| -> jni::errors::Result<Option<R>> {
            let class = match BRIDGE_CLASS.get() {
                Some(g) => match env.new_local_ref(g) {
                    Ok(c) => c,
                    Err(e) => {
                        set_err(format!("local: {e:?}"));
                        return Ok(None);
                    }
                },
                None => match env.find_class(jni_str!("com/freecode/chatcontrol/ImeBridge")) {
                    Ok(c) => c,
                    Err(e) => {
                        set_err(format!("find: {e:?}"));
                        return Ok(None);
                    }
                },
            };
            match f(env, &class) {
                Ok(v) => Ok(Some(v)),
                Err(e) => {
                    set_err(format!("call: {e:?}"));
                    Ok(None)
                }
            }
        })
    });
    match res {
        Ok(v) => v,
        Err(e) => {
            set_err(format!("attach: {e:?}"));
            None
        }
    }
}

/// A híd előkészítése. Az `AndroidApp`-ot az `android_main` hívja meg.
pub fn init(app: &AndroidApp) {
    let _ = APP.set(app.clone());
    // A láthatatlan EditText létrehozása a Java főszálon.
    let app_ui = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        set_setup_err("cb start".to_string());
        let ptr = app_ui.activity_as_ptr();
        // A Java főszálon van Java keret a stacken, itt működik a find_class.
        if let Ok(vm) = JavaVM::singleton() {
            let res = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
                env.with_local_frame(8, |env| -> jni::errors::Result<()> {
                    let raw_global = ptr as jni::sys::jobject;
                    let activity_global = unsafe {
                        env.as_cast_raw::<jni::refs::Global<JObject>>(&raw_global)?
                    };
                    let activity = activity_global.as_ref();
                    // A híd osztálya az app osztálybetöltőjével: a natív
                    // szálakon a FindClass nem látja az app osztályait, az
                    // Activity osztályáé pedig csak a rendszerosztályokat.
                    // A Context.getClassLoader() (az Activity példányon) az
                    // alkalmazás saját betöltőjét adja.
                    let loader = env
                        .call_method(
                            activity,
                            jni_str!("getClassLoader"),
                            jni_sig!(sig = "()Ljava/lang/ClassLoader;"),
                            &[],
                        )?
                        .l()?;
                    let name = env.new_string("com.freecode.chatcontrol.ImeBridge")?;
                    let class_obj = env
                        .call_method(
                            &loader,
                            jni_str!("loadClass"),
                            jni_sig!(sig = "(Ljava/lang/String;)Ljava/lang/Class;"),
                            &[JValue::Object(&name)],
                        )?
                        .l()?;
                    let class: JClass = env.cast_local::<JClass>(class_obj)?;
                    if let Ok(g) = env.new_global_ref(&class) {
                        let _ = BRIDGE_CLASS.set(g);
                    }
                    env.call_static_method(
                        &class,
                        jni_str!("setup"),
                        jni_sig!(sig = "(Landroid/app/Activity;)V"),
                        &[JValue::Object(activity)],
                    )?;
                    Ok(())
                })
            });
            match res {
                Ok(()) => set_setup_err("setup ok".to_string()),
                Err(e) => set_setup_err(format!("setup: {e:?}")),
            }
        } else {
            set_setup_err("setup: no vm".to_string());
        }
    }));
}

// ------------------------------------------------------------------ IME

pub fn ime_show() {
    bridge(|env, class| {
        env.call_static_method(class, jni_str!("show"), jni_sig!(sig = "()V"), &[])?;
        Ok(())
    });
}

pub fn ime_hide() {
    bridge(|env, class| {
        env.call_static_method(class, jni_str!("hide"), jni_sig!(sig = "()V"), &[])?;
        Ok(())
    });
}

pub fn ime_set_multiline(multiline: bool) {
    bridge(|env, class| {
        env.call_static_method(
            class,
            jni_str!("setMultiline"),
            jni_sig!(sig = "(Z)V"),
            &[JValue::Bool(multiline)],
        )?;
        Ok(())
    });
}

pub fn ime_set_text(value: &str) {
    bridge(|env, class| {
        let arg = env.new_string(value)?;
        env.call_static_method(
            class,
            jni_str!("setText"),
            jni_sig!(sig = "(Ljava/lang/String;)V"),
            &[JValue::Object(&arg)],
        )?;
        Ok(())
    });
}

#[allow(dead_code)]
pub fn ime_insert_text(value: &str) {
    bridge(|env, class| {
        let arg = env.new_string(value)?;
        env.call_static_method(
            class,
            jni_str!("insertText"),
            jni_sig!(sig = "(Ljava/lang/String;)V"),
            &[JValue::Object(&arg)],
        )?;
        Ok(())
    });
}

/// Az IME számláló aktuális értéke (minden szövegváltozásnál nő).
pub fn ime_rev() -> i32 {
    bridge(|env, class| {
        let v = env.get_static_field(class, jni_str!("rev"), jni_sig!(sig = "I"))?;
        v.i()
    })
    .unwrap_or(0)
}

/// A szövegbevitel aktuális állapota.
#[derive(Clone, Debug, Default)]
pub struct ImeUpdate {
    pub text: String,
    pub sel_start: i32,
    pub sel_end: i32,
}

#[allow(dead_code)]
pub fn ime_read() -> Option<ImeUpdate> {
    bridge(|env, class| {
        let sel_start = env
            .get_static_field(class, jni_str!("selStart"), jni_sig!(sig = "I"))?
            .i()?;
        let sel_end = env
            .get_static_field(class, jni_str!("selEnd"), jni_sig!(sig = "I"))?
            .i()?;
        let obj = env
            .get_static_field(
                class,
                jni_str!("text"),
                jni_sig!(sig = "Ljava/lang/String;"),
            )?
            .l()?;
        let text = if obj.as_raw().is_null() {
            String::new()
        } else {
            let s = env.as_cast::<JString>(&obj)?;
            s.try_to_string(env)?
        };
        Ok(ImeUpdate {
            text,
            sel_start,
            sel_end,
        })
    })
}

/// A szoftveres billentyűzet által takart terület magassága képpontban.
pub fn ime_height() -> i32 {
    bridge(|env, class| {
        let v = env.call_static_method(
            class,
            jni_str!("imeHeight"),
            jni_sig!(sig = "()I"),
            &[],
        )?;
        v.i()
    })
    .unwrap_or(0)
}

pub fn status_bar_height() -> i32 {
    bridge(|env, class| {
        let v = env.call_static_method(
            class,
            jni_str!("statusBarHeight"),
            jni_sig!(sig = "()I"),
            &[],
        )?;
        v.i()
    })
    .unwrap_or(0)
}

pub fn nav_bar_height() -> i32 {
    bridge(|env, class| {
        let v = env.call_static_method(
            class,
            jni_str!("navBarHeight"),
            jni_sig!(sig = "()I"),
            &[],
        )?;
        v.i()
    })
    .unwrap_or(0)
}

// -------------------------------------------------------------- vágólap

pub fn clipboard_get() -> String {
    bridge(|env, class| {
        let ret = env.call_static_method(
            class,
            jni_str!("clipboardGet"),
            jni_sig!(sig = "()Ljava/lang/String;"),
            &[],
        )?;
        let obj = ret.l()?;
        if obj.as_raw().is_null() {
            Ok(String::new())
        } else {
            let s = env.as_cast::<JString>(&obj)?;
            s.try_to_string(env)
        }
    })
    .unwrap_or_default()
}

/// Indító intent szöveges extra (automatizálási / mélyhivatkozási hook).
pub fn launch_extra(key: &str) -> String {
    bridge(|env, class| {
        let arg = env.new_string(key)?;
        let ret = env.call_static_method(
            class,
            jni_str!("launchExtra"),
            jni_sig!(sig = "(Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(&arg)],
        )?;
        let obj = ret.l()?;
        if obj.as_raw().is_null() {
            Ok(String::new())
        } else {
            let s = env.as_cast::<JString>(&obj)?;
            s.try_to_string(env)
        }
    })
    .unwrap_or_default()
}

pub fn clipboard_set(value: &str) {
    bridge(|env, class| {
        let arg = env.new_string(value)?;
        env.call_static_method(
            class,
            jni_str!("clipboardSet"),
            jni_sig!(sig = "(Ljava/lang/String;)V"),
            &[JValue::Object(&arg)],
        )?;
        Ok(())
    });
}

/// Az app előtérben van-e (van-e ablaka fókuszban).
pub fn app_visible() -> bool {
    bridge(|env, class| {
        let v = env.call_static_method(
            class,
            jni_str!("appVisible"),
            jni_sig!(sig = "()Z"),
            &[],
        )?;
        v.z()
    })
    .unwrap_or(true)
}

/// Az app privát fájlmappája.
pub fn files_dir() -> String {
    bridge(|env, class| {
        let ret = env.call_static_method(
            class,
            jni_str!("filesDir"),
            jni_sig!(sig = "()Ljava/lang/String;"),
            &[],
        )?;
        let obj = ret.l()?;
        if obj.as_raw().is_null() {
            Ok(String::new())
        } else {
            let s = env.as_cast::<JString>(&obj)?;
            s.try_to_string(env)
        }
    })
    .unwrap_or_default()
}

pub fn open_url(url: &str) {
    bridge(|env, class| {
        let arg = env.new_string(url)?;
        env.call_static_method(
            class,
            jni_str!("openUrl"),
            jni_sig!(sig = "(Ljava/lang/String;)V"),
            &[JValue::Object(&arg)],
        )?;
        Ok(())
    });
}

// ---------------------------------------------------------- beállítások

fn pref_string(key: &str, def: &str) -> String {
    bridge(|env, class| {
        let k = env.new_string(key)?;
        let d = env.new_string(def)?;
        let ret = env.call_static_method(
            class,
            jni_str!("prefGetString"),
            jni_sig!(sig = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(&k), JValue::Object(&d)],
        )?;
        let obj = ret.l()?;
        if obj.as_raw().is_null() {
            Ok(String::new())
        } else {
            let s = env.as_cast::<JString>(&obj)?;
            s.try_to_string(env)
        }
    })
    .unwrap_or_default()
}

fn pref_set_string(key: &str, value: &str) {
    bridge(|env, class| {
        let k = env.new_string(key)?;
        let v = env.new_string(value)?;
        env.call_static_method(
            class,
            jni_str!("prefSetString"),
            jni_sig!(sig = "(Ljava/lang/String;Ljava/lang/String;)V"),
            &[JValue::Object(&k), JValue::Object(&v)],
        )?;
        Ok(())
    });
}

fn pref_bool(key: &str, def: bool) -> bool {
    bridge(|env, class| {
        let k = env.new_string(key)?;
        let ret = env.call_static_method(
            class,
            jni_str!("prefGetBool"),
            jni_sig!(sig = "(Ljava/lang/String;Z)Z"),
            &[JValue::Object(&k), JValue::Bool(def)],
        )?;
        ret.z()
    })
    .unwrap_or(def)
}

fn pref_set_bool(key: &str, value: bool) {
    bridge(|env, class| {
        let k = env.new_string(key)?;
        env.call_static_method(
            class,
            jni_str!("prefSetBool"),
            jni_sig!(sig = "(Ljava/lang/String;Z)V"),
            &[JValue::Object(&k), JValue::Bool(value)],
        )?;
        Ok(())
    });
}

/** A beállítások betöltése a megosztott tárolóból. */
pub fn load_prefs() -> Prefs {
    let mut p = Prefs::default();
    p.host = pref_string(prefs::KEY_HOST, "");
    p.token = pref_string(prefs::KEY_TOKEN, "");
    p.auto_run_commands = pref_bool(prefs::KEY_AUTO_RUN, true);
    p.new_chat_dir = pref_string(prefs::KEY_NEW_CHAT_DIR, "");
    p.last_host = pref_string(prefs::KEY_LAST_HOST, "");
    let groups = pref_string(prefs::KEY_COLLAPSED_GROUPS, "");
    for key in groups.split('\n') {
        if !key.is_empty() {
            p.collapsed_groups.insert(key.to_string());
        }
    }
    p
}

/** A beállítások mentése a megosztott tárolóba. */
pub fn save_prefs(p: &Prefs) {
    pref_set_string(prefs::KEY_HOST, &p.host);
    pref_set_string(prefs::KEY_TOKEN, &p.token);
    pref_set_bool(prefs::KEY_AUTO_RUN, p.auto_run_commands);
    pref_set_string(prefs::KEY_NEW_CHAT_DIR, &p.new_chat_dir);
    pref_set_string(prefs::KEY_LAST_HOST, &p.last_host);
    let groups: Vec<&str> = p.collapsed_groups.iter().map(|s| s.as_str()).collect();
    bridge(|env, class| {
        let k = env.new_string(prefs::KEY_COLLAPSED_GROUPS)?;
        let v = env.new_string(groups.join("\n"))?;
        env.call_static_method(
            class,
            jni_str!("prefSetSet"),
            jni_sig!(sig = "(Ljava/lang/String;Ljava/lang/String;)V"),
            &[JValue::Object(&k), JValue::Object(&v)],
        )?;
        Ok(())
    });
}
