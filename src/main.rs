#![no_std]
#![no_main]

use crate::encoder::Encoders;
use defmt::*;
use embassy_executor::Spawner;
use embassy_rp::{
    Peripherals, bind_interrupts,
    gpio::{Level, Output},
    peripherals::{self, PIO0},
    pio::{InterruptHandler, Pio},
};
use embassy_time::{Duration, Timer};

use {defmt_rtt as _, embassy_rp as _, panic_probe as _};

mod encoder;

bind_interrupts!(struct Irqs {
    PIO0_IRQ_0 => InterruptHandler<PIO0>;
});

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    info!("Hello World!");

    let peripherals = embassy_rp::init(Default::default());

    spawner.spawn(encoders(peripherals)).unwrap();
}

#[embassy_executor::task]
async fn encoders(peripherals: Peripherals) {
    let mut encoders = Encoders::new(peripherals);

    loop {
        let (x, y) = encoders.get_counts().await;
        info!("Encoders {}, {}", x, y);
        Timer::after(Duration::from_millis(250)).await;
    }
}
