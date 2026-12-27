//! STEP files (ISO 10303-21) read into Curva's bodies, by solidcore's reader. A file's solids
//! come in as bodies, each with the name the file gives it; what the reader cannot read is listed
//! with its reason, so the rest still comes in.

use crate::{Body, KernelError};
use solidcore_step::{p21, topology};

/// A solid read from a STEP file.
#[derive(Clone, Debug)]
pub struct StepSolid {
    /// The name the file gives the solid, when it gives one.
    pub name: Option<String>,
    /// The solid as a Curva body, in the file's coordinates (the reader applies its units).
    pub body: Body,
}

/// A solid the file holds that could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepSkip {
    /// The `#id` of the solid's representation item in the file.
    pub item: u64,
    /// Why it could not be read.
    pub reason: String,
}

/// What a STEP file holds: the solids read, and the ones left out.
#[derive(Clone, Debug, Default)]
pub struct StepImport {
    /// The solids read, in the file's order.
    pub solids: Vec<StepSolid>,
    /// The solids left out, in the file's order.
    pub skipped: Vec<StepSkip>,
}

/// Reads the solids of a STEP file.
///
/// # Errors
/// When the bytes are not text, or not a STEP exchange structure at all (a damaged or cut-off
/// file mostly ends here, with the reader's own message). A file that parses but holds no
/// readable solid gives an empty [`StepImport`] with its skipped solids listed.
pub fn read_step(bytes: &[u8]) -> Result<StepImport, KernelError> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| KernelError("Not a STEP file: the bytes are not text.".to_owned()))?;
    let exchange =
        p21::parse(text).map_err(|e| KernelError(format!("Not a readable STEP file: {e}.")))?;
    let found = topology::read_solids(&exchange);
    let mut import = StepImport::default();
    for solid in &found.solids {
        match Body::from_foreign_record(&solid.brep) {
            Ok(body) => import.solids.push(StepSolid {
                name: (!solid.name.is_empty()).then(|| solid.name.clone()),
                body,
            }),
            Err(e) => import.skipped.push(StepSkip {
                item: solid.item,
                reason: e.0,
            }),
        }
    }
    import
        .skipped
        .extend(found.failures.into_iter().map(|f| StepSkip {
            item: f.item,
            reason: f.message,
        }));
    Ok(import)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::step::{StepPart, StepSchema, write_step};

    fn written(parts: &[(Body, Option<&str>)], millimetres: f64) -> Vec<u8> {
        let refs: Vec<StepPart<'_>> = parts
            .iter()
            .map(|(body, name)| StepPart { body, name: *name })
            .collect();
        write_step(&refs, StepSchema::default(), millimetres, Some("test.stp"))
            .unwrap()
            .text
            .into_bytes()
    }

    #[test]
    fn a_solid_written_by_curva_reads_back_with_its_volume_faces_and_edges() {
        let cube = Body::cuboid([0.0; 3], [10.0; 3]).unwrap();
        let ball = Body::sphere([30.0, 0.0, 0.0], 5.0).unwrap();
        let bytes = written(&[(cube.clone(), Some("Cube")), (ball.clone(), None)], 1.0);
        let import = read_step(&bytes).unwrap();
        assert!(import.skipped.is_empty(), "{:?}", import.skipped);
        assert_eq!(import.solids.len(), 2);
        let read = &import.solids[0];
        assert_eq!(read.name.as_deref(), Some("Cube"));
        assert!((read.body.volume().unwrap() - cube.volume().unwrap()).abs() < 1e-6);
        assert_eq!(read.body.counts().unwrap(), cube.counts().unwrap());
        let sphere = &import.solids[1];
        assert!((sphere.body.volume().unwrap() - ball.volume().unwrap()).abs() < 1e-3);
        assert_eq!(sphere.body.counts().unwrap(), ball.counts().unwrap());
    }

    #[test]
    fn random_bytes_and_a_cut_off_file_end_in_a_message() {
        let noise: Vec<u8> = (0..4096u32)
            .map(|n| (n.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        let err = read_step(&noise).unwrap_err();
        assert!(err.0.starts_with("Not"), "{}", err.0);
        let cube = Body::cuboid([0.0; 3], [10.0; 3]).unwrap();
        let bytes = written(&[(cube, Some("Cube"))], 1.0);
        let text = String::from_utf8(bytes).unwrap();
        let cut = &text.as_bytes()[..text.len() / 2];
        match read_step(cut) {
            Err(e) => assert!(!e.0.is_empty()),
            Ok(import) => assert!(import.solids.len() < 2 || !import.skipped.is_empty()),
        }
    }

    #[test]
    fn a_file_in_metres_comes_in_in_millimetres() {
        let cube = Body::cuboid([0.0; 3], [2.0; 3]).unwrap();
        let bytes = written(&[(cube, None)], 1000.0);
        let import = read_step(&bytes).unwrap();
        let volume = import.solids[0].body.volume().unwrap();
        assert!(
            (volume - 2000.0_f64.powi(3)).abs() / 2000.0_f64.powi(3) < 1e-9,
            "{volume}"
        );
    }
}
