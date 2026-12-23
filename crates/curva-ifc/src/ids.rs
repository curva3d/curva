//! The numbers of the GlobalIds: one counter per export, and one id for each object of a document.

use crate::guid;

/// Numbers for the 22-character GlobalIds, one per rooted entity.
#[derive(Default)]
pub(crate) struct Ids {
    pub(crate) next: u64,
    /// The document the objects are in: its id, which every object id is made with.
    pub(crate) document: String,
}

impl Ids {
    /// The ids of the objects of one document: the document id is part of each object's id.
    pub(crate) fn for_document(document: &str) -> Self {
        Self {
            next: 0,
            document: document.to_owned(),
        }
    }
}

/// The GlobalId of object `id` in the document `document`. Hashed with FNV-1a, which gives the same
/// bytes on every toolchain, so an object keeps its id across builds: 128 bits, from both halves.
fn object_guid(document: &str, id: u64) -> String {
    fn fnv(bytes: impl Iterator<Item = u8>, seed: u64) -> u64 {
        bytes.fold(0xcbf2_9ce4_8422_2325 ^ seed, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
    }
    let bytes = |part: u8| {
        document
            .bytes()
            .chain(id.to_le_bytes())
            .chain(std::iter::once(part))
    };
    let high = fnv(bytes(0), 0);
    let low = fnv(bytes(1), 0x9E37_79B9_7F4A_7C15);
    guid::encode((u128::from(high) << 64) | u128::from(low))
}

impl Ids {
    /// The GlobalId of the product made from document object `object`. The same object gives the
    /// same id in every export; a copy is another object, so it gets another. Without an object, the
    /// counter gives the id. Object ids have bit 63 set, so they never meet a counter id.
    pub(crate) fn of_object(&mut self, object: Option<u64>) -> String {
        match object {
            Some(id) => object_guid(&self.document, id),
            None => self.next(),
        }
    }

    pub(crate) fn next(&mut self) -> String {
        self.next += 1;
        guid(self.next)
    }
}
