//! Blinks an LED

#![deny(unsafe_code)]
#![no_main]
#![no_std]

use cortex_m_semihosting::hprintln;
use embedded_hal::spi::SpiDevice;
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
    let mut spi2_cs = gpiob.pb12.into_push_pull_output();
    spi2_cs.set_high();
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
        1.MHz(),
        &mut rcc,
    );

    hprintln!("SPI2 SETUP - SPI2 Device");
    let mut can_spi =
        ExclusiveDevice::new_no_delay(spi, spi2_cs).expect("failed to create ExclusiveDevice");

    let mut write_cnf3 = [0x02, 0x28, 0x81]; // WRITE CNF3
    can_spi.transfer_in_place(&mut write_cnf3).unwrap();

    let mut write_cnf2 = [0x02, 0x29, 0xD1]; // WRITE CNF2
    can_spi.transfer_in_place(&mut write_cnf2).unwrap();

    let mut write_cnf1 = [0x02, 0x2A, 0x00]; // WRITE CNF1
    can_spi.transfer_in_place(&mut write_cnf1).unwrap();

    let mut read_cnf = [0x03, 0x28, 0x00, 0x00, 0x00]; // READ CNF3,CNF2,CNF1
    can_spi.transfer_in_place(&mut read_cnf).unwrap();

    hprintln!(
        "RAW CNF: CNF1={:02X} CNF2={:02X} CNF3={:02X}",
        read_cnf[4],
        read_cnf[3],
        read_cnf[2],
    );

    // --- CAN DEVICE SETUP ---
    hprintln!("CAN DEVICE SETUP");
    let mut can = MCP2515::new(can_spi);

    hprintln!("CAN DEVICE INIT");
    // let requested_mode = OpMode::Normal;
    //
    // match can.init(
    //     &mut delay,
    //     mcp2515::Settings {
    //         mode: requested_mode,
    //         can_speed: mcp2515::CanSpeed::Kbps500,
    //         mcp_speed: mcp2515::McpSpeed::MHz8,
    //         clkout_en: false,
    //     },
    // ) {
    //     Ok(()) => hprintln!("MCP2515 init ok"),
    //     Err(mcp2515::error::Error::NewModeTimeout) => {
    //         delay.delay_ms(10_u32);
    //
    //         let canstat: CanStat = can.read_register().unwrap();
    //         let cnf1: Cnf1 = can.read_register().unwrap();
    //         let cnf2: Cnf2 = can.read_register().unwrap();
    //         let cnf3: Cnf3 = can.read_register().unwrap();
    //
    //         hprintln!("Init timeout, CANSTAT: {:?}", canstat);
    //         hprintln!(
    //             "CNF raw: {:02X} {:02X} {:02X}",
    //             cnf1.into_bytes()[0],
    //             cnf2.into_bytes()[0],
    //             cnf3.into_bytes()[0],
    //         );
    //
    //         if canstat.opmod_or_err() == Ok(requested_mode) {
    //             hprintln!("Mode reached after timeout, continuing for diagnosis");
    //         } else {
    //             hprintln!("Mode not reached, panicking");
    //             panic!();
    //         }
    //     }
    //     Err(err) => {
    //         hprintln!("Failed to init MCP2515: {:?}", err);
    //         panic!();
    //     }
    // }

    hprintln!("manual MCP2515 init");

    can.reset(&mut delay).unwrap();
    delay.delay_ms(100_u32);

    let canstat: CanStat = can.read_register().unwrap();
    hprintln!("after reset CANSTAT: {:?}", canstat);

    if canstat.opmod_or_err() != Ok(OpMode::Configuration) {
        hprintln!("MCP2515 not in config after reset");
        panic!();
    }

    can.set_bitrate(mcp2515::CanSpeed::Kbps500, mcp2515::McpSpeed::MHz8, false)
        .unwrap();

    let cnf1: Cnf1 = can.read_register().unwrap();
    let cnf2: Cnf2 = can.read_register().unwrap();
    let cnf3: Cnf3 = can.read_register().unwrap();

    hprintln!(
        "CNF raw: {:02X} {:02X} {:02X}",
        cnf1.into_bytes()[0],
        cnf2.into_bytes()[0],
        cnf3.into_bytes()[0],
    );

    if cnf1.into_bytes()[0] != 0x00 || cnf2.into_bytes()[0] != 0xD1 || cnf3.into_bytes()[0] != 0x81
    {
        hprintln!("bitrate config failed");
        panic!();
    }

    match can.set_mode(OpMode::Normal) {
        Ok(()) => hprintln!("normal mode ok"),
        Err(mcp2515::error::Error::NewModeTimeout) => {
            delay.delay_ms(10_u32);

            let canstat: CanStat = can.read_register().unwrap();
            hprintln!("normal timeout, CANSTAT: {:?}", canstat);

            if canstat.opmod_or_err() != Ok(OpMode::Normal) {
                panic!();
            }

            hprintln!("normal mode reached after timeout");
        }
        Err(err) => {
            hprintln!("normal mode err: {:?}", err);
            panic!();
        }
    }

    hprintln!("Entering loop");
    loop {
        let status_before = can.read_status().unwrap();
        let tx_busy = status_before.tx0req() || status_before.tx1req() || status_before.tx2req();

        if tx_busy {
            hprintln!(
                "TX: skipped, previous frame still pending: B0={} B1={} B2={}",
                status_before.tx0req(),
                status_before.tx1req(),
                status_before.tx2req(),
            );
        } else {
            can.modify_register(
                CanIntf::new(),
                CanIntf::new()
                    .with_tx0if(true)
                    .with_tx1if(true)
                    .with_tx2if(true)
                    .with_errif(true)
                    .with_merrf(true),
            )
            .unwrap();

            let frame = CanFrame::new(
                Id::Extended(ExtendedId::ZERO),
                &[b'A', b'M', b'A', b'Z', b'O', b'N', b'E', b'N'],
            )
            .unwrap();

            match can.send_message(frame) {
                Ok(()) => hprintln!("TX: frame queued"),
                Err(error) => hprintln!("TX: queue error: {:?}", error),
            };
        }

        delay.delay_ms(20_u32);

        let status = can.read_status().unwrap();
        let intf: CanIntf = can.read_register().unwrap();
        let canstat: CanStat = can.read_register().unwrap();
        let tec: Tec = can.read_register().unwrap();
        let rec: Rec = can.read_register().unwrap();

        hprintln!(
            "TX: B0(req={}, done={}) - B1(req={}, done={}) - B2(req={}, done={})",
            status.tx0req(),
            status.tx0if(),
            status.tx1req(),
            status.tx1if(),
            status.tx2req(),
            status.tx2if(),
        );

        hprintln!(
            "INT: tx0={} tx1={} tx2={} - err={} merr={} - rx0={} rx1={}",
            intf.tx0if(),
            intf.tx1if(),
            intf.tx2if(),
            intf.errif(),
            intf.merrf(),
            intf.rx0if(),
            intf.rx1if(),
        );

        hprintln!("CANSTAT: {:?}", canstat);
        hprintln!("Error counters: TEC={:?}, REC={:?}", tec, rec);
        hprintln!("");

        delay.delay_ms(980_u32);
    }
}
