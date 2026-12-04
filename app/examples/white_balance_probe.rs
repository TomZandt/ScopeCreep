//! #313 probe: attach to the real Feed as the app does, convert each Viewer Frame, and print the white balance
//! reading of a box on it, one line per new frame:
//!
//!   white_balance_probe [--box <x>,<y>] [--half <px>] [--seconds <s>] [--feed <path>]
//!
//! `x`,`y` are the box centre as a share of the picture (0,0 top left). Each line is
//! `seq frame_time dR dG dB meanR meanG meanB used/of`, the offsets in codes at video levels.
use scopecreep::gpu_frame::FrameUploader;
use scopecreep::monitor::Monitor;
use scopecreep::output_conversion::OutputConversion;
use scopecreep::white_balance::{Picker, VIDEO_SPAN, read};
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
    let picker = Picker { centre, half };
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
        let rgba: Vec<f32> = rgb.iter().flat_map(|p| [p[0], p[1], p[2], 1.0]).collect();
        let w = frame.width;
        let h = frame.height;
        match read(&rgba, w as usize * 4, w, h, false, picker, VIDEO_SPAN) {
            Some(r) => println!(
                "{} {} {:.2} {:.2} {:.2} {:.4} {:.4} {:.4} {}/{}",
                seq.unwrap_or(0),
                picture.frame_time,
                r.offset[0],
                r.offset[1],
                r.offset[2],
                r.mean[0],
                r.mean[1],
                r.mean[2],
                r.used,
                r.of
            ),
            None => println!("{} {} none", seq.unwrap_or(0), picture.frame_time),
        }
    }
}
