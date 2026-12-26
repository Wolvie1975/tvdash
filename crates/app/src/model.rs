//! Slint models filled from Rust.

use slint::{Model, ModelRc, VecModel};

/// Put `new` in the model. With the same number of items only the ones that changed are written, so
/// Slint keeps their elements (and a click or a text field that's busy in one).
pub fn update<T: Clone + PartialEq + 'static>(old: ModelRc<T>, new: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    if old.row_count() == new.len() {
        for (i, item) in new.into_iter().enumerate() {
            if old.row_data(i).as_ref() != Some(&item) {
                old.set_row_data(i, item);
            }
        }
    } else {
        set(ModelRc::new(VecModel::from(new)));
    }
}
