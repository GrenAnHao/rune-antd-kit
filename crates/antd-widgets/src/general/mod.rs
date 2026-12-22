//! Ant Design `General` category (`Button`, `FloatButton`, `Typography`, `AntIcon`).

pub mod button;
pub mod float_button;
pub mod typography;
pub mod typography_edit;

pub use button::{
    Button, ButtonColor, ButtonGroup, ButtonPart, ButtonShape, ButtonType, ButtonVariant,
};
pub use float_button::{
    FloatButton, FloatButtonGroup, FloatButtonPart, FloatButtonPlacement, FloatButtonShape,
    FloatButtonType, FloatGroupTrigger,
};
pub use typography::{
    ActionPlacement, EditTrigger, Link, Paragraph, Text, TextType, Title, TypographyEditable,
    TypographyPart,
};

#[cfg(test)]
mod tests;
