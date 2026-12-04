//! #313 probe: attach to the real Feed as the app does, convert each Viewer Frame, and print the white balance
//! reading of a box on it, one line per new frame:
//!
//!   white_balance_probe [--box <x>,<y>] [--half <px>] [--seconds <s>] [--feed <path>]
//!
//! `x`,`y` are the box centre as a share of the picture (0,0 top left); `--half` is 8, 16 or 32 (the app's small,
//! medium and large box). Each line is `seq frame_time dR dG dB meanR meanG meanB`, the offsets in codes at video
//! levels, read by the app's own `white_balance::read` and the box's mean as the Resolve check balances from it.
use scopecreep::colour_setup::Levels;
use scopecreep::gpu_frame::FrameUploader;
use scopecreep::monitor::Monitor;
use scopecreep::output_conversion::OutputConversion;
use scopecreep::white_balance::{BoxSize, read, region, span};
use std::time::{Duration, Instant};

fn main() {
    let (mut centre, mut half, mut seconds) = ((0.5f32, 0.5f32), 8u32, 10.0f64);
    let mut feed = scopecreep_feed::default_path();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let v = args.next().expect("every option takes a value");
        match arg.as_str() {
            "--box" => {
                let (x, y) = v.split_once(',').expect("--box x,y");
                centre = (x.parse().unwrap(), y.parse().unwrap());
            }
            "--half" => half = v.parse().unwrap(),
            "--seconds" => seconds = v.parse().unwrap(),
            "--feed" => feed = v.into(),
            _ => panic!("unknown option {arg}"),
        }
    }
    let instance = wgpu::Instance::new(
        scopecreep::platform::graphics(wgpu::InstanceDescriptor::new_without_display_handle())
            .with_env(),
    );
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("a GPU");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let mut monitor = Monitor::new(&feed);
    let mut uploader = FrameUploader::new(&device, &queue);
    let mut conversion = OutputConversion::new(&device, &queue);
    let size = match half {
        8 => BoxSize::Small,
        32 => BoxSize::Large,
        _ => BoxSize::Medium,
    };
    let start = Instant::now();
    let mut last = None;
    while start.elapsed() < Duration::from_secs_f64(seconds) {
        monitor.poll(scopecreep_feed::now_ns(), &mut |frame| {
            uploader.upload(frame, |encoder, gpu_frame| {
                conversion.convert(encoder, gpu_frame);
            })
        });
        let setup = monitor.status().colour_setup().map(|c| c.setup);
        conversion.follow(setup.as_ref(), uploader.frame(), |_, _| {});
        std::thread::sleep(Duration::from_millis(1));
        let (Some(picture), Some(frame)) = (&monitor.status().picture, uploader.frame()) else {
            continue;
        };
        let key = (picture.frame_time.to_bits(), frame as *const _ as usize);
        let seq = monitor.status().feed_stats.map(|s| s.frames_published);
        if last == Some((key, seq)) {
            continue;
        }
        last = Some((key, seq));
        let rgb = conversion.read_shown(frame);
        let (w, h) = (frame.width, frame.height);
        let [left, top, bw, bh] = region([w, h], size, [centre.0, centre.1]);
        let mut patch = Vec::new();
        for y in top..top + bh {
            for x in left..left + bw {
                let p = rgb[(y * w + x) as usize];
                patch.extend([p[0], p[1], p[2], 1.0]);
            }
        }
        let mean = |c: usize| patch.chunks(4).map(|p| p[c] as f64).sum::<f64>() / (bw * bh) as f64;
        match read(&patch, bw as usize * 4, bw, bh, span(Levels::Video)) {
            Some(r) => println!(
                "{} {} {:.2} {:.2} {:.2} {:.4} {:.4} {:.4}",
                seq.unwrap_or(0),
                picture.frame_time,
                r.offset[0],
                r.offset[1],
                r.offset[2],
                mean(0),
                mean(1),
                mean(2)
            ),
            None => println!("{} {} none", seq.unwrap_or(0), picture.frame_time),
        }
    }
}
