#![no_main]
#![no_std]

use cortex_m_semihosting::hprintln;
use embedded_hal_bus::spi::ExclusiveDevice;
use mcp2515::{MCP2515, frame::CanFrame, regs::*};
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

    let mut rcc = dp.RCC.constrain();
    let mut delay = cp.SYST.delay(&rcc.clocks);

    let gpioc = dp.GPIOC.split(&mut rcc);
    let _led = gpioc.pc13.into_push_pull_output();

    let gpiob = dp.GPIOB.split(&mut rcc);

    // let mut _spi_int = gpioa.pa3.into_pull_up_input();
    let spi2_cs = gpiob.pb12.into_push_pull_output();
    let spi2_sck = gpiob.pb13.into_alternate::<5>();
    let spi2_miso = gpiob.pb14.into_alternate::<5>();
    let spi2_mosi = gpiob.pb15.into_alternate::<5>();

    let spi_mode = Mode {
        phase: Phase::CaptureOnFirstTransition,
        polarity: Polarity::IdleLow,
    };

    hprintln!("SPI2 SETUP - spi bus");
    let spi: Spi<_, _, u8> = dp.SPI2.spi(
        (Some(spi2_sck), Some(spi2_miso), Some(spi2_mosi)),
        spi_mode,
        8.MHz(),
        &mut rcc,
    );

    hprintln!("SPI2 SETUP - SPI2 Device");
    let can_spi =
        ExclusiveDevice::new_no_delay(spi, spi2_cs).expect("failed to create ExclusiveDevice");

    // --- CAN DEVICE SETUP ---
    hprintln!("CAN DEVICE SETUP");
    let mut can = MCP2515::new(can_spi);

    hprintln!("CAN DEVICE INIT");
    let requested_mode = OpMode::Normal;

    match can.init(
        &mut delay,
        mcp2515::Settings {
            mode: requested_mode,
            can_speed: mcp2515::CanSpeed::Kbps500,
            mcp_speed: mcp2515::McpSpeed::MHz8,
            clkout_en: false,
        },
    ) {
        Ok(()) => hprintln!("MCP2515 init ok"),
        Err(err) => {
            hprintln!("Failed to init MCP2515: {:?}", err);
            panic!();
        }
    }

    hprintln!("Entering loop");
    loop {
        let frame = CanFrame::new(
            Id::Extended(ExtendedId::ZERO),
            &[b'A', b'M', b'A', b'Z', b'O', b'N', b'E', b'N'],
        )
        .unwrap();

        match can.send_message(frame) {
            Ok(()) => hprintln!("TX: frame queued"),
            Err(error) => hprintln!("TX: queue error: {:?}", error),
        };
        delay.delay_ms(500_u32);
    }
}
