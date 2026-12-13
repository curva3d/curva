//! A count of the graphics objects the tests make, for #899 (the crash that comes and goes with
//! how many tests run in one process). Each creation site calls [`note`]. When the environment
//! variable `CURVA_CENSUS` names a file, each call appends one line to it: the thread's name
//! (libtest names each test's thread after the test), the thread's id and the kind of object.
//! Only test builds have it, and without the variable it writes nothing.

/// Records one creation of `kind` (`instance`, `adapter`, `device`, `app` or `compositor`).
pub(crate) fn note(kind: &str) {
    let Some(path) = std::env::var_os("CURVA_CENSUS") else {
        return;
    };
    let thread = std::thread::current();
    let line = format!(
        "{}\t{:?}\t{}\n",
        thread.name().unwrap_or("-"),
        thread.id(),
        kind
    );
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write;
        let _ = file.write_all(line.as_bytes());
    }
}
