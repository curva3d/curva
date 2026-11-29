//! The engine's first call does a one-off set-up that took 10 to 28 seconds on a busy machine,
//! and the first command to need a solid, such as Box's height preview, froze Curva for that long
//! (#835, measured on 0.1.7 with the command processor alone). Curva does that first call itself
//! as it opens, on a thread of its own, so the set-up is done before anyone draws.

use crate::Body;

/// Makes and meshes a small box on a background thread, so the engine's one-off set-up happens
/// while Curva opens rather than during the first command. Returns the thread, which answers
/// whether the box was made; callers that only want the set-up done need not wait for it.
pub fn warm_up() -> std::thread::JoinHandle<bool> {
    std::thread::Builder::new()
        .name("engine warm-up".to_owned())
        .spawn(|| {
            Body::cuboid([0.0; 3], [1.0; 3])
                .and_then(|body| body.mesh())
                .is_ok()
        })
        .unwrap_or_else(|_| std::thread::spawn(|| false))
}

#[cfg(test)]
mod tests {
    #[test]
    fn warming_up_makes_and_meshes_a_box_on_its_own_thread() {
        assert!(super::warm_up().join().unwrap());
    }
}
