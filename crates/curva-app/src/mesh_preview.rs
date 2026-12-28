//! What the mesh panel's settings would make, worked out away from the frame (#407; spec
//! `docs/specs/export-formats.md` §2.3): the numbers under its slider and, with Preview on, the
//! mesh's edges over the model in every viewport. Nothing is added to the model or the undo list.
//!
//! One mesh is worked out at a time. While it is, changed settings wait, each change replacing the
//! last, so the newest win and a dragged slider never queues up work.

use crate::*;
use curva_document::meshing::{MeshNumbers, mesh_state_objects};
use curva_mesh::MeshSettings;
use std::sync::mpsc;

/// What the panel asks for: these objects meshed with these settings.
#[derive(Clone)]
pub(crate) struct Asked {
    pub(crate) state: State,
    pub(crate) ids: Vec<u64>,
    pub(crate) settings: MeshSettings,
    /// Whether the edges are wanted, as well as the numbers.
    pub(crate) edges: bool,
    /// What the scene's positions are measured from.
    pub(crate) origin: Point,
}

impl Asked {
    /// Whether what `self` gives also answers `other`.
    fn answers(&self, other: &Self) -> bool {
        self.settings == other.settings
            && self.ids == other.ids
            && self.state.same_as(&other.state)
            && (!other.edges || (self.edges && self.origin == other.origin))
    }
}

/// What was made, and what for.
struct Made {
    asked: Asked,
    numbers: MeshNumbers,
    edges: Arc<Vec<curva_viewport::Vertex>>,
}

/// The mesh panel's work.
#[derive(Default)]
pub(crate) struct MeshPreview {
    /// The latest mesh made, shown until a newer one is ready.
    made: Option<Made>,
    /// The mesh being worked out, and where it comes.
    running: Option<(Asked, mpsc::Receiver<Made>)>,
}

impl MeshPreview {
    /// Asks for `asked`, and takes what is ready. Starts working it out unless it is made or on
    /// its way; `wake` is called when a mesh is ready, to draw another frame.
    pub(crate) fn ask(&mut self, asked: &Asked, wake: impl FnOnce() + Send + 'static) {
        if let Some((_, ready)) = &self.running {
            match ready.try_recv() {
                Ok(made) => {
                    self.made = Some(made);
                    self.running = None;
                }
                Err(mpsc::TryRecvError::Empty) => return,
                // Its thread ended without an answer; asked for again below.
                Err(mpsc::TryRecvError::Disconnected) => self.running = None,
            }
        }
        if self.is_current(asked) {
            return;
        }
        let (send, ready) = mpsc::channel();
        let wanted = asked.clone();
        std::thread::spawn(move || {
            // The panel may have closed meanwhile; then nobody waits for it.
            let _ = send.send(make(wanted));
            wake();
        });
        self.running = Some((asked.clone(), ready));
    }

    /// Whether what is shown is what `asked` gives.
    pub(crate) fn is_current(&self, asked: &Asked) -> bool {
        self.made.as_ref().is_some_and(|m| m.asked.answers(asked))
    }

    /// The latest numbers; `None` until the first are ready.
    pub(crate) fn numbers(&self) -> Option<MeshNumbers> {
        self.made.as_ref().map(|made| made.numbers)
    }

    /// The edges to draw over the model, if there are any, measured from `origin`.
    pub(crate) fn edges(&self, origin: Point) -> Option<&Arc<Vec<curva_viewport::Vertex>>> {
        let made = self.made.as_ref()?;
        (made.asked.edges && made.asked.origin == origin && !made.edges.is_empty())
            .then_some(&made.edges)
    }
}

/// `lines`, a command's own preview, with the panel's mesh edges. Nearly always only one of them
/// is there, and then nothing is copied.
pub(crate) fn with_edges(
    lines: Vec<curva_viewport::Vertex>,
    edges: Option<&Arc<Vec<curva_viewport::Vertex>>>,
) -> Arc<Vec<curva_viewport::Vertex>> {
    match edges {
        Some(edges) if lines.is_empty() => Arc::clone(edges),
        Some(edges) => Arc::new(lines.into_iter().chain(edges.iter().copied()).collect()),
        None => Arc::new(lines),
    }
}

