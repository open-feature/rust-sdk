use std::{any::Any, collections::HashMap, sync::Arc};

use time::OffsetDateTime;

/// Value type of evaluation context custom fields.
#[derive(Clone, Debug)]
#[allow(missing_docs)]
pub enum EvaluationContextFieldValue {
    /// An attribute that is present with no value, such as a JSON `null`.
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    DateTime(OffsetDateTime),
    /// An opaque value that only a provider that knows its concrete type can read, through
    /// [`Self::as_struct`] and a downcast. It never compares equal, even to a clone of itself,
    /// including inside a [`Self::List`] or [`Self::Map`]. Use [`Self::List`] or [`Self::Map`]
    /// for data that providers should inspect.
    Struct(Arc<dyn Any + Send + Sync>),
    /// A list of values that providers can inspect, unlike the opaque [`Self::Struct`].
    List(Vec<EvaluationContextFieldValue>),
    /// A map of named values that providers can inspect, unlike the opaque [`Self::Struct`].
    Map(HashMap<String, EvaluationContextFieldValue>),
}

impl EvaluationContextFieldValue {
    /// Create a new [`EvaluationContextFieldValue`] instance with given struct `value`.
    pub fn new_struct<T>(value: T) -> Self
    where
        T: Any + Send + Sync,
    {
        Self::Struct(Arc::new(value))
    }

    /// Return `true` if this is a null value.
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Return `true` if this is a bool value.
    pub fn is_bool(&self) -> bool {
        matches!(self, Self::Bool(_))
    }

    /// Try to convert `self` to bool.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// Return `true` if this is an int value.
    pub fn is_i64(&self) -> bool {
        matches!(self, Self::Int(_))
    }

    /// Try to convert `self` to int.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(*value),
            _ => None,
        }
    }

    /// Return `true` if this is a float value.
    pub fn is_f64(&self) -> bool {
        matches!(self, Self::Float(_))
    }

    /// Try to convert `self` to float.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Float(value) => Some(*value),
            _ => None,
        }
    }

    /// Return `true` if this is a string value.
    pub fn is_str(&self) -> bool {
        matches!(self, Self::String(_))
    }

    /// Try to convert `self` to string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    /// Return `true` if this is a [`OffsetDateTime`] value.
    pub fn is_date_time(&self) -> bool {
        matches!(self, Self::DateTime(_))
    }

    /// Try to convert `self` to [`OffsetDateTime`].
    pub fn as_date_time(&self) -> Option<&OffsetDateTime> {
        match self {
            Self::DateTime(value) => Some(value),
            _ => None,
        }
    }

    /// Return `true` if this is a struct value.
    pub fn is_struct(&self) -> bool {
        matches!(self, Self::Struct(_))
    }

    /// Try to convert `self` to struct.
    pub fn as_struct(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        match self {
            Self::Struct(value) => Some(value.clone()),
            _ => None,
        }
    }

    /// Return `true` if this is a list value.
    pub fn is_list(&self) -> bool {
        matches!(self, Self::List(_))
    }

    /// Try to convert `self` to a list.
    pub fn as_list(&self) -> Option<&[EvaluationContextFieldValue]> {
        match self {
            Self::List(value) => Some(value),
            _ => None,
        }
    }

    /// Return `true` if this is a map value.
    pub fn is_map(&self) -> bool {
        matches!(self, Self::Map(_))
    }

    /// Try to convert `self` to a map.
    pub fn as_map(&self) -> Option<&HashMap<String, EvaluationContextFieldValue>> {
        match self {
            Self::Map(value) => Some(value),
            _ => None,
        }
    }
}

impl From<bool> for EvaluationContextFieldValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i8> for EvaluationContextFieldValue {
    fn from(value: i8) -> Self {
        Self::Int(value.into())
    }
}

impl From<i16> for EvaluationContextFieldValue {
    fn from(value: i16) -> Self {
        Self::Int(value.into())
    }
}

impl From<i32> for EvaluationContextFieldValue {
    fn from(value: i32) -> Self {
        Self::Int(value.into())
    }
}

impl From<i64> for EvaluationContextFieldValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<u8> for EvaluationContextFieldValue {
    fn from(value: u8) -> Self {
        Self::Int(value.into())
    }
}

impl From<u16> for EvaluationContextFieldValue {
    fn from(value: u16) -> Self {
        Self::Int(value.into())
    }
}

impl From<u32> for EvaluationContextFieldValue {
    fn from(value: u32) -> Self {
        Self::Int(value.into())
    }
}

impl From<f32> for EvaluationContextFieldValue {
    fn from(value: f32) -> Self {
        Self::Float(value.into())
    }
}

impl From<f64> for EvaluationContextFieldValue {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<String> for EvaluationContextFieldValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for EvaluationContextFieldValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_string())
    }
}

impl From<OffsetDateTime> for EvaluationContextFieldValue {
    fn from(value: OffsetDateTime) -> Self {
        Self::DateTime(value)
    }
}

impl<T: Any + Send + Sync> From<Arc<T>> for EvaluationContextFieldValue {
    fn from(value: Arc<T>) -> Self {
        Self::Struct(value)
    }
}

impl<T: Into<EvaluationContextFieldValue>> From<Vec<T>> for EvaluationContextFieldValue {
    fn from(value: Vec<T>) -> Self {
        Self::List(value.into_iter().map(Into::into).collect())
    }
}

impl<T: Into<EvaluationContextFieldValue>> From<HashMap<String, T>>
    for EvaluationContextFieldValue
{
    fn from(value: HashMap<String, T>) -> Self {
        Self::Map(
            value
                .into_iter()
                .map(|(key, value)| (key, value.into()))
                .collect(),
        )
    }
}

