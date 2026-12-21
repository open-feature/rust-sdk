use time::OffsetDateTime;

use crate::StructValue;

/// Value of a hook hint: a boolean, string, number, datetime or structure.
///
/// This type is separate from [`Value`](crate::Value), so hints can carry datetimes and gain new
/// value types without changing the values providers resolve.
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum HookHintValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    DateTime(OffsetDateTime),
    Struct(StructValue),
}

impl HookHintValue {
    /// Try to convert `self` to bool.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// Try to convert `self` to int.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(*value),
            _ => None,
        }
    }

    /// Try to convert `self` to float.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Float(value) => Some(*value),
            _ => None,
        }
    }

    /// Try to convert `self` to string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    /// Try to convert `self` to [`OffsetDateTime`].
    pub fn as_date_time(&self) -> Option<&OffsetDateTime> {
        match self {
            Self::DateTime(value) => Some(value),
            _ => None,
        }
    }

    /// Try to convert `self` to [`StructValue`].
    pub fn as_struct(&self) -> Option<&StructValue> {
        match self {
            Self::Struct(value) => Some(value),
            _ => None,
        }
    }
}

impl From<bool> for HookHintValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i8> for HookHintValue {
    fn from(value: i8) -> Self {
        Self::Int(value.into())
    }
}

impl From<i16> for HookHintValue {
    fn from(value: i16) -> Self {
        Self::Int(value.into())
    }
}

impl From<i32> for HookHintValue {
    fn from(value: i32) -> Self {
        Self::Int(value.into())
    }
}

impl From<i64> for HookHintValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<u8> for HookHintValue {
    fn from(value: u8) -> Self {
        Self::Int(value.into())
    }
}

impl From<u16> for HookHintValue {
    fn from(value: u16) -> Self {
        Self::Int(value.into())
    }
}

impl From<u32> for HookHintValue {
    fn from(value: u32) -> Self {
        Self::Int(value.into())
    }
}

impl From<f32> for HookHintValue {
    fn from(value: f32) -> Self {
        Self::Float(value.into())
    }
}

impl From<f64> for HookHintValue {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<String> for HookHintValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for HookHintValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_string())
    }
}

impl From<OffsetDateTime> for HookHintValue {
    fn from(value: OffsetDateTime) -> Self {
        Self::DateTime(value)
    }
}

impl From<StructValue> for HookHintValue {
    fn from(value: StructValue) -> Self {
        Self::Struct(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accessors_return_only_their_own_type() {
        let now = OffsetDateTime::now_utc();

        assert_eq!(HookHintValue::from(true).as_bool(), Some(true));
        assert_eq!(HookHintValue::from(42_u8).as_i64(), Some(42));
        assert_eq!(HookHintValue::from(0.5_f32).as_f64(), Some(0.5));
        assert_eq!(HookHintValue::from("value").as_str(), Some("value"));
        assert_eq!(HookHintValue::from(now).as_date_time(), Some(&now));
        assert_eq!(
            HookHintValue::from(StructValue::default()).as_struct(),
            Some(&StructValue::default())
        );

        let string = HookHintValue::from("2024-01-01T00:00:00Z");
        assert_eq!(string.as_date_time(), None);
        assert_eq!(string.as_bool(), None);
        assert_eq!(HookHintValue::from(1).as_f64(), None);
    }
}
