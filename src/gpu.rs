use std::{num::NonZeroU64, time::Instant};

use anyhow::{Result, anyhow};
use wgpu::{
    BindGroup, Buffer, BufferUsages, BufferView, ComputePipeline, Device, DownlevelFlags,
    ExperimentalFeatures, Features, Instance, InstanceDescriptor, Limits, Queue,
    RequestAdapterOptions, include_wgsl,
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

struct RoundBuffers {
    params: Buffer,
    output: Buffer,
    download: Buffer,
    found_count: Buffer,
    found_count_dl: Buffer,
    bind_group: BindGroup,
    pipeline: ComputePipeline,
    threads_per_round: u64,
    prev_base_seed: u64,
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
    pub fn run_gpu(
        &mut self,
        criteria: &[Criterion],
        workgroups: u32,
        pass_once: bool,
    ) -> Result<()> {
        print!("Initializing GPU... ");
        let gpu_criteria = criteria
            .iter()
            .map(|c| Criterion::into(c.clone()))
            .collect::<Vec<GPUCriterion>>();
        let (device, queue) = self.init_gpu()?;

        println!("ok");

        self.crack_seed_gpu(&device, &queue, &gpu_criteria[..], workgroups, pass_once);

        Ok(())
    }

    fn crack_seed_gpu(
        &mut self,
        device: &Device,
        queue: &Queue,
        gpu_criteria: &[GPUCriterion],
        wgs: u32,
        pass_once: bool,
    ) {
        // add params
        let workgroups = if wgs == 0 {
            device.limits().max_compute_workgroups_per_dimension
        } else {
            wgs
        };
        println!("Using {workgroups} workgroups.");
        let threads_per_round: u64 = (WORKGROUP_SIZE * workgroups) as u64;

        let module = match pass_once {
            false => device.create_shader_module(include_wgsl!("shader.wgsl")),
            true => device.create_shader_module(include_wgsl!("shader_pass_once.wgsl")),
        };

        let mut buffers1 = self.init_bind_group(threads_per_round, device, gpu_criteria, &module);
        let mut buffers2 = self.init_bind_group(threads_per_round, device, gpu_criteria, &module);

        self.dispatch_workgroups(&mut buffers1, device, queue, workgroups);
        let mut dispatch_group1 = false;

        print!("{}", STATUS_TEMPLATE);
        let mut previous_status_update = Instant::now();
        while self.curr_seed <= self.end_seed {
            if dispatch_group1 {
                self.dispatch_workgroups(&mut buffers1, device, queue, workgroups);
            } else {
                self.dispatch_workgroups(&mut buffers2, device, queue, workgroups);
            }

            /* ignore this because it hasn't been refactored yet */
            /* but also don't, since idk how i would refactor this with my current setup */

            if if dispatch_group1 {
                self.process_results(&mut buffers2, device)
            } else {
                self.process_results(&mut buffers1, device)
            } {
                return;
            }

            dispatch_group1 = !dispatch_group1;

            if previous_status_update.elapsed() > FRAME_TIME {
                previous_status_update = Instant::now();
                self.update_status();
            }
        }

        if if dispatch_group1 {
            self.process_results(&mut buffers2, device)
        } else {
            self.process_results(&mut buffers1, device)
        } {
            return;
        }
    }

    fn download_buffer(&mut self, buffer: &Buffer, device: &Device) -> BufferView {
        let slice = buffer.slice(..);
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
        data
    }

    /// Returns true if a candidate seed was found
    fn process_results(&mut self, buffers: &mut RoundBuffers, device: &Device) -> bool {
        let count_buf = self.download_buffer(&buffers.found_count_dl, device);
        let count = bytemuck::cast_slice::<u8, u32>(&count_buf)[0];

        drop(count_buf);
        buffers.found_count_dl.unmap();

        if count > 0 {
            let data = self.download_buffer(&buffers.download, device);
            for result in &bytemuck::cast_slice::<u8, i32>(&data)[..count as usize] {
                // found candidate seed
                let this_seed = buffers.prev_base_seed + *result as u64;
                self.found_seeds.push(this_seed);
                if self.terminate_on_find {
                    return true;
                }
            }

            drop(data);
            buffers.download.unmap();
        }

        false
    }

    fn dispatch_workgroups(
        &mut self,
        buffers: &mut RoundBuffers,
        device: &Device,
        queue: &Queue,
        workgroups: u32,
    ) {
        // send the base seed for all threads
        let params = Params {
            start_seed_hi: (self.curr_seed & 0xFFFFFFFF) as u32,
            start_seed_lo: (self.curr_seed >> 32) as u32,
            _pad: [0u32; 2],
        };
        queue.write_buffer(&buffers.params, 0, bytemuck::bytes_of(&params));
        queue.write_buffer(&buffers.found_count, 0, bytemuck::bytes_of(&0));

        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });

        {
            let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: None,
                timestamp_writes: None,
            });

            compute_pass.set_pipeline(&buffers.pipeline);
            compute_pass.set_bind_group(0, &buffers.bind_group, &[]);
            compute_pass.dispatch_workgroups(workgroups, 1, 1);
        }

        encoder.copy_buffer_to_buffer(
            &buffers.output,
            0,
            &buffers.download,
            0,
            buffers.threads_per_round * 4,
        );
        encoder.copy_buffer_to_buffer(&buffers.found_count, 0, &buffers.found_count_dl, 0, 4);
        queue.submit([encoder.finish()]);

        buffers.prev_base_seed = self.curr_seed;

        self.curr_seed += buffers.threads_per_round as u64;
        self.seed_count += buffers.threads_per_round as u64;
    }

    fn init_bind_group(
        &mut self,
        threads_per_round: u64,
        device: &Device,
        gpu_criteria: &[GPUCriterion],
        module: &wgpu::ShaderModule,
    ) -> RoundBuffers {
        let params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("params_buffer"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let criteria_buf = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("criteria_buf"),
            contents: bytemuck::cast_slice(&gpu_criteria),
            usage: wgpu::BufferUsages::STORAGE,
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

        let found_count_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("found_count_buffer"),
            size: 4, // one u32
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });

        let found_count_dl_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("found_count_dl_buffer"),
            size: 4, // one u32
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
                // found count buffer
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        // This is the size of a single element in the buffer.
                        min_binding_size: Some(NonZeroU64::new(4).unwrap()),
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
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: found_count_buffer.as_entire_binding(),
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

        RoundBuffers {
            params: params_buffer,
            output: output_data_buffer,
            download: download_buffer,
            found_count: found_count_buffer,
            found_count_dl: found_count_dl_buffer,
            bind_group,
            pipeline,
            threads_per_round,
            prev_base_seed: 0, // will get written to upon dispatch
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
