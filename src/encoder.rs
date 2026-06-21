use embassy_rp::{
    Peri, Peripherals,
    gpio::Pull,
    peripherals::PIO0,
    pio::{
        Common, Config, Direction, FifoJoin, Instance, LoadedProgram, Pio, PioPin, ShiftDirection,
        StateMachine,
    },
};
use fixed::traits::ToFixed;

/// X and Y encoders
pub struct Encoders<'a> {
    encoder_x: Encoder<'a, PIO0, 0>,
    encoder_y: Encoder<'a, PIO0, 1>,
}

impl<'a> Encoders<'a> {
    pub fn new(p: Peripherals) -> Self {
        let Pio {
            mut common,
            sm0,
            sm1,
            ..
        } = Pio::new(p.PIO0, crate::Irqs);

        // Adapted from https://github.com/raspberrypi/pico-examples/blob/master/pio/quadrature_encoder/quadrature_encoder.pio
        let program = pio::pio_asm!(
            ".origin 0", // start at address 0 for jump table
            // state 00
            "jmp update",    // 00
            "jmp decrement", // 01
            "jmp increment", // 10
            "jmp update",    // 11
            // state 01
            "jmp increment", // 00
            "jmp update",    // 01
            "jmp update",    // 10
            "jmp decrement", // 11
            // state 10
            "jmp decrement", // 00
            "jmp update",    // 01
            "jmp update",    // 10
            "jmp increment", // 11
            // state 11
            "jmp decrement", // 00
            "jmp update",    // 01
            // decrement Y
            "decrement:",
            "jmp Y--, update", // 10, decrement Y through useless jump
            //
            ".wrap_target",
            "update:",
            "mov ISR, Y", // 11
            "push noblock",
            // sample pins
            "out ISR, 2",   // move 2 bits from OSR to ISR
            "in PINS, 2",   // build up 4 bit [old][new] in ISR
            "mov OSR, ISR", // ISR -> OSR
            "mov PC, ISR",  // jump
            // increment Y
            "increment:",
            "mov Y, ~Y",               // negate
            "jmp Y--, increment_cont", // decrement
            "increment_cont:",         // useless jump target
            "mov Y, ~Y",               // negate
            ".wrap"
        );

        let program = common.load_program(&program.program);

        let encoder_x = Encoder::new(&mut common, sm0, &program, p.PIN_0, p.PIN_1);
        let encoder_y = Encoder::new(&mut common, sm1, &program, p.PIN_2, p.PIN_3);

        Self {
            encoder_x,
            encoder_y,
        }
    }

    pub async fn get_counts(&mut self) -> (u32, u32) {
        (
            self.encoder_x.get_count().await,
            self.encoder_y.get_count().await,
        )
    }
}

/// One single encoder
struct Encoder<'d, T: Instance, const SM: usize> {
    state_machine: StateMachine<'d, T, SM>,
}

impl<'d, T: Instance, const SM: usize> Encoder<'d, T, SM> {
    pub fn new(
        common: &mut Common<'d, T>,
        mut state_machine: StateMachine<'d, T, SM>,
        program: &LoadedProgram<'d, T>,
        pin_a: Peri<'d, impl PioPin>,
        pin_b: Peri<'d, impl PioPin>,
    ) -> Self {
        let mut pin_a = common.make_pio_pin(pin_a);
        let mut pin_b = common.make_pio_pin(pin_b);

        pin_a.set_pull(Pull::Up);
        pin_b.set_pull(Pull::Up);

        state_machine.set_pin_dirs(Direction::In, &[&pin_a, &pin_b]);

        let mut config: Config<'_, T> = Config::default();
        config.set_in_pins(&[&pin_a, &pin_b]);
        config.set_jmp_pin(&pin_a);

        config.fifo_join = FifoJoin::Duplex;
        config.shift_in.direction = ShiftDirection::Left;
        config.shift_in.auto_fill = false;
        config.shift_in.threshold = 32;
        config.clock_divider = 1.to_fixed(); // run as fast as possible

        config.use_program(program, &[]);
        state_machine.set_config(&config);
        state_machine.set_enable(true);

        Self { state_machine }
    }

    pub async fn get_count(&mut self) -> u32 {
        let mut n = self.state_machine.rx().level() + 1;

        loop {
            let ret = self.state_machine.rx().pull();
            n -= 1;

            if n == 0 {
                return ret;
            }
        }
    }
}
