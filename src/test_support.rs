use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn test_lock() -> &'static Mutex<()> {
    static TEST_MUTEX: OnceLock<Mutex<()>> = OnceLock::new();
    TEST_MUTEX.get_or_init(|| Mutex::new(()))
}

pub fn set_env<K: AsRef<str>, V: AsRef<str>>(k: K, v: V) {
    // SAFETY: Callers must hold the global test lock before mutating env.
    unsafe { std::env::set_var(k.as_ref(), v.as_ref()); }
}

pub fn remove_env<K: AsRef<str>>(k: K) {
    // SAFETY: Callers must hold the global test lock before mutating env.
    unsafe { std::env::remove_var(k.as_ref()); }
}

pub fn unique_temp_dir(prefix: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{}_{}", prefix, nanos));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
