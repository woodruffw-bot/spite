//! Math built-in metadata and call dispatch (21.3.2).

use crate::{Error, Realm, Value};
use spite_core::Span;

#[derive(Clone, Copy, Debug)]
pub(crate) enum MathBuiltin {
    Abs,
    Acos,
    Acosh,
    Asin,
    Asinh,
    Atan,
    Atanh,
    Atan2,
    Cbrt,
    Ceil,
    Clz32,
    Cos,
    Cosh,
    Exp,
    Expm1,
    Floor,
    Fround,
    F16round,
    Hypot,
    Imul,
    Log,
    Log1p,
    Log2,
    Log10,
    Max,
    Min,
    Pow,
    Random,
    Round,
    Sign,
    Sin,
    Sinh,
    Sqrt,
    SumPrecise,
    Tan,
    Tanh,
    Trunc,
}

impl MathBuiltin {
    fn metadata(self) -> (&'static str, f64) {
        match self {
            Self::Abs => ("abs", 1.0),
            Self::Acos => ("acos", 1.0),
            Self::Acosh => ("acosh", 1.0),
            Self::Asin => ("asin", 1.0),
            Self::Asinh => ("asinh", 1.0),
            Self::Atan => ("atan", 1.0),
            Self::Atanh => ("atanh", 1.0),
            Self::Atan2 => ("atan2", 2.0),
            Self::Cbrt => ("cbrt", 1.0),
            Self::Ceil => ("ceil", 1.0),
            Self::Clz32 => ("clz32", 1.0),
            Self::Cos => ("cos", 1.0),
            Self::Cosh => ("cosh", 1.0),
            Self::Exp => ("exp", 1.0),
            Self::Expm1 => ("expm1", 1.0),
            Self::Floor => ("floor", 1.0),
            Self::Fround => ("fround", 1.0),
            Self::F16round => ("f16round", 1.0),
            Self::Hypot => ("hypot", 2.0),
            Self::Imul => ("imul", 2.0),
            Self::Log => ("log", 1.0),
            Self::Log1p => ("log1p", 1.0),
            Self::Log2 => ("log2", 1.0),
            Self::Log10 => ("log10", 1.0),
            Self::Max => ("max", 2.0),
            Self::Min => ("min", 2.0),
            Self::Pow => ("pow", 2.0),
            Self::Random => ("random", 0.0),
            Self::Round => ("round", 1.0),
            Self::Sign => ("sign", 1.0),
            Self::Sin => ("sin", 1.0),
            Self::Sinh => ("sinh", 1.0),
            Self::Sqrt => ("sqrt", 1.0),
            Self::SumPrecise => ("sumPrecise", 1.0),
            Self::Tan => ("tan", 1.0),
            Self::Tanh => ("tanh", 1.0),
            Self::Trunc => ("trunc", 1.0),
        }
    }

    pub(in crate::function) fn name(self) -> &'static str {
        self.metadata().0
    }

    pub(in crate::function) fn length(self) -> f64 {
        self.metadata().1
    }
}

impl Realm {
    #[inline(never)]
    pub(in crate::function) fn call_math_builtin(
        &mut self,
        builtin: MathBuiltin,
        mut arguments: std::vec::IntoIter<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        match builtin {
            MathBuiltin::Abs
            | MathBuiltin::Acos
            | MathBuiltin::Acosh
            | MathBuiltin::Asin
            | MathBuiltin::Asinh
            | MathBuiltin::Atan
            | MathBuiltin::Atanh
            | MathBuiltin::Cbrt
            | MathBuiltin::Ceil
            | MathBuiltin::Clz32
            | MathBuiltin::Cos
            | MathBuiltin::Cosh
            | MathBuiltin::Exp
            | MathBuiltin::Expm1
            | MathBuiltin::Floor
            | MathBuiltin::Fround
            | MathBuiltin::F16round
            | MathBuiltin::Log
            | MathBuiltin::Log1p
            | MathBuiltin::Log2
            | MathBuiltin::Log10
            | MathBuiltin::Round
            | MathBuiltin::Sign
            | MathBuiltin::Sin
            | MathBuiltin::Sinh
            | MathBuiltin::Sqrt
            | MathBuiltin::Tan
            | MathBuiltin::Tanh
            | MathBuiltin::Trunc => {
                self.math_unary(builtin, arguments.next().unwrap_or(Value::Undefined), span)
            }
            MathBuiltin::Random => Ok(self.math_random()),
            MathBuiltin::SumPrecise => {
                self.math_sum_precise(arguments.next().unwrap_or(Value::Undefined), span)
            }
            MathBuiltin::Hypot => self.math_hypot(arguments, span),
            MathBuiltin::Max => self.math_extremum(arguments, true, span),
            MathBuiltin::Min => self.math_extremum(arguments, false, span),
            MathBuiltin::Imul => self.math_imul(
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            MathBuiltin::Pow => self.math_pow(
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            MathBuiltin::Atan2 => self.math_atan2(
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
        }
    }
}
