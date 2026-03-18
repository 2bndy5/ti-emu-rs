#[cfg(feature = "debugger")]
use crate::{BackendError, CalculatorModel};

/// Current stable schema version for backend probe envelopes.
#[cfg(feature = "debugger")]
pub const PROBE_EVENT_SCHEMA_VERSION: u16 = 1;

/// Access kind for debugger watchpoint notifications.
#[cfg(feature = "debugger")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchpointAccessKind {
    /// Memory changed between backend execution boundaries.
    Write,
}

#[derive(Debug, Default, Clone)]
pub struct DebuggerTransportState {
    pub paused: bool,
    pub pending_single_step_budget: Option<u64>,
    pub breakpoints: Vec<u32>,
    pub watchpoints: Vec<u32>,
}

/// Versioned probe envelope used for transport-safe frontend consumption.
#[cfg(feature = "debugger")]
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
#[cfg(feature = "debugger")]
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
#[cfg(feature = "debugger")]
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

#[cfg(feature = "debugger")]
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
