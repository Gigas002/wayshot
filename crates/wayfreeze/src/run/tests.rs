use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

use super::exit_code;

#[test]
fn exit_codes_pass_through_and_signals_become_128_plus() {
    // A wait status: the code in the high byte, a signal in the low bits.
    assert_eq!(exit_code(ExitStatus::from_raw(0)), 0);
    assert_eq!(exit_code(ExitStatus::from_raw(3 << 8)), 3);
    assert_eq!(exit_code(ExitStatus::from_raw(15)), 128 + 15);
}
