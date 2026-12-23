//! The volume of a built object, worked out once for each built copy and kept. The work runs on a
//! thread of its own, so the Properties panel never works a volume out on the drawing thread: it
//! asks, and shows that it is working it out until the answer comes.

use crate::blocks::BlockDefinition;
use curva_kernel::Body;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

/// The volume of a built copy: the sum of its bodies' volumes, or `None` when one cannot be worked
/// out. Other shapes in it, such as curves, add nothing.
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
    /// Worked out, in cubic model units.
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
}

impl VolumeCache {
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
            thread::spawn(move || {
                let answer = bodies
                    .iter()
                    .try_fold(0.0, |sum, body| body.volume().ok().map(|v| sum + v));
                // The asker may have gone; then nobody needs the answer.
                let _ = sender.send(answer);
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object::Object;
    use crate::shape::Shape;

    fn definition_of(bodies: Vec<Body>) -> BlockDefinition {
        BlockDefinition {
            id: 7,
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

    #[test]
    fn a_definitions_volume_is_the_sum_of_its_bodies() {
        let a = Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).expect("a box");
        let b = Body::cuboid([0.0; 3], [2000.0, 1000.0, 1000.0]).expect("a box");
        let v = definition_volume(&definition_of(vec![a, b])).expect("measured");
        assert!((v - 3.0e9).abs() < 1.0, "{v}");
    }

    #[test]
    fn the_cache_says_working_and_then_gives_the_volume_once() {
        let box_ = Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).expect("a box");
        let definition = definition_of(vec![box_]);
        let mut cache = VolumeCache::default();
        assert_eq!(cache.volume(&definition), Volume::Working);
        let mut answer = Volume::Working;
        for _ in 0..2000 {
            thread::sleep(std::time::Duration::from_millis(1));
            answer = cache.volume(&definition);
            if answer != Volume::Working {
                break;
            }
        }
        match answer {
            Volume::Ready(v) => assert!((v - 1.0e9).abs() < 1.0, "{v}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            cache.volume(&definition),
            answer,
            "kept, not worked out again"
        );
    }
}