impl PartialEq for EvaluationContextFieldValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (EvaluationContextFieldValue::Null, EvaluationContextFieldValue::Null) => true,
            (EvaluationContextFieldValue::Bool(left), EvaluationContextFieldValue::Bool(right)) => {
                left == right
            }
            (EvaluationContextFieldValue::Int(left), EvaluationContextFieldValue::Int(right)) => {
                left == right
            }
            (
                EvaluationContextFieldValue::Float(left),
                EvaluationContextFieldValue::Float(right),
            ) => left == right,
            (
                EvaluationContextFieldValue::String(left),
                EvaluationContextFieldValue::String(right),
            ) => left == right,
            (
                EvaluationContextFieldValue::DateTime(left),
                EvaluationContextFieldValue::DateTime(right),
            ) => left == right,
            (EvaluationContextFieldValue::List(left), EvaluationContextFieldValue::List(right)) => {
                left == right
            }
            (EvaluationContextFieldValue::Map(left), EvaluationContextFieldValue::Map(right)) => {
                left == right
            }
            (_, _) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    #[test]
    fn evaluation_context_custom_fields() {
        let now = OffsetDateTime::now_utc();

        let context = EvaluationContext::default()
            .with_targeting_key("Some Key")
            .with_custom_field("Bool", false)
            .with_custom_field("Bool", EvaluationContextFieldValue::Bool(true))
            .with_custom_field("Int", 42)
            .with_custom_field("Float", 42.0)
            .with_custom_field("String", "StringValue")
            .with_custom_field("DateTime", now.clone())
            .with_custom_field(
                "Struct",
                EvaluationContextFieldValue::new_struct(EvaluationReason::Cached),
            );

        // Assert bool
        if let EvaluationContextFieldValue::Bool(value) = context.custom_fields.get("Bool").unwrap()
        {
            assert_eq!(true, *value);
        } else {
            panic!()
        }

        // Assert int.
        if let EvaluationContextFieldValue::Int(value) = context.custom_fields.get("Int").unwrap() {
            assert_eq!(42, *value);
        } else {
            panic!()
        }

        // Assert float.
        if let EvaluationContextFieldValue::Float(value) =
            context.custom_fields.get("Float").unwrap()
        {
            assert_eq!(42.0, *value);
        } else {
            panic!()
        }

        // Assert string.
        if let EvaluationContextFieldValue::String(value) =
            context.custom_fields.get("String").unwrap()
        {
            assert_eq!("StringValue", value);
        } else {
            panic!()
        }

        // Assert date time.
        if let EvaluationContextFieldValue::DateTime(value) =
            context.custom_fields.get("DateTime").unwrap()
        {
            assert_eq!(now, *value);
        } else {
            panic!()
        }

        // Assert struct.
        if let EvaluationContextFieldValue::Struct(value) =
            context.custom_fields.get("Struct").unwrap().clone()
        {
            let v = value.clone().downcast::<EvaluationReason>().unwrap();
            assert_eq!(EvaluationReason::Cached, *v);
        } else {
            panic!()
        };
    }

    #[test]
    fn list_and_map_fields() {
        let context = EvaluationContext::default()
            .with_custom_field("groups", vec!["beta", "staff"])
            .with_custom_field(
                "device",
                HashMap::from([
                    ("os".to_string(), EvaluationContextFieldValue::from("linux")),
                    ("cores".to_string(), 8.into()),
                    ("tags".to_string(), vec![1, 2].into()),
                ]),
            );

        let groups = context.custom_fields.get("groups").unwrap();
        assert!(groups.is_list());
        assert_eq!(groups.as_list(), Some(&["beta".into(), "staff".into()][..]));

        let device = context
            .custom_fields
            .get("device")
            .unwrap()
            .as_map()
            .unwrap();
        assert_eq!(
            device
                .get("os")
                .and_then(EvaluationContextFieldValue::as_str),
            Some("linux")
        );
        assert_eq!(
            device
                .get("cores")
                .and_then(EvaluationContextFieldValue::as_i64),
            Some(8)
        );
        assert_eq!(
            device.get("tags"),
            Some(&EvaluationContextFieldValue::List(vec![
                EvaluationContextFieldValue::Int(1),
                EvaluationContextFieldValue::Int(2),
            ]))
        );

        assert_ne!(
            EvaluationContextFieldValue::from(vec![1]),
            EvaluationContextFieldValue::from(vec![2])
        );
        assert!(!groups.is_map());
        assert!(!groups.is_null());
        assert_eq!(groups.as_map(), None);
    }

    #[test]
    fn null_field() {
        let context = EvaluationContext::default()
            .with_custom_field("email", EvaluationContextFieldValue::Null);

        let email = context.custom_fields.get("email").unwrap();
        assert!(email.is_null());
        assert_eq!(email, &EvaluationContextFieldValue::Null);
        assert_eq!(email.as_str(), None);
        assert_ne!(email, &EvaluationContextFieldValue::from(""));
        assert_ne!(email, &EvaluationContextFieldValue::from(Vec::<i64>::new()));
    }

    #[test]
    fn map_field_equality() {
        let map = |value: i64| {
            EvaluationContextFieldValue::from(HashMap::from([("a".to_string(), value)]))
        };

        assert_eq!(map(1), map(1));
        assert_ne!(map(1), map(2));
        assert_ne!(
            map(1),
            EvaluationContextFieldValue::from(HashMap::from([("b".to_string(), 1)]))
        );
    }
}
