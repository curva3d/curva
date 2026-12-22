//! Timing of FilletEdge on a box, all 12 edges, radius 1, split into the parts of
//! `Body::blended`: the record of the unplaced body, the blend itself, and the body made from the
//! result. Ignored by default, run it in a release build on its own:
//!
//! `cargo test -p curva-kernel --release fillet_timing -- --ignored --nocapture`

#[cfg(test)]
mod timing {
    use crate::Body;
    use solidcore_ops::{Blend, BlendOptions, Corners, Turn, blend_ordered};
    use std::time::{Duration, Instant};

    const RUNS: u32 = 5;

    fn mean(times: &[Duration]) -> f64 {
        times.iter().map(Duration::as_secs_f64).sum::<f64>() * 1000.0 / times.len() as f64
    }

    #[test]
    #[ignore = "timing, run by hand in a release build"]
    fn fillet_timing_box_all_edges() {
        let cube = Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap();
        let edges: Vec<usize> = cube.mesh().unwrap().edge_ids.clone();
        assert_eq!(edges.len(), 12, "a box has 12 edges");

        let (mut record_t, mut blend_t, mut made_t, mut whole_t) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());

        // one untimed run first, so caches and allocators are warm
        for run in 0..=RUNS {
            // the record of the unplaced body, as `blended` takes it
            let t = Instant::now();
            let unplaced = cube.unplaced_engine_body().unwrap();
            let (_, order) = unplaced.to_record().unwrap();
            let record = t.elapsed();

            // the blend: the same call `blended` makes for a round
            let t = Instant::now();
            blend_ordered(
                &unplaced,
                &order,
                Blend::Round,
                &edges,
                &[1.0],
                &[],
                Corners::Filled,
                BlendOptions {
                    turn: Turn::Mitre,
                    ..BlendOptions::default()
                },
            )
            .unwrap();
            let blend = t.elapsed();

            // the body made from the result, which `blended` ends with
            let t = Instant::now();
            let _made = Body::made(&unplaced).unwrap();
            let made = t.elapsed();

            // the whole `blended` call, for the total
            let t = Instant::now();
            let _whole = cube.blended(&edges, 1.0, false).unwrap();
            let whole = t.elapsed();

            if run > 0 {
                record_t.push(record);
                blend_t.push(blend);
                made_t.push(made);
                whole_t.push(whole);
            }
        }

        println!(
            "fillet timing, box 10 mm, 12 edges, r = 1, mean of {RUNS} runs:\n  \
             record (unplaced to_record):  {:9.2} ms\n  \
             blend (blend_ordered):        {:9.2} ms\n  \
             made (Body::made):            {:9.2} ms\n  \
             whole (Body::blended):        {:9.2} ms",
            mean(&record_t),
            mean(&blend_t),
            mean(&made_t),
            mean(&whole_t),
        );
    }
}
