//! Eventos y agregación de progreso compartidos entre el núcleo y la UI.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::mpsc::UnboundedSender;

/// Eventos que el núcleo envía a la capa de presentación.
#[derive(Debug, Clone)]
pub enum CoreEvent {
    Stage(String),
    Progress {
        downloaded: u64,
        total: u64,
        stage: String,
    },
    DeviceCode {
        code: String,
        url: String,
    },
    GameLaunched {
        pid: u32,
    },
    GameExited {
        code: Option<i32>,
    },
}

/// Emisor clonable de eventos hacia la UI.
#[derive(Clone)]
pub struct EventSink {
    tx: UnboundedSender<CoreEvent>,
}

impl EventSink {
    pub fn new(tx: UnboundedSender<CoreEvent>) -> Self {
        Self { tx }
    }

    pub fn emit(&self, event: CoreEvent) {
        // Si la UI ya se cerró no hay nada que hacer.
        let _ = self.tx.send(event);
    }

    pub fn stage(&self, stage: impl Into<String>) {
        let stage = stage.into();
        self.emit(CoreEvent::Stage(stage.clone()));
        self.emit(CoreEvent::Progress {
            downloaded: 0,
            total: 0,
            stage,
        });
    }

    pub fn progress(&self, downloaded: u64, total: u64, stage: &str) {
        self.emit(CoreEvent::Progress {
            downloaded,
            total,
            stage: stage.to_string(),
        });
    }
}

struct TrackerInner {
    sink: EventSink,
    total: AtomicU64,
    downloaded: AtomicU64,
    stage: Mutex<String>,
    last_emit: Mutex<Option<Instant>>,
    throttle: Duration,
}

/// Acumulador de progreso monótono con limitación de frecuencia de emisión.
#[derive(Clone)]
pub struct ProgressTracker {
    inner: Arc<TrackerInner>,
}

impl ProgressTracker {
    pub fn new(sink: EventSink, total: u64, stage: impl Into<String>) -> Self {
        Self {
            inner: Arc::new(TrackerInner {
                sink,
                total: AtomicU64::new(total),
                downloaded: AtomicU64::new(0),
                stage: Mutex::new(stage.into()),
                last_emit: Mutex::new(None),
                throttle: Duration::from_millis(50),
            }),
        }
    }

    /// Cambia el texto de la etapa en las próximas emisiones.
    pub fn set_stage(&self, stage: &str) {
        *self
            .inner
            .stage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = stage.to_string();
    }

    /// Suma bytes descargados y emite si pasó el intervalo de throttle.
    pub fn advance(&self, bytes: u64) {
        if bytes == 0 {
            return;
        }
        self.inner.downloaded.fetch_add(bytes, Ordering::Relaxed);
        self.emit(false);
    }

    /// Fuerza la emisión final del estado actual.
    pub fn flush(&self) {
        self.emit(true);
    }

    fn emit(&self, force: bool) {
        let now = Instant::now();
        {
            let mut last = self
                .inner
                .last_emit
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !force && last.is_some_and(|last| now.duration_since(last) < self.inner.throttle) {
                return;
            }
            *last = Some(now);
        }
        let total = self.inner.total.load(Ordering::Relaxed);
        let downloaded = self.inner.downloaded.load(Ordering::Relaxed);
        let downloaded = if total > 0 {
            downloaded.min(total)
        } else {
            downloaded
        };
        let stage = self
            .inner
            .stage
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        self.inner.sink.emit(CoreEvent::Progress {
            downloaded,
            total,
            stage,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn progress_is_monotonic_and_clamped() {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let sink = EventSink::new(tx);
        let tracker = ProgressTracker::new(sink, 100, "Descargando");
        tracker.advance(40);
        tracker.advance(40);
        tracker.advance(500);
        tracker.flush();

        let mut last = 0;
        let mut total_seen = 0;
        while let Ok(event) = rx.try_recv() {
            if let CoreEvent::Progress {
                downloaded, total, ..
            } = event
            {
                assert!(downloaded >= last, "el progreso debe ser monótono");
                assert!(downloaded <= total);
                last = downloaded;
                total_seen = total;
            }
        }
        assert_eq!(last, 100);
        assert_eq!(total_seen, 100);
    }
}
