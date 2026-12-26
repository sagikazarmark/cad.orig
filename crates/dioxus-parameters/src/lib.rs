//! Runtime Schemaform editor and typed occurrence controls.
mod definition;
mod live;
pub mod placement;
pub use definition::FormModel;
pub use live::{DescriptorForm, Draft, DraftId, Findings, ParameterForm, Validity};
/// Keep the kit's fallback binding alive for one mount. In dioxus-field
/// 0.9.0 the standalone fallback allocates scope-owned callbacks on every
/// render. Controlled selects still read their owner's `value`.
pub fn use_select_binding<T: 'static>(default: Option<T>) -> dioxus_field::Binding<Option<T>> {
    let value = dioxus::prelude::use_signal(|| default);
    dioxus::prelude::use_hook(|| value.into())
}
