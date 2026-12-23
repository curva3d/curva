//! The volume of a built object, worked out once for each built copy and kept. The work runs on a
//! thread of its own, so the Properties panel never works a volume out on the drawing thread: it
//! asks, and shows that it is working it out until the answer comes.

use crate::blocks::BlockDefinition;
use curva_kernel::Body;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

/// How many answers the cache keeps before it drops the ones no definition still has.
const TIDY_AT: usize = 2000;

/// The volume of a built copy, in the model's unit cubed: the sum of its bodies' volumes, or
/// `None` when one cannot be worked out. Other shapes in it, such as curves, add nothing.
pub fn definition_volume(definition: &BlockDefinition) -> Option<f64> {
    let bodies: Vec<&Body> = definition
        .objects
        .iter()
        .filter_map(|o| o.shape.body())
        .collect();
    bodies
        .iter()
        .try_fold(0.0, |sum, body| body.volume().ok().map(|v| sum + v))
}

/// What the volume of a built copy is at the moment it is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Volume {
    /// Still being worked out.
    Working,
    /// Worked out, in the model's unit cubed.
    Ready(f64),
    /// No volume: a body could not be measured.
    Unknown,
}

/// Volumes of built copies, kept by definition id. A copy's definition does not change once it is
/// made, and a changed object gets a new one, so a volume stays right until the shape changes.
#[derive(Default)]
pub struct VolumeCache {
    done: HashMap<u64, Option<f64>>,
    pending: HashMap<u64, Receiver<Option<f64>>>,
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl VolumeCache {
    /// Sets what is called when an answer comes back, so that the window can paint it. Without it
    /// the window would only show the answer once the mouse moved.
    pub fn on_ready(&mut self, wake: impl Fn() + Send + Sync + 'static) {
        self.waker = Some(Arc::new(wake));
    }

    /// The volume of a built copy. The first ask starts the work on a thread of its own and says
    /// `Working`; later asks say so until it is done, then give the answer.
    pub fn volume(&mut self, definition: &BlockDefinition) -> Volume {
        self.poll();
        if let Some(answer) = self.done.get(&definition.id) {
            return answer.map_or(Volume::Unknown, Volume::Ready);
        }
        if !self.pending.contains_key(&definition.id) {
            let bodies: Vec<Body> = definition
                .objects
                .iter()
                .filter_map(|o| o.shape.body().cloned())
                .collect();
            let (sender, receiver) = channel();
            let wake = self.waker.clone();
            thread::spawn(move || {
                let answer = bodies
                    .iter()
                    .try_fold(0.0, |sum, body| body.volume().ok().map(|v| sum + v));
                // The asker may have gone; then nobody needs the answer.
                let _ = sender.send(answer);
                if let Some(wake) = wake {
                    wake();
                }
            });
            self.pending.insert(definition.id, receiver);
        }
        Volume::Working
    }

    /// Takes in the answers that have come back from the threads.
    pub fn poll(&mut self) {
        let done = &mut self.done;
        self.pending
            .retain(|id, receiver| match receiver.try_recv() {
                Ok(answer) => {
                    done.insert(*id, answer);
                    false
                }
                Err(TryRecvError::Empty) => true,
                Err(TryRecvError::Disconnected) => {
                    done.insert(*id, None);
                    false
                }
            });
    }

    /// Drops the answers of definitions that no longer exist, once there are many of them. `live`
    /// holds the ids of the definitions the document still has.
    pub fn tidy(&mut self, live: &[u64]) {
        if self.done.len() < TIDY_AT {
            return;
        }
        self.done.retain(|id, _| live.contains(id));
    }

    /// The number of answers kept.
    pub fn len(&self) -> usize {
        self.done.len()
    }

    /// Whether no answer is kept.
    pub fn is_empty(&self) -> bool {
        self.done.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::Object;
    use crate::shape::Shape;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn definition_of(id: u64, bodies: Vec<Body>) -> BlockDefinition {
        BlockDefinition {
            id,
            name: "test".into(),
            objects: bodies
                .into_iter()
                .enumerate()
                .map(|(i, b)| Object::plain(i as u64 + 1, Shape::Body(b), 0))
                .collect(),
            linked: None,
            opo: None,
            description: String::new(),
            plan: None,
        }
    }

    fn wait(cache: &mut VolumeCache, definition: &BlockDefinition) -> Volume {
        let mut answer = cache.volume(definition);
        for _ in 0..5000 {
            if answer != Volume::Working {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(1));
            answer = cache.volume(definition);
        }
        answer
    }

    #[test]
    fn a_definitions_volume_is_the_sum_of_its_bodies() {
        let a = Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).expect("a box");
        let b = Body::cuboid([0.0; 3], [2000.0, 1000.0, 1000.0]).expect("a box");
        let v = definition_volume(&definition_of(1, vec![a, b])).expect("measured");
        assert!((v - 3.0e9).abs() < 1.0, "{v}");
    }

    #[test]
    fn a_metre_model_volume_is_in_metres_cubed_not_millimetres() {
        // A 5 m x 0.23 m x 2.7 m wall in a metre model: 3.105 m³, the same unit as the model.
        let wall = Body::cuboid([0.0; 3], [5.0, 0.23, 2.7]).expect("a box");
        let definition = definition_of(2, vec![wall]);
        let v = definition_volume(&definition).expect("measured");
        assert!((v - 3.105).abs() < 1e-9, "{v}");
    }

    #[test]
    fn the_cache_says_working_then_gives_the_volume_and_wakes_the_window() {
        let box_ = Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).expect("a box");
        let definition = definition_of(3, vec![box_]);
        let woke = Arc::new(AtomicBool::new(false));
        let mut cache = VolumeCache::default();
        let flag = Arc::clone(&woke);
        cache.on_ready(move || flag.store(true, Ordering::SeqCst));
        assert_eq!(cache.volume(&definition), Volume::Working);
        match wait(&mut cache, &definition) {
            Volume::Ready(v) => assert!((v - 1.0e9).abs() < 1.0, "{v}"),
            other => panic!("{other:?}"),
        }
        assert!(woke.load(Ordering::SeqCst), "the window is woken");
    }

    #[test]
    fn tidy_drops_answers_of_gone_definitions_only_once_there_are_many() {
        let mut cache = VolumeCache::default();
        for id in 0..(TIDY_AT as u64 + 5) {
            cache.done.insert(id, Some(1.0));
        }
        cache.tidy(&[1, 2]);
        assert_eq!(cache.len(), 2, "kept the live ones");
        let mut small = VolumeCache::default();
        small.done.insert(9, Some(1.0));
        small.tidy(&[]);
        assert_eq!(small.len(), 1, "a few answers are kept whatever is live");
    }
}
