#![windows_subsystem = "windows"]
mod cadence;
mod config;
mod panel;
mod runtime;
mod scene;
mod snow;
mod surface;
mod win;
use config::*;
use scene::Scene;
use snow::Snow;
use std::{collections::HashMap, mem::size_of, ptr, time::Instant};
use surface::Canvas;
use win::*;

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

fn main() {
    if let Err(error) = runtime::run() {
        unsafe {
            MessageBoxW(0, wide(error).as_ptr(), wide("Снежные окна").as_ptr(), 0x10);
        }
    }
}
