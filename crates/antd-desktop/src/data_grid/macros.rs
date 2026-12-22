//! Shared builder-setter macros for data-grid definitions.

macro_rules! bool_setters {
    ($($name:ident),* $(,)?) => {
        $(pub fn $name(mut self, value: bool) -> Self { self.$name = value; self })*
    };
}

macro_rules! option_setters {
    ($($name:ident : $ty:ty),* $(,)?) => {
        $(pub fn $name(mut self, value: $ty) -> Self { self.$name = Some(value); self })*
    };
}

macro_rules! into_option_setters {
    ($($name:ident : $ty:ty),* $(,)?) => {
        $(pub fn $name(mut self, value: impl Into<$ty>) -> Self { self.$name = Some(value.into()); self })*
    };
}

macro_rules! named_option_setters {
    ($($fn_name:ident => $field:ident : $ty:ty),* $(,)?) => {
        $(pub fn $fn_name(mut self, value: $ty) -> Self { self.$field = Some(value); self })*
    };
}
