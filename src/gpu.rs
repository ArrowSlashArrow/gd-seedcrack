use std::{num::NonZeroU64, time::Instant};

use anyhow::{Result, anyhow};
use wgpu::{
    BufferUsages, Device, DownlevelFlags, ExperimentalFeatures, Features, Instance,
    InstanceDescriptor, Limits, Queue, RequestAdapterOptions, include_wgsl,
    util::{BufferInitDescriptor, DeviceExt},
    wgt::DeviceDescriptor,
};

use crate::{
    appinfo::{AppInfo, FRAME_TIME, STATUS_TEMPLATE},
    seed::Criterion,
};

const WORKGROUP_SIZE: u32 = 256;

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Prob {
    pub group: i32,
    pub chance: i32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GPUCriterion {
    pub plist: [Prob; 4],
    pub plist_len: u32,
    pub target_group: i32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Params {
    pub start_seed_lo: u32,
    pub start_seed_hi: u32,
    pub _pad: [u32; 2],
}

impl Into<GPUCriterion> for Criterion {
    fn into(self) -> GPUCriterion {
        let mut plist = [Prob::default(); 4];
        for (i, &(g, c)) in self.plist.iter().enumerate() {
            plist[i] = Prob {
                group: g as i32,
                chance: c,
            }
        }

        GPUCriterion {
            plist: plist,
            plist_len: self.plist.len() as u32,
            target_group: self.target_group as i32,
        }
    }
}

impl AppInfo {
    pub fn run_gpu(&mut self, criteria: &[Criterion], workgroups: u32) -> Result<()> {
        print!("Initializing GPU... ");
        let gpu_criteria = criteria
            .iter()
            .map(|c| Criterion::into(c.clone()))
            .collect::<Vec<GPUCriterion>>();
        let (device, queue) = self.init_gpu()?;

        println!("ok");

        self.crack_seed_gpu(&device, &queue, &gpu_criteria[..], workgroups);

        Ok(())
    }

    fn crack_seed_gpu(
        &mut self,
        device: &Device,
        queue: &Queue,
        gpu_criteria: &[GPUCriterion],
        wgs: u32,
    ) {
        // add params
        let workgroups = if wgs == 0 {
            device.limits().max_compute_workgroups_per_dimension
        } else {
            wgs
        };
        println!("Using {workgroups} workgroups.");
        let threads_per_round: u64 = (WORKGROUP_SIZE * workgroups) as u64;

        let module = device.create_shader_module(include_wgsl!("shader.wgsl"));

        let params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("params_buffer"),
            size: std::mem::size_of::<Params>() as u64,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let criteria_buf = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("criteria_buf"),
            contents: bytemuck::cast_slice(&gpu_criteria),
            usage: BufferUsages::STORAGE,
        });
        let output_data_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("output_data_buffer"),
            size: threads_per_round * 4, // int per thread: 0 if unsuccessful, x.id if successful
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let download_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("download_buffer"),
            size: threads_per_round * 4, // int per thread: 0 if unsuccessful, x.id if successful
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                // Input buffer
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        // This is the size of a single element in the buffer.
                        min_binding_size: Some(
                            NonZeroU64::new(std::mem::size_of::<GPUCriterion>() as u64).unwrap(),
                        ),
                        has_dynamic_offset: false,
                    },
                    count: None,
                },
                // Output buffer
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        // This is the size of a single element in the buffer.
                        min_binding_size: Some(NonZeroU64::new(4).unwrap()),
                        has_dynamic_offset: false,
                    },
                    count: None,
                },
                // Params buffer
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        // This is the size of a single element in the buffer.
                        min_binding_size: Some(NonZeroU64::new(8).unwrap()),
                        has_dynamic_offset: false,
                    },
                    count: None,
                },
            ],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: criteria_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: output_data_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: params_buffer.as_entire_binding(),
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });

        print!("{}", STATUS_TEMPLATE);
        let mut previous_status_update = Instant::now();
        while self.curr_seed <= self.end_seed {
            // send the base seed for all threads
            let params = Params {
                start_seed_hi: (self.curr_seed & 0xFFFFFFFF) as u32,
                start_seed_lo: (self.curr_seed >> 32) as u32,
                _pad: [0u32; 2],
            };
            queue.write_buffer(&params_buffer, 0, bytemuck::bytes_of(&params));

            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });

            {
                let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: None,
                    timestamp_writes: None,
                });

                compute_pass.set_pipeline(&pipeline);
                compute_pass.set_bind_group(0, &bind_group, &[]);
                compute_pass.dispatch_workgroups(workgroups, 1, 1);
            }

            encoder.copy_buffer_to_buffer(
                &output_data_buffer,
                0,
                &download_buffer,
                0,
                threads_per_round * 4,
            );
            queue.submit([encoder.finish()]);

            let slice = download_buffer.slice(..);
            let (tx, rx) = futures_intrusive::channel::shared::oneshot_channel();
            slice.map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
            device
                .poll(wgpu::wgt::PollType::Wait {
                    submission_index: None,
                    timeout: None,
                })
                .unwrap();

            // now *finally* we can read the GPU output
            let map_result = pollster::block_on(rx.receive()).unwrap();
            map_result.unwrap();

            let data = slice.get_mapped_range().unwrap();
            let results: &[i32] = &bytemuck::allocation::pod_collect_to_vec(&data);

            for result in results {
                if *result != -1 {
                    // found candidate seed
                    let this_seed = self.curr_seed + *result as u64;
                    self.found_seeds.push(this_seed);
                    if self.terminate_on_find {
                        return;
                    }
                }
            }

            drop(data);
            download_buffer.unmap();

            if previous_status_update.elapsed() > FRAME_TIME {
                previous_status_update = Instant::now();
                self.update_status();
            }

            self.curr_seed += threads_per_round as u64;
            self.seed_count += threads_per_round as u64;
        }
    }

    fn init_gpu(&mut self) -> Result<(Device, Queue)> {
        env_logger::init();
        let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default()))?;

        let downlevel_capabilities = adapter.get_downlevel_capabilities();
        if !downlevel_capabilities
            .flags
            .contains(DownlevelFlags::COMPUTE_SHADERS)
        {
            return Err(anyhow!(
                "Your GPU doesn't support compute shaders! Omit the --gpu flag."
            ));
        }

        let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            label: None,
            required_features: Features::empty(),
            required_limits: Limits::downlevel_defaults(),
            experimental_features: ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            trace: wgpu::Trace::Off,
        }))?;

        Ok((device, queue))
    }
}
