//! lab-wasm <engine> <guest.wasm> [seconds per page]
//! engine: native | wasmi | pulley | cranelift | make-pulley32 <out> (compiles on the PC for a 32-bit phone) | pulley32 <made file>
//! Prints how long the module takes to load, and a frame of each page (ms).

use guest::{App, Ask, Page};
use std::time::{Duration, Instant};
use umodo_sdk::protocol::FrameOut;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// The five things that Rust's standard library asks of the system here.
const WASI: &str = "wasi_snapshot_preview1";

fn wasmi_app(bytes: &[u8]) -> Box<dyn FnMut(&[u8]) -> Vec<u8>> {
    use wasmi::*;
    let engine = Engine::default();
    let module = Module::new(&engine, bytes).expect("a module");
    let mut store = Store::new(&engine, ());
    let mut linker = Linker::<()>::new(&engine);
    for import in module.imports() {
        let ExternType::Func(ty) = import.ty() else { panic!("{} is not a function", import.name()) };
        let name = import.name().to_string();
        let clock = Instant::now();
        linker.func_new(WASI, import.name(), ty.clone(), move |mut c: Caller<()>, args, out| {
            let memory = c.get_export("memory").and_then(Extern::into_memory).unwrap();
            answer(&name, &args.iter().map(|a| match a { Val::I32(v) => *v as u64, Val::I64(v) => *v as u64, _ => 0 }).collect::<Vec<_>>(), memory.data_mut(&mut c), clock);
            if let Some(o) = out.first_mut() {
                *o = Val::I32(0);
            }
            Ok(())
        }).expect("linked");
    }
    let instance = linker.instantiate_and_start(&mut store, &module).expect("an instance");
    if let Ok(f) = instance.get_typed_func::<(), ()>(&store, "_initialize") {
        f.call(&mut store, ()).expect("initialized");
    }
    let memory = instance.get_memory(&store, "memory").expect("memory");
    let buffer = instance.get_typed_func::<u32, u32>(&store, "buffer").expect("buffer");
    let frame = instance.get_typed_func::<(), u64>(&store, "frame").expect("frame");
    Box::new(move |ask| {
        let at = buffer.call(&mut store, ask.len() as u32).expect("room") as usize;
        memory.data_mut(&mut store)[at..at + ask.len()].copy_from_slice(ask);
        let r = frame.call(&mut store, ()).expect("a frame");
        memory.data(&store)[(r >> 32) as usize..][..(r & 0xffff_ffff) as usize].to_vec()
    })
}

fn wasmtime_config(target: Option<&str>) -> wasmtime::Engine {
    let mut c = wasmtime::Config::new();
    if let Some(t) = target {
        c.target(t).expect("a target");
    }
    c.wasm_backtrace_max_frames(None);
    wasmtime::Engine::new(&c).expect("an engine")
}

fn wasmtime_app(engine: &wasmtime::Engine, module: wasmtime::Module) -> Box<dyn FnMut(&[u8]) -> Vec<u8>> {
    use wasmtime::*;
    let mut store = Store::new(engine, ());
    let mut linker = Linker::<()>::new(engine);
    for import in module.imports() {
        let ExternType::Func(ty) = import.ty() else { panic!("{} is not a function", import.name()) };
        let name = import.name().to_string();
        let clock = Instant::now();
        linker.func_new(WASI, import.name(), ty.clone(), move |mut c: Caller<()>, args, out| {
            let memory = c.get_export("memory").and_then(Extern::into_memory).unwrap();
            answer(&name, &args.iter().map(|a| match a { Val::I32(v) => *v as u64, Val::I64(v) => *v as u64, _ => 0 }).collect::<Vec<_>>(), memory.data_mut(&mut c), clock);
            if let Some(o) = out.first_mut() {
                *o = Val::I32(0);
            }
            Ok(())
        }).expect("linked");
    }
    let instance = linker.instantiate(&mut store, &module).expect("an instance");
    if let Ok(f) = instance.get_typed_func::<(), ()>(&mut store, "_initialize") {
        f.call(&mut store, ()).expect("initialized");
    }
    let memory = instance.get_memory(&mut store, "memory").expect("memory");
    let buffer = instance.get_typed_func::<u32, u32>(&mut store, "buffer").expect("buffer");
    let frame = instance.get_typed_func::<(), u64>(&mut store, "frame").expect("frame");
    Box::new(move |ask| {
        let at = buffer.call(&mut store, ask.len() as u32).expect("room") as usize;
        memory.data_mut(&mut store)[at..at + ask.len()].copy_from_slice(ask);
        let r = frame.call(&mut store, ()).expect("a frame");
        memory.data(&store)[(r >> 32) as usize..][..(r & 0xffff_ffff) as usize].to_vec()
    })
}

