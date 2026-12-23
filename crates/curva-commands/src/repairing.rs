//! Healing the solids a file was read with quickly (#476), on every core in the background, with
//! the command bar showing how far along it is; healed solids take their places in groups.

use curva_document::progress::Job;
use curva_document::{Document, Repair};
use curva_kernel::Body;
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long healed solids are held so that they take their places together. Every change to the
/// model draws it again, seconds of work on a large file, so placing each solid as it came kept
/// Curva redrawing for as long as healing ran (#1190).
const PLACE_EVERY: Duration = Duration::from_secs(15);

/// Repairs running in the background.
pub(crate) struct Repairing {
    /// The job the command bar shows; dropping it ends the listing.
    job: Job,
    /// Each healed solid as it comes, with the faces it replaces.
    healed: Receiver<(usize, Option<Body>)>,
    /// The repairs no worker has taken yet.
    queue: Arc<Mutex<Vec<(usize, Repair)>>>,
    /// Kept until every worker has started, so the channel stays open for those that start later.
    send: Option<Sender<(usize, Option<Body>)>>,
    /// Workers started so far.
    started: usize,
    /// Workers once the model is shown: every core but one.
    all: usize,
    /// Healed solids held until their group is placed.
    ready: Vec<(usize, Body)>,
    /// Repairs not yet heard from; at none the last group is placed at once.
    awaited: usize,
    /// When the last group was placed.
    placed: Instant,
    /// The time between groups: [`PLACE_EVERY`].
    every: Duration,
}

impl Repairing {
    /// Starts `repairs` on half the cores, at least one: healing competes with the meshing the
    /// opening waits for (#1190). The rest of the cores join once the model is shown.
    pub(crate) fn start(repairs: Vec<(usize, Repair)>) -> Self {
        let job = Job::start("job.repair", Vec::new());
        job.step("job.step.repair", Vec::new(), repairs.len());
        let awaited = repairs.len();
        let queue = Arc::new(Mutex::new(repairs));
        let (send, healed) = std::sync::mpsc::channel();
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let mut repairing = Self {
            job,
            healed,
            queue,
            send: Some(send),
            started: 0,
            all: cores.saturating_sub(1).max(1),
            ready: Vec::new(),
            awaited,
            placed: Instant::now(),
            every: PLACE_EVERY,
        };
        repairing.spawn_to((cores / 2).max(1));
        repairing
    }

    /// Starts workers until there are `count` in all.
    fn spawn_to(&mut self, count: usize) {
        if let Some(send) = &self.send {
            for _ in self.started..count {
                let (queue, send, job) = (Arc::clone(&self.queue), send.clone(), self.job.clone());
                // Each on an engine of its own: on the shared one they wait on one another (#476).
                std::thread::spawn(move || {
                    curva_kernel::parallel::on_own_engine(|| {
                        loop {
                            if job.stopping() {
                                return;
                            }
                            let next = queue.lock().ok().and_then(|mut q| q.pop());
                            let Some((faces, repair)) = next else {
                                return;
                            };
                            let body = repair();
                            // Its drawing mesh and exact edge curves are made here, before it is
                            // sent, so the placed copy has them ready when the interface places it
                            // (#1190, #1350). Errors are left to the interface.
                            if let Some(body) = &body {
                                let _ = body.shared_mesh();
                                let _ = body.is_solid();
                                let _ = body.edge_curves();
                            }
                            job.one_done();
                            if send.send((faces, body)).is_err() {
                                return;
                            }
                        }
                    });
                });
            }
        }
        self.started = self.started.max(count);
    }

    /// Once the model is shown, the rest of the cores heal too, and the channel is left to close
    /// when the last of them is done (#1190).
    fn top_up(&mut self) {
        if self.send.is_some()
            && curva_document::OPENING_SHOWN.load(std::sync::atomic::Ordering::SeqCst)
        {
            self.spawn_to(self.all);
            self.send = None;
        }
    }

    /// Takes in the solids healed since the last call, and puts them in their places when their
    /// group is due or none is still awaited; `hold` keeps them waiting while a command is under
    /// way, since each placement draws the whole model again (#1350). Returns whether healing is
    /// still going or a group still waits to be placed.
    pub(crate) fn collect(&mut self, doc: &mut Document, hold: bool) -> bool {
        self.top_up();
        let going = loop {
            match self.healed.try_recv() {
                Ok((faces, body)) => {
                    self.awaited = self.awaited.saturating_sub(1);
                    self.ready.extend(body.map(|body| (faces, body)));
                }
                Err(TryRecvError::Empty) => break true,
                Err(TryRecvError::Disconnected) => break false,
            }
        };
        if !hold && (!going || self.awaited == 0 || self.placed.elapsed() >= self.every) {
            self.placed = Instant::now();
            for (faces, body) in self.ready.drain(..) {
                doc.apply_repair(faces, &body);
            }
        }
        going || !self.ready.is_empty()
    }

    /// Stops the repairs still waiting; the solids keep their quick readings.
    pub(crate) fn stop(&self) {
        self.job.stop();
    }

