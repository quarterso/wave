//! Exit codes, the same numbers as `quarter_cli/exit_codes.py` in quarter-cli.
//! One number means one thing, whatever the command.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum ExitCode {
    /// 0: done, or everything was checked and nothing differs.
    Fine = 0,
    /// 1: something differs, or may; or some files were left alone.
    Different = 1,
    /// 2: an error, or refused; there is no result.
    Error = 2,
    /// 3: a condition that you set was met (tests --fail-on, lock --fail-on-risk).
    Condition = 3,
    /// 4: a plan is shown, and nothing was changed.
    Plan = 4,
    /// 5: nothing differs in what was checked, but something could not be checked.
    Unchecked = 5,
}

impl ExitCode {
    /// When two apply, the first of these wins: 2, 4, 3, 1, 5, 0.
    const PRECEDENCE: [ExitCode; 6] = [
        ExitCode::Error,
        ExitCode::Plan,
        ExitCode::Condition,
        ExitCode::Different,
        ExitCode::Unchecked,
        ExitCode::Fine,
    ];

    pub fn from_code(code: i32) -> Option<ExitCode> {
        Some(match code {
            0 => ExitCode::Fine,
            1 => ExitCode::Different,
            2 => ExitCode::Error,
            3 => ExitCode::Condition,
            4 => ExitCode::Plan,
            5 => ExitCode::Unchecked,
            _ => return None,
        })
    }

    pub fn code(self) -> i32 {
        self as i32
    }

    /// The code that wins when several apply. An empty list is Fine.
    pub fn combine(codes: &[ExitCode]) -> ExitCode {
        for c in Self::PRECEDENCE {
            if codes.contains(&c) {
                return c;
            }
        }
        ExitCode::Fine
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_match_the_python_table() {
        for n in 0..=5 {
            assert_eq!(ExitCode::from_code(n).unwrap().code(), n);
        }
        assert_eq!(ExitCode::from_code(6), None);
    }

    #[test]
    fn precedence_is_2_4_3_1_5_0() {
        use ExitCode::*;
        assert_eq!(ExitCode::combine(&[Fine, Unchecked, Different]), Different);
        assert_eq!(ExitCode::combine(&[Different, Plan]), Plan);
        assert_eq!(ExitCode::combine(&[Plan, Error]), Error);
        assert_eq!(ExitCode::combine(&[Unchecked, Fine]), Unchecked);
        assert_eq!(ExitCode::combine(&[Condition, Different]), Condition);
        assert_eq!(ExitCode::combine(&[]), Fine);
    }
}