/// Meshes the objects asked for, and works out the edges if they are wanted.
fn make(asked: Asked) -> Made {
    let (meshes, numbers) = mesh_state_objects(&asked.state, &asked.ids, &asked.settings);
    let edges = if asked.edges {
        meshes
            .iter()
            .flat_map(|(_, _, mesh)| {
                curva_viewport::mesh_preview_lines(mesh, numbers.strays, asked.origin)
            })
            .collect()
    } else {
        Vec::new()
    };
    Made {
        asked,
        numbers,
        edges: Arc::new(edges),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_kit;

    fn asked(doc: &Document, density: f64, edges: bool) -> Asked {
        Asked {
            state: doc.state().clone(),
            ids: doc.state().objects.iter().map(|o| o.id).collect(),
            settings: MeshSettings {
                density,
                ..MeshSettings::default()
            },
            edges,
            origin: [0.0; 3],
        }
    }

    fn sphere() -> Document {
        let mut doc = Document::default();
        doc.add_body(curva_kernel::Body::sphere([0.0; 3], 10.0).unwrap());
        doc
    }

    /// Asks until `wanted` is made, as frames do.
    fn until_made(preview: &mut MeshPreview, wanted: &Asked) {
        for _ in 0..3000 {
            preview.ask(wanted, || {});
            if preview.is_current(wanted) {
                return;
            }
            std::thread::sleep(ui_kit::POLL_SLOW);
        }
        panic!("the mesh never came");
    }

    #[test]
    fn the_newest_settings_win_and_those_passed_by_are_never_made() {
        let doc = sphere();
        let [first, passed, last] = [0.1, 0.2, 0.9].map(|d| asked(&doc, d, true));
        let mut preview = MeshPreview::default();
        // The first is being worked out, its answer still to come.
        let (send, ready) = mpsc::channel();
        preview.running = Some((first.clone(), ready));
        // The slider moves on meanwhile: nothing else starts.
        for wanted in [&passed, &last] {
            preview.ask(wanted, || {});
            assert!(preview.running.as_ref().unwrap().0.answers(&first));
            assert!(preview.numbers().is_none());
        }
        // It comes, and shows until the newest is made, which is started next.
        send.send(make(first.clone())).unwrap();
        preview.ask(&last, || {});
        assert!(preview.is_current(&first));
        assert!(preview.running.as_ref().unwrap().0.answers(&last));
        until_made(&mut preview, &last);
        let edges = preview.edges([0.0; 3]).unwrap();
        assert!(edges.len() > 100, "{} ends", edges.len());
        assert!(
            preview.edges([1000.0, 0.0, 0.0]).is_none(),
            "another origin"
        );
    }

    #[test]
    fn edges_already_made_answer_for_the_numbers_alone() {
        let doc = sphere();
        let mut preview = MeshPreview::default();
        let both = asked(&doc, 0.3, true);
        until_made(&mut preview, &both);
        assert!(preview.is_current(&asked(&doc, 0.3, false)));
        let numbers = asked(&doc, 0.5, false);
        until_made(&mut preview, &numbers);
        assert!(preview.edges([0.0; 3]).is_none(), "Preview is off");
        assert!(!preview.is_current(&asked(&doc, 0.5, true)));
    }

    #[test]
    fn a_commands_preview_and_the_meshs_edges_draw_together() {
        let end = curva_viewport::ghost_lines(
            &[Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap()],
            [0.0; 3],
        );
        let edges = Arc::new(end.clone());
        assert!(Arc::ptr_eq(&with_edges(Vec::new(), Some(&edges)), &edges));
        assert_eq!(with_edges(end.clone(), Some(&edges)).len(), 2 * end.len());
        assert_eq!(with_edges(end.clone(), None).len(), end.len());
    }
}