    /// Whether a healed group waits to be placed, none still being healed.
    #[cfg(test)]
    pub(crate) fn holding(&self) -> bool {
        self.awaited == 0 && !self.ready.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repairs_run_in_the_background_and_take_their_places() {
        let mut doc = Document::default();
        let quick = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        doc.add_body(quick.clone());
        let healed = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        let healed_key = healed.faces_key();
        doc.queue_repair(&quick, Box::new(move || Some(healed)));
        let mut repairing = Repairing::start(doc.take_repairs());
        for _ in 0..2000 {
            if !repairing.collect(&mut doc, false) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let body = doc.state().objects[0].shape.body().unwrap();
        assert_eq!(body.faces_key(), healed_key);
    }

    #[test]
    fn healed_solids_wait_for_their_group_so_the_model_is_not_drawn_for_each() {
        let mut doc = Document::default();
        let slow = Body::cuboid([0.0; 3], [2.0, 1.0, 1.0]).unwrap();
        let fast = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        doc.add_body(fast.clone());
        doc.add_body(slow.clone());
        let healed = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        let healed_key = healed.faces_key();
        // The last queued is taken first, so the one that waits goes in first.
        let (release, held) = std::sync::mpsc::channel::<()>();
        doc.queue_repair(
            &slow,
            Box::new(move || {
                let _ = held.recv();
                None
            }),
        );
        doc.queue_repair(&fast, Box::new(move || Some(healed)));
        let mut repairing = Repairing::start(doc.take_repairs());
        repairing.every = Duration::from_secs(3600);
        let placed = |doc: &Document| doc.state().objects[0].shape.body().unwrap().faces_key();
        for _ in 0..2000 {
            assert!(repairing.collect(&mut doc, false));
            if !repairing.ready.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(placed(&doc), fast.faces_key(), "held for its group");
        repairing.every = Duration::ZERO;
        assert!(
            repairing.collect(&mut doc, false),
            "one is still being healed"
        );
        assert_eq!(placed(&doc), healed_key, "placed when the group is due");
        drop(release);
    }

    #[test]
    fn a_kept_quick_reading_is_not_healed_again() {
        let mut doc = Document::default();
        let quick = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        doc.add_body(quick.clone());
        let key = quick.faces_key();
        let runs = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = std::sync::Arc::clone(&runs);
        // Healing gives nothing: the quick reading is kept (#1222).
        doc.queue_repair(
            &quick,
            Box::new(move || {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                None
            }),
        );
        let mut repairing = Repairing::start(doc.take_repairs());
        for _ in 0..2000 {
            if !repairing.collect(&mut doc, false) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        repairing.collect(&mut doc, false);
        assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(!doc.has_repairs());
        let body = doc.state().objects[0].shape.body().unwrap();
        assert_eq!(body.faces_key(), key);
    }

    #[test]
    fn a_healed_solid_is_placed_with_its_mesh_already_made() {
        let mut doc = Document::default();
        let quick = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        doc.add_body(quick.clone());
        let healed = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        let kept = healed.clone();
        doc.queue_repair(&quick, Box::new(move || Some(healed)));
        let mut repairing = Repairing::start(doc.take_repairs());
        for _ in 0..2000 {
            if !repairing.collect(&mut doc, false) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let placed = doc.state().objects[0].shape.body().unwrap();
        let made = kept.shared_mesh().unwrap();
        let shared = placed.shared_mesh().unwrap();
        assert!(Arc::ptr_eq(&made, &shared));
    }

    #[test]
    fn a_healed_solid_is_placed_with_its_edges_already_made() {
        let mut doc = Document::default();
        let quick = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        doc.add_body(quick.clone());
        let healed = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        let kept = healed.clone();
        assert!(!kept.edges_are_made());
        doc.queue_repair(&quick, Box::new(move || Some(healed)));
        let mut repairing = Repairing::start(doc.take_repairs());
        for _ in 0..2000 {
            if !repairing.collect(&mut doc, false) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let placed = doc.state().objects[0].shape.body().unwrap();
        assert!(placed.edges_are_made());
        assert!(kept.edges_are_made());
    }

    #[test]
    fn half_the_cores_heal_until_the_model_is_shown() {
        let mut doc = Document::default();
        let quick = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        doc.add_body(quick.clone());
        doc.queue_repair(&quick, Box::new(|| None));
        let mut repairing = Repairing::start(doc.take_repairs());
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        assert_eq!(repairing.started, (cores / 2).max(1));
        repairing.top_up();
        assert_eq!(repairing.started, (cores / 2).max(1));
    }

    #[test]
    fn healed_solids_wait_while_a_command_is_under_way() {
        let mut doc = Document::default();
        let quick = Body::cuboid([0.0; 3], [2.0, 1.0, 1.0]).unwrap();
        doc.add_body(quick.clone());
        let healed = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        let healed_key = healed.faces_key();
        doc.queue_repair(&quick, Box::new(move || Some(healed)));
        let mut repairing = Repairing::start(doc.take_repairs());
        // Every worker is done once its repair is sent; the model is not "shown" in a test, so
        // close the channel the way the interface does.
        repairing.send = None;
        let placed = |doc: &Document| doc.state().objects[0].shape.body().unwrap().faces_key();
        for _ in 0..2000 {
            assert!(repairing.collect(&mut doc, true), "waits to be placed");
            if repairing.awaited == 0 && !repairing.ready.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            placed(&doc),
            quick.faces_key(),
            "held back while the command runs"
        );
        assert!(
            !repairing.collect(&mut doc, false),
            "placed, and nothing left, once the command is over"
        );
        assert_eq!(placed(&doc), healed_key, "in its place");
    }
}
