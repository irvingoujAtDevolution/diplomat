use ironvnc_core::assert_obj_safe;

mod security_exchange;
mod security_result;
mod version_exchange;
mod vnc_authentication;

use ironvnc_connector::{Sequence, State};

#[test]
fn state_is_object_safe() {
    assert_obj_safe!(State);
}

#[test]
fn sequence_is_object_safe() {
    assert_obj_safe!(Sequence);
}
