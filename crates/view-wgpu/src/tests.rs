use super::*;
use preview::{InstanceId, Orientation, Packet, Pose, Projection};
use std::{hint::black_box, time::Instant};

fn device() -> (Device, Queue) {
    let instance = Instance::new(&InstanceDescriptor {
        backends: Backends::VULKAN,
        ..Default::default()
    });
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    println!("{:?}", adapter.get_info());
    pollster::block_on(adapter.request_device(&DeviceDescriptor {
        required_limits: Limits::downlevel_webgl2_defaults(),
        ..Default::default()
    }))
    .unwrap()
}

#[test]
#[ignore = "requires --features wgpu/vulkan and an available Vulkan adapter"]
fn pixels() {
    let (device, queue) = device();
    let format = TextureFormat::Rgba8Unorm;
    let mut pipe = Pipeline::new(&device, format);
    let scene = Scene::single(Packet::fixed());
    let camera = Pose::default().view(&scene, 1., Projection::Orthographic);
    let h = scene.pick(&camera, 0.5, 0.5).unwrap();
    assert_eq!(
        pipe.upload_scene(&device, &queue, &scene).unwrap(),
        24 * 28 + 12 * 12 + 12 * 24 + 36
    );
    assert_eq!(pipe.upload_scene(&device, &queue, &scene).unwrap(), 36);
    let size = Extent3d {
        width: 256,
        height: 256,
        depth_or_array_layers: 1,
    };
    let output = device.create_texture(&TextureDescriptor {
        label: None,
        size,
        format,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let read = device.create_buffer(&BufferDescriptor {
        label: None,
        size: 256 * 256 * 4,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let render = |pipe: &mut Pipeline, camera: &Camera, selected, whole_part, edges| {
        pipe.draw(
            &device,
            &queue,
            &output.create_view(&Default::default()),
            [256; 2],
            camera,
            Style {
                selected,
                whole_part,
                edges,
            },
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            output.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &read,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(1024),
                    rows_per_image: None,
                },
            },
            size,
        );
        queue.submit([encoder.finish()]);
        read.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        device.poll(PollType::Wait).unwrap();
        let pixels = read.slice(..).get_mapped_range().to_vec();
        read.unmap();
        let rgba = pixels.as_chunks::<4>().0;
        let orange = rgba
            .iter()
            .filter(|p| p[0] > 250 && p[1] > 140 && p[2] < 40)
            .count();
        let dark = rgba.iter().filter(|p| p[0] < 10 && p[1] < 15).count();
        (orange, dark)
    };
    let mut single = |hit, part, edges| render(&mut pipe, &camera, hit, part, edges);
    assert_eq!(single(None, false, false), (0, 0));
    assert_eq!(single(Some(Hit { revision: 1, ..h }), false, false), (0, 0));
    assert_eq!(
        single(
            Some(Hit {
                instance: InstanceId(1),
                ..h
            }),
            true,
            false
        ),
        (0, 0)
    );
    let face = single(Some(h), false, false);
    let part = single(Some(h), true, false);
    let lines = single(Some(h), true, true);
    println!("(orange, dark) face={face:?} part={part:?} lines={lines:?}");
    assert!(face.0 > 100 && part.0 > face.0 && lines.0 < part.0 && lines.1 > 100);

    // Front instance drawn first; the selected rear instance must be occluded.
    let mut front = scene.bodies()[0].clone();
    front.translation[2] = 45.;
    front.instance = InstanceId(u32::MAX);
    let pair = Scene::new(vec![front, scene.bodies()[0].clone()]).unwrap();
    let top = Pose::oriented(Orientation::Top).view(&pair, 1., Projection::Orthographic);
    assert_eq!(pipe.upload_scene(&device, &queue, &pair).unwrap(), 72);
    assert_eq!(pipe.batches.len(), 1);
    let rear = render(&mut pipe, &top, Some(h), true, false);
    let near = render(&mut pipe, &top, pair.pick(&top, 0.5, 0.5), true, false);
    println!("overlap rear={rear:?} front={near:?}");
    assert_eq!(rear.0, 0);
    assert!(near.0 > 100);
}

#[test]
#[ignore = "release microbenchmark; requires --features wgpu/vulkan and Vulkan"]
fn selection_cost() {
    let (device, queue) = device();
    let mut pipe = Pipeline::new(&device, TextureFormat::Rgba8Unorm);
    for mut packet in [Packet::fixed(), Packet::fixed().stress()] {
        // Precompute line segments for this test: triangulation/edge extraction
        // and acceleration building are outside the timed selection updates.
        packet.edges = packet.feature_edges();
        let scene = Scene::single(packet);
        let p = &scene.bodies()[0].mesh;
        let camera = Pose::default().view(&scene, 1., Projection::Orthographic);
        let hit = Hit {
            revision: p.revision,
            part: scene.bodies()[0].part,
            instance: InstanceId(0),
            face: preview::FaceId(1),
            position: [0.; 3],
            distance: 0.,
            triangle: 2,
        };
        let mesh_bytes = pipe.upload_scene(&device, &queue, &scene).unwrap();
        let shaded = p.shaded(Some(1));
        println!(
            "triangles={} initial_indexed={} old_shaded_capacity_bytes={} old_write={} new_write={}",
            p.faces.len(),
            mesh_bytes,
            shaded.capacity() * size_of::<[f32; 6]>(),
            size_of_val(shaded.as_slice()),
            size_of::<View>()
        );
        let mut samples = [Vec::new(), Vec::new()];
        for i in 0..34 {
            for j in [i % 2, 1 - i % 2] {
                let selected = (i % 2 == 0).then_some(hit);
                let start = Instant::now();
                if j == 0 {
                    // M0: shade + allocate replacement vertex buffer + write.
                    let v = black_box(p).shaded(selected.map(|h| h.face.0));
                    let bytes = bytemuck::cast_slice(&v);
                    let b = device.create_buffer(&BufferDescriptor {
                        label: None,
                        size: bytes.len() as u64,
                        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    });
                    queue.write_buffer(&b, 0, bytes);
                } else {
                    let view = View::new(
                        black_box(&camera),
                        Style {
                            selected,
                            ..Default::default()
                        },
                    );
                    queue.write_buffer(&pipe.uniform, 0, bytemuck::bytes_of(&view));
                }
                let ns = start.elapsed().as_nanos();
                if i >= 4 {
                    samples[j].push(ns);
                }
                queue.submit([]);
                device.poll(PollType::Wait).unwrap();
            }
        }
        for (stage, mut times) in ["shaded", "uniform"].into_iter().zip(samples) {
            println!("{stage} ns {times:?}");
            times.sort_unstable();
            println!(
                "{stage} median_ns={} p95_ns={}",
                (times[14] + times[15]) / 2,
                times[28]
            );
        }
    }
}
