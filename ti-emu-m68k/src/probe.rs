use crate::{BackendError, CalculatorModel};

/// Current stable schema version for backend probe envelopes.
pub const PROBE_EVENT_SCHEMA_VERSION: u16 = 1;

/// Access kind for debugger watchpoint notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchpointAccessKind {
    /// Memory changed between backend execution boundaries.
    Write,
}

/// Versioned probe envelope used for transport-safe frontend consumption.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeEventEnvelope {
    /// Stable schema version for this envelope payload.
    pub schema_version: u16,
    /// Monotonic sequence number emitted by one backend instance.
    pub sequence: u64,
    /// Backend model that emitted this event.
    pub model: CalculatorModel,
    /// Event payload.
    pub event: ProbeEvent,
}

/// Probe events emitted by the emulation backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeEvent {
    /// Emulation is about to execute one CPU budget chunk.
    BeforeCpuStep {
        /// Requested CPU cycle budget.
        cycle_budget: u64,
    },

    /// Emulation completed one CPU budget chunk.
    AfterCpuStep {
        /// Requested CPU cycle budget.
        cycle_budget: u64,
        /// Cycles actually executed by the CPU.
        cycles_executed: u64,
        /// Indicates whether display contents changed this tick.
        display_dirty: bool,
    },

    /// CPU core raised a hard fault.
    CpuFault {
        /// Backend error payload.
        error: BackendError,
    },

    /// Backend produced a non-CPU-fault error.
    BackendError {
        /// Backend error payload.
        error: BackendError,
    },

    /// Debugger transport switched into paused execution mode.
    DebuggerPaused,

    /// Debugger transport resumed normal execution mode.
    DebuggerResumed,

    /// Debugger transport accepted a single-step budget while paused.
    DebuggerSingleStepRequested {
        /// Requested cycle budget for one paused single-step.
        cycle_budget: u64,
    },

    /// Debugger transport completed a memory inspection request.
    DebuggerMemoryInspect {
        /// Start address for the inspected memory slice.
        address: u32,
        /// Number of bytes requested by the caller.
        length: u32,
    },

    /// Debugger transport completed a register inspection request.
    DebuggerRegisterInspect,

    /// Program counter matched a debugger breakpoint.
    BreakpointHit {
        /// Program counter value that matched a breakpoint.
        pc: u32,
    },

    /// A watched memory location changed value.
    WatchpointHit {
        /// Address that triggered the watchpoint.
        address: u32,
        /// Access type associated with the hit.
        access: WatchpointAccessKind,
        /// Value observed before execution.
        before: Option<u8>,
        /// Value observed after execution.
        after: Option<u8>,
    },
}

/// Optional probe interface for debugger-like observability hooks.
pub trait EmulationProbe: Send {
    /// Receives one backend event.
    fn on_event(&mut self, model: CalculatorModel, event: &ProbeEvent);

    /// Receives one versioned envelope.
    ///
    /// Default behavior forwards to [`EmulationProbe::on_event`] to keep
    /// older consumers source-compatible.
    fn on_event_envelope(&mut self, envelope: &ProbeEventEnvelope) {
        self.on_event(envelope.model, &envelope.event);
    }
}

pub(crate) fn emit_probe_log(model: CalculatorModel, event: &ProbeEvent) {
    #[cfg(feature = "logging")]
    {
        log::log!(log::Level::Debug, "model={model:?} event={event:?}");
    }

    #[cfg(not(feature = "logging"))]
    {
        let _ = model;
        let _ = event;
    }
}

#[cfg(test)]
mod tests {
    use m68k_emu::M68k;

    use super::{EmulationProbe, PROBE_EVENT_SCHEMA_VERSION, ProbeEvent, ProbeEventEnvelope};
    use crate::{
        CalculatorModel, EmulationBackend, ModelBackend, models::test_fixtures::NullDebugProbe,
    };
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct RecordingBackendProbe {
        events: Vec<ProbeEvent>,
        envelopes: Vec<ProbeEventEnvelope>,
    }

    impl EmulationProbe for RecordingBackendProbe {
        fn on_event(&mut self, _model: CalculatorModel, event: &ProbeEvent) {
            self.events.push(event.clone());
        }

        fn on_event_envelope(&mut self, envelope: &ProbeEventEnvelope) {
            self.envelopes.push(envelope.clone());
            self.events.push(envelope.event.clone());
        }
    }

    #[test]
    fn ti89_backend_probe_envelopes_use_stable_schema_and_sequence() {
        let mut backend = ModelBackend::with_cpu(M68k::<NullDebugProbe>::new());
        let captured = Arc::new(Mutex::new(RecordingBackendProbe::default()));

        struct SharedProbe {
            shared: Arc<Mutex<RecordingBackendProbe>>,
        }

        impl EmulationProbe for SharedProbe {
            fn on_event(&mut self, model: CalculatorModel, event: &ProbeEvent) {
                self.shared
                    .lock()
                    .expect("backend probe lock")
                    .on_event(model, event);
            }

            fn on_event_envelope(&mut self, envelope: &ProbeEventEnvelope) {
                self.shared
                    .lock()
                    .expect("backend probe lock")
                    .on_event_envelope(envelope);
            }
        }

        backend.set_probe(Box::new(SharedProbe {
            shared: Arc::clone(&captured),
        }));

        backend.step_cycles(1).unwrap();

        let probe = captured.lock().expect("backend probe lock");
        assert!(probe.envelopes.len() >= 2);
        assert_eq!(
            probe.envelopes[0].schema_version,
            PROBE_EVENT_SCHEMA_VERSION
        );
        assert_eq!(probe.envelopes[0].sequence, 0);
        assert_eq!(probe.envelopes[1].sequence, 1);
    }
}
