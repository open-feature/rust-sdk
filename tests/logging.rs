use log::{Level, LevelFilter, Log, Metadata, Record};
use open_feature::{EvaluationError, EvaluationErrorCode, Hook, HookContext, LoggingHook, Type};
use std::sync::atomic::{AtomicBool, Ordering};

// Keep the process-wide logger isolated in this integration test binary.
struct ErrorLogger(AtomicBool);

impl Log for ErrorLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() == Level::Error
    }

    fn log(&self, record: &Record<'_>) {
        assert_eq!(record.level(), Level::Error);
        #[cfg(feature = "structured-logging")]
        {
            let fields = record.key_values();
            let code = fields.get("error_code".into()).unwrap();
            let message = fields.get("error_message".into()).unwrap();
            assert_eq!(code.to_string(), "GENERAL");
            assert!(message.to_string().contains("connection reset"));
        }
        #[cfg(not(feature = "structured-logging"))]
        {
            let text = record.args().to_string();
            assert!(text.contains("error_code=GENERAL,"), "{text}");
            assert!(
                text.contains("error_message=Some(\"connection reset\")"),
                "{text}"
            );
        }
        self.0.store(true, Ordering::Relaxed);
    }

    fn flush(&self) {}
}

#[tokio::test]
async fn logs_general_code_separately_from_message() {
    static LOGGER: ErrorLogger = ErrorLogger(AtomicBool::new(false));
    log::set_logger(&LOGGER).unwrap();
    log::set_max_level(LevelFilter::Error);

    let context = HookContext {
        flag_key: "feature",
        flag_type: Type::Bool,
        evaluation_context: &Default::default(),
        provider_metadata: Default::default(),
        default_value: Some(false.into()),
        client_metadata: Default::default(),
        data: &Default::default(),
    };
    let error = EvaluationError {
        code: EvaluationErrorCode::General("legacy payload".into()),
        message: Some("connection reset".into()),
    };
    LoggingHook::default().error(&context, &error, None).await;
    assert!(LOGGER.0.load(Ordering::Relaxed));
}
