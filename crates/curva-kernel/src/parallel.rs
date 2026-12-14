//! Work on many bodies spread over the processor's cores. solidcore-ops gives calls made at the
//! same time on several threads a kernel each from its pool, so they run side by side instead of
//! one at a time (#317). Curva's patched copy (`with_own_kernel`) was removed when solidcore
//! `57878b9` shipped the same behaviour.

use crate::KernelError;

/// Runs `work`. Threads doing engine work side by side do not wait on one another, as healing a
/// file's solids does (#476): solidcore-ops gives each its own kernel.
pub fn on_own_engine<T>(work: impl FnOnce() -> T) -> T {
    work()
}

/// `work` for each of `0..count`, on every core, the answers in order. Fewer than two items, or
/// one core, run here.
///
/// # Errors
///
/// The first error by item, when any item fails.
pub fn each_in_parallel<T: Send>(
    count: usize,
    work: impl Fn(usize) -> Result<T, KernelError> + Sync,
) -> Result<Vec<T>, KernelError> {
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(count);
    if threads < 2 {
        return (0..count).map(work).collect();
    }
    let work = &work;
    // Each thread takes the next item when it is free, so a run of slow items does not leave the
    // other threads waiting, as fixed shares did (#476).
    let next = std::sync::atomic::AtomicUsize::new(0);
    let next = &next;
    let shares: Vec<Vec<(usize, Result<T, KernelError>)>> = std::thread::scope(|scope| {
        let running: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(move || {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= count {
                            break mine;
                        }
                        mine.push((i, work(i)));
                    }
                })
            })
            .collect();
        running
            .into_iter()
            .map(|r| r.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });
    let mut answers: Vec<Option<Result<T, KernelError>>> = (0..count).map(|_| None).collect();
    for (i, answer) in shares.into_iter().flatten() {
        answers[i] = Some(answer);
    }
    answers
        .into_iter()
        .map(|a| a.unwrap_or_else(|| Err(KernelError("an item was not worked on".to_owned()))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Body;

    #[test]
    fn work_on_every_core_answers_in_order_as_one_at_a_time() {
        let boxes: Vec<Body> = (0..40)
            .map(|i| {
                let side = 1.0 + f64::from(i);
                Body::cuboid([0.0; 3], [side, 2.0, 3.0]).unwrap()
            })
            .collect();
        let edges = |i: usize| boxes[i].exact_edges().map(|e| e.len());
        let volumes = |i: usize| boxes[i].volume();
        let alone: Vec<f64> = (0..boxes.len()).map(|i| volumes(i).unwrap()).collect();
        assert_eq!(each_in_parallel(boxes.len(), volumes).unwrap(), alone);
        assert_eq!(each_in_parallel(boxes.len(), edges).unwrap(), vec![12; 40]);
        let failing = each_in_parallel(5, |i| {
            if i >= 3 {
                Err(KernelError(format!("item {i}")))
            } else {
                Ok(i)
            }
        });
        assert_eq!(failing.unwrap_err().0, "item 3");
    }

    /// Each item is a real engine call: a box joined to or cut by a sphere, the sphere moved a
    /// little further each time, so no two answers match by chance. Run side by side on the
    /// pool, every answer must equal the same call run alone, in the same place. On a machine
    /// with one core `each_in_parallel` runs the items here, one at a time, and the test then
    /// proves only that path.
    #[test]
    fn engine_booleans_side_by_side_answer_as_each_run_alone() {
        use crate::Combine;
        let pairs: Vec<(Body, Body)> = (0..16)
            .map(|i| {
                let offset = 0.25 * f64::from(i);
                let block = Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap();
                let ball = Body::sphere([1.0 + offset, 1.0, 1.0], 1.2).unwrap();
                (block, ball)
            })
            .collect();
        let volume_of = |i: usize| -> Result<f64, KernelError> {
            let (block, ball) = &pairs[i];
            let how = if i % 2 == 0 {
                Combine::Union
            } else {
                Combine::Difference
            };
            let joined = block
                .combined(ball, how)?
                .ok_or_else(|| KernelError("the boolean left no body".to_owned()))?;
            joined.volume()
        };
        let alone: Vec<f64> = (0..pairs.len()).map(|i| volume_of(i).unwrap()).collect();
        assert_eq!(each_in_parallel(pairs.len(), volume_of).unwrap(), alone);
    }
}
