//! Blinks an LED

#![deny(unsafe_code)]
#![deny(warnings)]
#![no_main]
#![no_std]

use cortex_m_semihosting::hprintln;
use embedded_hal_bus::spi::ExclusiveDevice;
use mcp2515::{MCP2515, frame::CanFrame, regs::OpMode};
use panic_halt as _;

use stm32f4xx_hal::{
    pac,
    prelude::*,
    spi::{Mode, Phase, Polarity, Spi},
};

use embedded_can::{ExtendedId, Frame, Id};

use cortex_m_rt::entry;

#[entry]
fn main() -> ! {
    let cp = cortex_m::Peripherals::take().unwrap();
    let dp = pac::Peripherals::take().unwrap();

    // RCC Clock Setup: Configure System Clock (sys_ck) to 100 MHz
    let mut rcc = dp.RCC.constrain();
    let mut delay = cp.SYST.delay(&rcc.clocks);
    // let ccdr = rcc.freeze(Config::default());

    let gpioc = dp.GPIOC.split(&mut rcc);
    let mut led = gpioc.pc13.into_push_pull_output();

    let gpioa = dp.GPIOA.split(&mut rcc);

    let mut _spi_int = gpioa.pa3.into_push_pull_output();
    _spi_int.set_low();

    let spi1_cs = gpioa.pa4.into_push_pull_output();
    let spi1_sck = gpioa.pa5.into_alternate::<5>();
    let spi1_miso = gpioa.pa6.into_alternate::<5>();
    let spi1_mosi = gpioa.pa7.into_alternate::<5>();

    let spi_mode = Mode {
        phase: Phase::CaptureOnFirstTransition,
        polarity: Polarity::IdleLow,
    };

    hprintln!("SPI1 SETUP - spi bus");
    let spi: Spi<_, _, u8> = dp.SPI1.spi(
        (Some(spi1_sck), Some(spi1_miso), Some(spi1_mosi)),
        spi_mode,
        8.MHz(),
        &mut rcc,
    );

    hprintln!("SPI1 SETUP - SPI1 Device");
    let can_spi =
        ExclusiveDevice::new_no_delay(spi, spi1_cs).expect("failed to create ExclusiveDevice");

    // --- CAN DEVICE SETUP ---
    hprintln!("CAN DEVICE SETUP");
    let mut can = MCP2515::new(can_spi);

    can.init(
        &mut delay,
        mcp2515::Settings {
            mode: OpMode::Normal,
            can_speed: mcp2515::CanSpeed::Kbps500,
            mcp_speed: mcp2515::McpSpeed::MHz8,
            clkout_en: false,
        },
    )
    .unwrap_or_else(|err| {
        hprintln!("Failed to init MCP2515: {:?}", err);
    });

    hprintln!("Entering loop");
    loop {
        led.toggle();
        // Send a message
        let frame = CanFrame::new(
            Id::Extended(ExtendedId::ZERO),
            &[b'A', b'M', b'A', b'Z', b'O', b'N', b'E', b'N'],
        )
        .unwrap();
        match can.send_message(frame) {
            Ok(_) => hprintln!("Successfully send message"),
            Err(e) => hprintln!("Failed to send message: {:?}", e),
        };

        // match can.read_message() {
        //     Ok(frame) => {
        //         hprintln!("Got Message: \n {:?}", frame);
        //     }
        //     Err(Error::NoMessage) => {
        //         // hprintln!("No message to read!")
        //     }
        //     Err(_) => panic!("Oh no!"),
        // }
    }
}
