#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use esp_backtrace as _;
use esp_hal::gpio::{Output, OutputConfig};
use esp_hal::time::{Duration, Instant};
use esp_hal::timer::PeriodicTimer;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::{handler, main};
use log::info;
use minimal_left_right::LeftRightBuffer;
use spin::Mutex;

static LED: Mutex<Option<Output>> = Mutex::new(None);
static GLOBALTIMER: Mutex<Option<PeriodicTimer<'_, esp_hal::Blocking>>> = Mutex::new(None);
static LR: LeftRightBuffer<u8> = LeftRightBuffer::new(0);
// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[main]
fn main() -> ! {
    // generator version: 1.1.0

    esp_println::logger::init_logger_from_env();

    let config = esp_hal::Config::default();
    let peripherals = esp_hal::init(config);

    let outputconfig = OutputConfig::default();
    let led = Output::new(peripherals.GPIO27, esp_hal::gpio::Level::Low, outputconfig);
    let mut global = LED.lock();
    global.replace(led);
    drop(global);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    let timer = timg0.timer0;
    let mut pertimer: PeriodicTimer<'_, esp_hal::Blocking> = PeriodicTimer::new(timer);
    pertimer.set_interrupt_handler(myfunc);
    match pertimer.start(Duration::from_millis(100)) {
        Ok(_) => info!("Ok"),
        Err(_) => info!("Error"),
    }
    pertimer.listen();
    let mut globaltimer = GLOBALTIMER.lock();
    globaltimer.replace(pertimer);
    drop(globaltimer);

    loop {
        let mut lr = LR.write();
        let delay_start = Instant::now();
        while delay_start.elapsed() < Duration::from_millis(16) {}
        *lr += 1;
        let delay_start = Instant::now();
        while delay_start.elapsed() < Duration::from_millis(17) {}
        LR.publish(lr);
    }
}

#[handler]
fn myfunc() {
    let lr = LR.read();

    let mut global = LED.lock();
    match global.as_mut() {
        Some(thing) => thing.toggle(),
        None => panic!("myfunc-handler"),
    }

    let mut globaltimer = GLOBALTIMER.lock();
    match globaltimer.as_mut() {
        Some(thing) => thing.clear_interrupt(),
        None => panic!("this is my timer!"),
    }
    let delay_start = Instant::now();
    while delay_start.elapsed() < Duration::from_millis(50) {}
    info!("{}", *lr);
}
