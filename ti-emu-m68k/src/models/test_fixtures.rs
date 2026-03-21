use m68k_emu::{M68k, M68kDebugEvent, M68kDebugProbe};

use crate::{EmulationBackend, KeyMask, M68kBus, ModelBackend, TiMemoryMap};

use super::{CalculatorModel, EmulationTiming};

pub struct NullDebugProbe;
impl M68kDebugProbe for NullDebugProbe {
    fn on_event(&mut self, _event: &M68kDebugEvent) -> Result<(), m68k_emu::M68kError> {
        Ok(())
    }
}

fn backend_for_fixture(model: CalculatorModel) -> ModelBackend<NullDebugProbe> {
    ModelBackend::with_model_cpu_and_timing(
        model,
        M68k::<NullDebugProbe>::new(),
        EmulationTiming {
            cpu_clock_hz: 12_000_000,
            lcd_refresh_hz: 70,
        },
    )
}

fn step_hw_ticks(backend: &mut ModelBackend<NullDebugProbe>, ticks: u32, hw_period_cycles: u64) {
    let _ = backend
        .step_cycles(hw_period_cycles.saturating_mul(u64::from(ticks)))
        .unwrap();
}

mod cpu {
    use super::*;

    #[test]
    fn cpu_smoke_step_advances_for_all_fixtures() {
        for fixture in MODEL_FIXTURES {
            let mut backend = backend_for_fixture(fixture.model);
            let frame = backend.step_cycles(1).unwrap();
            assert_eq!(frame.cycles_executed, 1, "model={:?}", fixture.model);
        }
    }
}

mod memory_map {
    use super::*;

    #[test]
    fn model_fixtures_match_memory_map_layouts() {
        for fixture in MODEL_FIXTURES {
            let map = TiMemoryMap::for_model(fixture.model);
            assert_eq!(map.lcd_register_base, fixture.lcd_register_base);
            assert_eq!(map.keyboard_register_base, fixture.keyboard_register_base);
            assert_eq!(map.interrupt_register_base, fixture.interrupt_register_base);
        }
    }
}

mod io {
    use super::*;

    #[test]
    fn keyboard_scan_probe_key_matches_model_layout() {
        for fixture in MODEL_FIXTURES {
            let scan = KeyMask::F1.to_keyboard_scan(fixture.model);
            assert_eq!(
                scan.row(fixture.keyboard_probe_row),
                Some(fixture.keyboard_probe_bit),
                "model={:?}",
                fixture.model
            );
        }
    }
}

mod timer_interrupt {
    use super::*;

    #[test]
    fn ai1_requires_osc2_and_fires_every_64_hw_ticks() {
        for fixture in MODEL_FIXTURES {
            let mut backend = backend_for_fixture(fixture.model);
            let base = backend.memory_map().lcd_register_base;

            backend.state.interrupt_state.hw_update_counter = 0;
            backend.write_byte(base + 0x15, 0x00).unwrap();
            step_hw_ticks(&mut backend, 64, fixture.hw_update_period_cycles);
            assert_eq!(backend.state.take_autovector_interrupt(), None);

            backend.state.interrupt_state.hw_update_counter = 0;
            backend.write_byte(base + 0x15, 0x02).unwrap();
            step_hw_ticks(&mut backend, 63, fixture.hw_update_period_cycles);
            assert_ne!(backend.state.take_autovector_interrupt(), Some(1));
            step_hw_ticks(&mut backend, 1, fixture.hw_update_period_cycles);
            assert_eq!(backend.state.take_autovector_interrupt(), Some(1));
        }
    }