fn answer(name: &str, args: &[u64], memory: &mut [u8], clock: Instant) {
    let mut put = |at: u64, b: &[u8]| memory[at as usize..][..b.len()].copy_from_slice(b);
    match name {
        "clock_time_get" => put(args[2], &(clock.elapsed().as_nanos() as u64 + 1_000_000_000).to_le_bytes()),
        "environ_sizes_get" | "args_sizes_get" => {
            put(args[0], &[0; 4]);
            put(args[1], &[0; 4]);
        }
        "random_get" => memory[args[0] as usize..][..args[1] as usize].iter_mut().enumerate().for_each(|(i, b)| *b = (i * 73 + 41) as u8),
        "fd_write" => {
            let word = |at: usize| u32::from_le_bytes(memory[at..at + 4].try_into().unwrap()) as usize;
            let mut n = 0;
            for i in 0..args[2] as usize {
                let (at, len) = (word(args[1] as usize + i * 8), word(args[1] as usize + i * 8 + 4));
                eprint!("{}", String::from_utf8_lossy(&memory[at..at + len]));
                n += len as u32;
            }
            memory[args[3] as usize..][..4].copy_from_slice(&n.to_le_bytes());
        }
        "proc_exit" => panic!("the app ended itself"),
        _ => {}
    }
}

fn memory_mb() -> f64 {
    let s = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    s.split(' ').nth(1).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) * 4096.0 / 1e6
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let read = |i: usize| std::fs::read(&args[i]).expect("the module");
    let engine_name = args[1].as_str();
    #[cfg(feature = "compile")]
    if engine_name == "make-pulley32" {
        let made = wasmtime_config(Some("pulley32")).precompile_module(&read(2)).expect("made");
        std::fs::write(&args[3], &made).expect("written");
        println!("{}: {:.1} MB", args[3], made.len() as f64 / 1e6);
        return;
    }
    let before = memory_mb();
    let bytes = if engine_name == "native" { vec![] } else { read(2) };
    let t = Instant::now();
    let mut app: Box<dyn FnMut(&[u8]) -> Vec<u8>> = match engine_name {
        "native" => {
            let mut a = App::default();
            Box::new(move |ask| a.frame(ask))
        }
        "wasmi" => wasmi_app(&bytes),
        "pulley32" => {
            let e = wasmtime_config(Some("pulley32"));
            let m = unsafe { wasmtime::Module::deserialize(&e, &bytes) }.expect("a made module");
            wasmtime_app(&e, m)
        }
        #[cfg(feature = "compile")]
        "pulley" | "cranelift" => {
            let e = wasmtime_config((engine_name == "pulley").then_some(if cfg!(target_pointer_width = "32") { "pulley32" } else { "pulley64" }));
            let m = wasmtime::Module::new(&e, &bytes).expect("a module");
            wasmtime_app(&e, m)
        }
        _ => panic!("which engine?"),
    };
    println!("{engine_name} on {}: loaded in {:.0} ms", std::env::consts::ARCH, ms(t));
    let limit = Duration::from_secs_f64(args.get(3).and_then(|s| s.parse().ok()).unwrap_or(3.0));
    for page in [Page::Described, Page::Data, Page::List, Page::Canvas] {
        let mut times = Vec::new();
        let (mut size, mut triangles) = (0, 0);
        let start = Instant::now();
        while times.len() < 8 || (start.elapsed() < limit && times.len() < 600) {
            let n = times.len() as f32;
            let ask = postcard::to_stdvec(&Ask { page, time: 1.0 + n as f64 / 60.0, size: [411.0, 800.0], scale: 1.75, scroll: 1000.0 + n * 13.0 }).unwrap();
            let t = Instant::now();
            let out = app(&ask);
            times.push(ms(t));
            size = out.len();
            if matches!(page, Page::List | Page::Canvas) && times.len() == 8 {
                let f: FrameOut = postcard::from_bytes(&out).expect("a frame");
                triangles = f.views[0].meshes.iter().map(|m| m.indices.len() / 12).sum();
            }
        }
        let first = times[0];
        times.sort_by(f64::total_cmp);
        println!("  {page:?}: first {first:.2} ms, then {:.2} median, {:.2} at 95 of 100; {} KB{}", times[times.len() / 2], times[times.len() * 95 / 100], size / 1024, if triangles > 0 { format!(", {triangles} triangles") } else { String::new() });
    }
    println!("  memory: {:.0} MB more than before loading", memory_mb() - before);
}
