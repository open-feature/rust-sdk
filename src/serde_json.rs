use crate::{EvaluationError, EvaluationResult, StructValue, Value};

/// Convert a JSON value. `null` becomes [`Value::Null`], and a number that does not fit in an
/// `i64`, such as a large `u64`, becomes the nearest [`Value::Float`], which can lose precision.
///
/// Conversion fails with a type mismatch only for a number with no finite `f64` value, which
/// serde_json can produce when its `arbitrary_precision` feature is enabled.
impl TryFrom<serde_json::Value> for Value {
    type Error = EvaluationError;

    fn try_from(value: serde_json::Value) -> Result<Self, Self::Error> {
        json_value_to_value(&value)
    }
}

/// Convert a JSON value. `null` becomes [`Value::Null`], and a number that does not fit in an
/// `i64`, such as a large `u64`, becomes the nearest [`Value::Float`], which can lose precision.
///
/// Conversion fails with a type mismatch only for a number with no finite `f64` value, which
/// serde_json can produce when its `arbitrary_precision` feature is enabled.
impl TryFrom<&serde_json::Value> for Value {
    type Error = EvaluationError;

    fn try_from(value: &serde_json::Value) -> Result<Self, Self::Error> {
        json_value_to_value(value)
    }
}

fn json_value_to_value(value: &serde_json::Value) -> EvaluationResult<Value> {
    match value {
        serde_json::Value::Null => Ok(Value::Null),
        serde_json::Value::Bool(value) => Ok(Value::Bool(*value)),
        serde_json::Value::Number(value) => match value.as_i64() {
            Some(value) => Ok(Value::Int(value)),
            None => value.as_f64().map(Value::Float).ok_or_else(|| {
                EvaluationError::builder()
                    .code(crate::EvaluationErrorCode::TypeMismatch)
                    .message("Failed to convert JSON number")
                    .build()
            }),
        },
        serde_json::Value::String(value) => Ok(Value::String(value.clone())),
        serde_json::Value::Array(array) => Ok(Value::Array(
            array
                .iter()
                .map(json_value_to_value)
                .collect::<Result<Vec<_>, _>>()?,
        )),
        serde_json::Value::Object(object) => {
            let mut result = StructValue::default();

            for (key, value) in object {
                result.add_field(key, json_value_to_value(value)?);
            }

            Ok(Value::Struct(result))
        }
    }
}

impl From<Value> for serde_json::Value {
    fn from(value: Value) -> Self {
        Self::from(&value)
    }
}

/// Convert to JSON. A float that JSON cannot represent (NaN or infinite) becomes `null`.
impl From<&Value> for serde_json::Value {
    fn from(value: &Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(value) => Self::Bool(*value),
            Value::Int(value) => Self::Number((*value).into()),
            Value::Float(value) => {
                serde_json::Number::from_f64(*value).map_or(Self::Null, Self::Number)
            }
            Value::String(value) => Self::String(value.clone()),
            Value::Array(array) => Self::Array(array.iter().map(Self::from).collect()),
            Value::Struct(value) => Self::Object(
                value
                    .fields
                    .iter()
                    .map(|(key, value)| (key.clone(), Self::from(value)))
                    .collect(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{StructValue, Value};

    #[test]
    fn convert_data() {
        let json = serde_json::json!({
            "id": 100,
            "name": "Bob",
            "age": 23.5,
            "active": true,
            "phones": [
                "12345",
                "67890",
                [123, 456]
            ],
            "children": [{
                "name": "Carl",
                "gender": "male"
            }, {
                "name": "Dina",
                "gender": "female",
            }]
        });

        let expected_value = Value::Struct(
            StructValue::default()
                .with_field("id", 100)
                .with_field("name", "Bob")
                .with_field("age", 23.5)
                .with_field("active", true)
                .with_field(
                    "phones",
                    Value::Array(vec![
                        "12345".into(),
                        "67890".into(),
                        Value::Array(vec![123.into(), 456.into()]),
                    ]),
                )
                .with_field(
                    "children",
                    Value::Array(vec![
                        Value::Struct(
                            StructValue::default()
                                .with_field("name", "Carl")
                                .with_field("gender", "male"),
                        ),
                        Value::Struct(
                            StructValue::default()
                                .with_field("name", "Dina")
                                .with_field("gender", "female"),
                        ),
                    ]),
                ),
        );

        assert_eq!(expected_value, Value::try_from(&json).unwrap());
        assert_eq!(expected_value, Value::try_from(json).unwrap());
    }

    #[test]
    fn convert_null() {
        assert_eq!(Value::try_from(serde_json::Value::Null), Ok(Value::Null));

        let json = serde_json::json!({ "nickname": null, "tags": [null, "a"] });
        assert_eq!(
            Value::try_from(&json).unwrap(),
            Value::Struct(
                StructValue::default()
                    .with_field("nickname", Value::Null)
                    .with_field("tags", Value::Array(vec![Value::Null, "a".into()])),
            )
        );
    }

    #[test]
    #[allow(clippy::cast_precision_loss)]
    fn convert_numbers() {
        assert_eq!(
            Value::try_from(serde_json::json!(i64::MAX)),
            Ok(Value::Int(i64::MAX))
        );
        assert_eq!(
            Value::try_from(serde_json::json!(i64::MIN)),
            Ok(Value::Int(i64::MIN))
        );
        // A `u64` above `i64::MAX` converts to the nearest float, so it does not round-trip.
        let json = serde_json::json!(u64::MAX);
        let value = Value::try_from(&json).unwrap();
        assert_eq!(value, Value::Float(u64::MAX as f64));
        assert_ne!(serde_json::Value::from(value), json);
    }

    #[test]
    fn convert_to_json() {
        let value = Value::Struct(
            StructValue::default()
                .with_field("id", 100)
                .with_field("ratio", 0.5)
                .with_field("name", "Bob")
                .with_field("active", true)
                .with_field("nickname", Value::Null)
                .with_field("phones", Value::Array(vec!["12345".into(), 678.into()])),
        );

        let json = serde_json::Value::from(&value);
        assert_eq!(
            json,
            serde_json::json!({
                "id": 100,
                "ratio": 0.5,
                "name": "Bob",
                "active": true,
                "nickname": null,
                "phones": ["12345", 678]
            })
        );

        // The conversion round-trips.
        assert_eq!(Value::try_from(&json), Ok(value.clone()));
        assert_eq!(serde_json::Value::from(value), json);
    }

    #[test]
    fn non_finite_float_converts_to_null() {
        assert_eq!(
            serde_json::Value::from(Value::Float(f64::NAN)),
            serde_json::Value::Null
        );
        assert_eq!(
            serde_json::Value::from(Value::Float(f64::INFINITY)),
            serde_json::Value::Null
        );
    }
}