    #[test]
    fn ai3_requires_enable_bit_and_fires_at_16384_tick_boundary() {
        for fixture in MODEL_FIXTURES {
            let mut backend = backend_for_fixture(fixture.model);
            let base = backend.memory_map().lcd_register_base;

            backend.state.interrupt_state.hw_update_counter = 16_383;
            backend.write_byte(base + 0x15, 0x02).unwrap();
            step_hw_ticks(&mut backend, 1, fixture.hw_update_period_cycles);
            assert_ne!(backend.state.take_autovector_interrupt(), Some(3));

            backend.state.interrupt_state.hw_update_counter = 16_383;
            backend.write_byte(base + 0x15, 0x06).unwrap();
            step_hw_ticks(&mut backend, 1, fixture.hw_update_period_cycles);
            assert_eq!(backend.state.take_autovector_interrupt(), Some(3));
        }
    }

    #[test]
    fn ai5_follows_timer_increment_enable_prescaler_and_master_disable_bits() {
        for fixture in MODEL_FIXTURES {
            let mut backend = backend_for_fixture(fixture.model);
            let base = backend.memory_map().lcd_register_base;

            backend.write_byte(base + 0x17, 0xff).unwrap();
            backend.write_byte(base + 0x15, 0x02).unwrap();
            step_hw_ticks(&mut backend, 1, fixture.hw_update_period_cycles);
            assert_ne!(backend.read_byte(base + 0x17).unwrap(), 0x00);
            assert_eq!(backend.state.take_autovector_interrupt(), None);

            backend.write_byte(base + 0x17, 0xff).unwrap();
            backend.write_byte(base + 0x15, 0x0a).unwrap();
            step_hw_ticks(&mut backend, 1, fixture.hw_update_period_cycles);
            assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x00);
            assert_eq!(backend.state.take_autovector_interrupt(), Some(5));

            backend.state.interrupt_state.hw_update_counter = 0;
            backend.write_byte(base + 0x17, 0xfe).unwrap();
            backend.write_byte(base + 0x15, 0x1a).unwrap();
            step_hw_ticks(&mut backend, 15, fixture.hw_update_period_cycles);
            assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0xfe);
            step_hw_ticks(&mut backend, 1, fixture.hw_update_period_cycles);
            assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0xff);

            backend.state.interrupt_state.hw_update_counter = 0;
            backend.write_byte(base + 0x17, 0xff).unwrap();
            backend.write_byte(base + 0x15, 0x8a).unwrap();
            step_hw_ticks(&mut backend, 1, fixture.hw_update_period_cycles);
            assert_eq!(backend.state.take_autovector_interrupt(), None);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ModelFixture {
    pub(crate) model: CalculatorModel,
    pub(crate) hw_update_period_cycles: u64,
    pub(crate) lcd_register_base: u32,
    pub(crate) keyboard_register_base: u32,
    pub(crate) interrupt_register_base: u32,
    pub(crate) keyboard_probe_row: usize,
    pub(crate) keyboard_probe_bit: u8,
}

impl ModelFixture {
    const fn for_model(model: CalculatorModel) -> Self {
        let map = crate::TiMemoryMap::for_model(model);
        let (keyboard_probe_row, keyboard_probe_bit) = match model {
            CalculatorModel::Ti89 | CalculatorModel::Ti89Ti => (5, 0b1000_0000),
            CalculatorModel::Ti92 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => {
                (6, 0b0001_0000)
            }
        };

        Self {
            model,
            hw_update_period_cycles: model.hw_update_period_cycles(),
            lcd_register_base: map.lcd_register_base,
            keyboard_register_base: map.keyboard_register_base,
            interrupt_register_base: map.interrupt_register_base,
            keyboard_probe_row,
            keyboard_probe_bit,
        }
    }
}

pub(crate) const MODEL_FIXTURES: [ModelFixture; 5] = [
    ModelFixture::for_model(CalculatorModel::Ti89),
    ModelFixture::for_model(CalculatorModel::Ti89Ti),
    ModelFixture::for_model(CalculatorModel::Ti92),
    ModelFixture::for_model(CalculatorModel::Ti92Plus),
    ModelFixture::for_model(CalculatorModel::TiV200),
];
