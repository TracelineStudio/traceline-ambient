//! What happens on one step: a short list of events, fixed in size so that
//! filling it in the audio path allocates nothing.

/// The most events one step may hold; any beyond are dropped.
pub(crate) const ROOM: usize = 32;

pub(crate) struct Events<E> {
    list: [Option<E>; ROOM],
    len: usize,
}

impl<E: Copy> Events<E> {
    pub(crate) fn new() -> Self {
        Self {
            list: [None; ROOM],
            len: 0,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.len = 0;
    }

    pub(crate) fn push(&mut self, event: E) {
        if let Some(slot) = self.list.get_mut(self.len) {
            *slot = Some(event);
            self.len += 1;
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &E> {
        self.list[..self.len].iter().flatten()
    }
}
