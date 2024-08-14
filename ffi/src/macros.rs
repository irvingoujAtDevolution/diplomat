#[macro_export]
macro_rules! consume {
    ($optional:ident) => {
        $optional.0.take().ok_or_else(|| IronVncErrorKind::Consumed)?
    };
}

#[macro_export]
macro_rules! borrow {
    ($optional:ident) => {
        $optional.0.as_ref().ok_or_else(|| IronVncErrorKind::Consumed)?
    };
}
