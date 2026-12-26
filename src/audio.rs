use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ringbuf::{
    HeapRb,
    traits::{Consumer, Producer, Split},
};

pub struct AudioPlayer {
    _stream: cpal::Stream,
    producer: ringbuf::HeapProd<f32>,
    step: f32, // 48000 / device_rate
    pos: f32,
    prev: f32,
    lp: f32,
}

impl AudioPlayer {
    pub fn new() -> Self {
        let host = cpal::default_host();

        let device = host
            .default_output_device()
            .expect("No audio output device found");

        let supported_config = device
            .supported_output_configs()
            .expect("Failed to query audio configs")
            .find(|c| {
                c.sample_format() == cpal::SampleFormat::F32
                    && c.min_sample_rate() <= 48_000
                    && c.max_sample_rate() >= 48_000
            })
            .map(|c| c.with_sample_rate(48_000))
            .unwrap_or_else(|| {
                device
                    .default_output_config()
                    .expect("Failed to get audio output config")
            });

        let sample_format = supported_config.sample_format();
        let config: cpal::StreamConfig = supported_config.into();
        let device_rate = config.sample_rate as f32;

        let channels = config.channels as usize;

        let ring = HeapRb::<f32>::new(8192);
        let (producer, mut consumer) = ring.split();

        let stream = match sample_format {
            cpal::SampleFormat::F32 => device
                .build_output_stream(
                    config,
                    move |data: &mut [f32], _| {
                        for frame in data.chunks_mut(channels) {
                            let l = consumer.try_pop().unwrap_or(0.0);
                            let r = consumer.try_pop().unwrap_or(0.0);

                            match frame.len() {
                                1 => frame[0] = (l + r) / 2.0,
                                _ => {
                                    frame[0] = l;
                                    frame[1] = r;
                                    for extra in &mut frame[2..] {
                                        *extra = 0.0;
                                    }
                                }
                            }
                        }
                    },
                    |err| eprintln!("Audio error: {err}"),
                    None,
                )
                .expect("Failed to build audio stream"),
            _ => panic!("Unsupported audio sample format"),
        };

        stream.play().expect("Failed to start audio stream");

        Self {
            _stream: stream,
            producer,
            step: 48_000.0 / device_rate,
            pos: 0.0,
            prev: 0.0,
            lp: 0.0,
        }
    }

    pub fn push_samples(&mut self, samples: &[f32]) {
        for &s in samples {
            while self.pos < 1.0 {
                let v = self.prev + (s - self.prev) * self.pos; // linear interpolation
                self.lp += 0.35 * (v - self.lp); // gentle low-pass
                let _ = self.producer.try_push(self.lp);
                self.pos += self.step;
            }
            self.pos -= 1.0;
            self.prev = s;
        }
    }
}

impl Default for AudioPlayer {
    fn default() -> Self {
        Self::new()
    }
}
