pub(crate) type UpdateWorker = std::sync::mpsc::Receiver<Result<Option<String>, String>>;
pub(super) enum ReleaseState {
    Manual,
    Checking(UpdateWorker),
    Ready(String),
    Current,
    Unavailable,
}

impl ReleaseState {
    pub(super) fn poll(&mut self) {
        use std::sync::mpsc::TryRecvError;
        if let Self::Checking(worker) = self {
            *self = match worker.try_recv() {
                Ok(Ok(Some(version))) => Self::Ready(version),
                Ok(Ok(None)) => Self::Current,
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                    crate::diagnostics::record("Перевірка оновлень недоступна");
                    Self::Unavailable
                }
                Err(TryRecvError::Empty) => return,
            }
        }
    }
    pub(super) fn hint(&self) -> String {
        match self {
            Self::Manual => "Відкрити GitHub Releases".into(),
            Self::Checking(_) => "Перевірка оновлень…".into(),
            Self::Ready(version) => format!(
                "Версія {version} готова. Відкрийте програму знову після завершення роботи."
            ),
            Self::Current => "Встановлено актуальну версію".into(),
            Self::Unavailable => "Оновлення недоступне. Можна працювати далі.".into(),
        }
    }
}

#[test]
fn update_state_handles_slow_and_disconnected_worker() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut status = ReleaseState::Checking(rx);
    status.poll();
    assert!(matches!(status, ReleaseState::Checking(_)));
    drop(tx);
    status.poll();
    assert!(matches!(status, ReleaseState::Unavailable));

    let (tx, rx) = std::sync::mpsc::channel();
    let mut status = ReleaseState::Checking(rx);
    assert!(tx.send(Ok(Some(String::from("1.2.3")))).is_ok());
    status.poll();
    status.poll();
    assert!(matches!(status,ReleaseState::Ready(ref v) if v=="1.2.3"));
}
