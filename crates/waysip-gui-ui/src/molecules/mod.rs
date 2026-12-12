//! The overlay's parts, put together from atoms: a frame of the selection and the output
//! panel. They draw on a [`crate::Canvas`] in the order the look depends on: the context's
//! operator carries from one part to the next (the selection replaces the backdrop's
//! pixels rather than blending).

pub mod panel;
pub mod selection;
pub mod sprite;
